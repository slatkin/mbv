use super::core::NamedQueuesSaved;
use super::{
    AudiobookshelfOwnerContext, ClientRegistry, DaemonEvent, DaemonPlayerOwner, DaemonRole,
    EmbyOwnerContext, SharedQueueState, SubsonicOwnerContext, broadcast_queue_state,
    expire_and_redispatch, persist_stay_alive_owner_queue, reset_slot_jumps,
};
use mbv_ctrl::CtrlEvent;
use mbv_emby::EmbyClient;
use mbv_player::Player;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod control_events;
mod credential_rejection;
mod open_launch;
mod output_devices;
mod owner_action;
mod player_events;
mod service_events;
mod service_runtimes;
mod tray;
pub(crate) use open_launch::{OpenLaunchState, PendingOpenToken};
pub(crate) use tray::TrayState;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LoopFlow {
    Continue,
    Shutdown,
}

/// What one per-event handler reports back to `handle_event`: whether the
/// loop keeps running, and whether the handler changed the canonical owner
/// queue (persisted once by the dispatcher, `DaemonRole::Local` only).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct EventOutcome {
    flow: LoopFlow,
    owner_queue_dirty: bool,
}

impl EventOutcome {
    /// The loop keeps running and the owner queue is unchanged.
    const CONTINUE: Self = Self {
        flow: LoopFlow::Continue,
        owner_queue_dirty: false,
    };
    /// The loop keeps running and the canonical owner queue changed.
    const DIRTY: Self = Self {
        flow: LoopFlow::Continue,
        owner_queue_dirty: true,
    };
    /// The daemon is shutting down.
    const SHUTDOWN: Self = Self {
        flow: LoopFlow::Shutdown,
        owner_queue_dirty: false,
    };
}

/// Injected owner-queue persistence hook.
pub(crate) type OwnerQueueStore =
    Box<dyn FnMut(&mbv_config::StayAliveQueueState) -> Result<(), crate::DaemonLibError>>;

/// Injected Named-queue persistence hook, the owner-queue hook's counterpart:
/// tests record the state instead of writing the real state file.
pub(crate) type NamedQueuesStore =
    Box<dyn FnMut(mbv_config::NamedQueuesState) -> Result<(), crate::DaemonLibError>>;

/// Owns every local the daemon event loop reads, so one event can be handled
/// without exiting the process (`Shutdown` is returned to the caller).
pub(crate) struct DaemonLoop {
    pub(super) owner: DaemonPlayerOwner,
    pub(super) player: Player,
    pub(super) shared_queue: SharedQueueState,
    pub(super) ctrl_clients: ClientRegistry,
    pub(super) client: Arc<Mutex<EmbyClient>>,
    pub(super) emby_runtime: Option<EmbyOwnerContext>,
    pub(super) audiobookshelf_runtime: Option<AudiobookshelfOwnerContext>,
    /// Owner-local Subsonic state, which gates Subsonic item admission only
    /// (add-subsonic-service design D10). `None` until a setup is stored, and
    /// the `subsonic-queue` capability stays advertised meanwhile.
    pub(super) subsonic_runtime: Option<SubsonicOwnerContext>,
    /// The Local role's share registry, which answers the Filesystem share
    /// command and the applied Filesystem setup (change
    /// `add-filesystem-service`, design D7, D8). The packaged role holds none,
    /// so packaged `mbvd` has no code path that can share.
    pub(super) filesystem_share: Option<crate::ShareRegistry>,
    pub(super) merged_tx: mpsc::Sender<DaemonEvent>,
    pub(super) ws_send_tx: Option<mbv_ws::WsSender>,
    pub(super) direct_commands: Vec<String>,
    pub(super) owner_settings: super::OwnerSettingsReader,
    pub(super) role: DaemonRole,
    pub(super) audio_only: bool,
    pub(super) last_keepalive: Instant,
    pub(super) last_capabilities: Instant,
    /// The last canonical-queue resubmit a `QueueDesynced` raised: a burst
    /// of drift observations must resubmit once, not once per event.
    pub(super) last_queue_resync: Instant,
    /// Injected owner-queue persistence, so tests can record snapshots instead
    /// of writing real state files.
    pub(super) store: OwnerQueueStore,
    /// Injected Named-queue persistence (gui-named-queues design D6), so tests
    /// can record the state instead of writing a real state file.
    pub(super) named_store: NamedQueuesStore,
    /// What the Named-queue file holds after this loop's last write (design
    /// D6): `None` until the first write. A dirty event that still matches it
    /// changed no persisted Named-queue content, so the file is not written
    /// again and its resting queues are not rebuilt.
    pub(super) named_queues_saved: Option<NamedQueuesSaved>,
    pub(super) queue_persist_tx: Option<mpsc::Sender<super::QueuePersistenceRequest>>,
    /// Tray ownership reconciled against the live owner settings (design D4).
    pub(super) tray: TrayState,
    /// Window launch state machine (tray-pin-swap design D3).
    pub(super) open_launch: OpenLaunchState,
    /// The runtime's Cast connector, when it supplies one (cast-owner-output
    /// design D2). `None` keeps the Owner on local playback only.
    pub(super) cast_connector: Option<crate::CastConnector>,
    /// Whether the runtime hosts an Emby Session output (emby-session-owner-output
    /// design D2): the same hook the Hello advertises as the
    /// `emby-session-output` capability, kept here so a selection can reject
    /// when the output is off.
    pub(super) emby_session_output: bool,
    /// Builds the worker an Emby Session output owns (design D4). `None` builds
    /// it from the owner's Emby client; tests substitute a recording fake.
    pub(super) emby_session_worker: Option<crate::emby_session::EmbySessionWorkerFactory>,
    /// This machine's output worker and Output priority rule, when the Local
    /// runtime started one (output-priority design D1). `None` keeps the Owner
    /// reporting `PipeWire` unreachable. The loop subscribes it once at start
    /// (`start_output_devices`) and asks it for the newest state on each change.
    pub(super) output_devices: Option<Box<dyn crate::OutputDeviceHost>>,
    /// What this Owner follows (owner-publishes-remote-mpris design D5), which
    /// the ctrl command `FollowRemoteOwner` reaches. `None` on the packaged
    /// role, which supplies no Local hooks and so follows nothing.
    pub(super) follow_remote: Option<crate::local_outputs::FollowRemoteHook>,
    /// The Snapclient supervisor the Local role hosts (add-snapcast-service
    /// design D11/D12). `None` on the packaged role, which hosts no
    /// Snapclient output.
    pub(super) snapclient: Option<Box<dyn crate::snapclient::SnapclientControl>>,
    /// The Tray's Connect and Disconnect Snapclient item's shared state
    /// (add-snapcast-service D11): republished whenever a saved setup is
    /// applied, and updated in place by the Tray's own toggle.
    pub(super) snapclient_tray: Arc<mbv_ctrl::SnapclientTrayCell>,
}

impl DaemonLoop {
    /// Keepalive/capability timers, run once per loop pass.
    pub(super) fn tick(&mut self, now: Instant) {
        if self.emby_runtime.is_some() && self.last_keepalive.elapsed() >= Duration::from_secs(30) {
            if let Some(ws_send_tx) = &self.ws_send_tx {
                let _ = ws_send_tx.send_text("{\"MessageType\":\"KeepAlive\"}".to_string());
            }
            self.last_keepalive = now;
        }
        if self.emby_runtime.is_some()
            && self.last_capabilities.elapsed() >= Duration::from_secs(600)
        {
            let client = self.client.lock().unwrap().clone();
            let direct_commands = self.direct_commands.clone();
            let audio_only = self.audio_only;
            std::thread::spawn(move || {
                client.register_capabilities_with_options(&direct_commands, audio_only);
            });
            self.last_capabilities = now;
        }
        self.tray.poll(now, &self.owner_settings);
        self.open_launch.poll(now);
        super::cast::tick_cast(self, now);
        super::emby_session::poll::tick(self, now);
    }

    /// Idle work performed when no event arrived within the poll timeout.
    pub(super) fn on_recv_timeout(&mut self) {
        if let Some((connection_id, event)) = self.owner.intents.settle_buffering_if_due() {
            tracing::info!(name: "daemon.pipe_latency.settled", target: "pipe_latency", request = %event.request_id, generation = event.generation, outcome = "settled", "pipe playback settled");
            let clients = self.ctrl_clients.lock().unwrap();
            if clients.has_client(connection_id) {
                clients.send_to_client(connection_id, &CtrlEvent::PlaybackIntent(event));
            } else {
                drop(clients);
                self.owner.intents.invalidate_connection(connection_id);
            }
        }
        expire_and_redispatch(&mut super::cast::owner_context(self));
    }

    /// Processes exactly one event. Never exits the process: `Shutdown` is
    /// returned so `run_with_options` can remove the pid file and exit.
    ///
    /// The match stays exhaustive; every arm delegates to a named handler.
    /// The queue-dirty flag is collected here and the owner queue persisted
    /// once after the handler returns, instead of inline per mutation site.
    pub(super) fn handle_event(&mut self, ev: DaemonEvent) -> LoopFlow {
        let outcome = match ev {
            DaemonEvent::Player(pe) => self.handle_player_observation(pe),
            DaemonEvent::Transport(command) => self.handle_transport(command),
            DaemonEvent::Ws { generation, event } => self.handle_ws_event(generation, event),
            DaemonEvent::QueueEnriched(items) => self.handle_queue_enriched(items),
            DaemonEvent::QueuePersistenceFailed(error) => {
                tracing::error!(name: "daemon.queue_state_persist.failed", target: "queue", error, "failed to persist Stay-alive queue");
                EventOutcome::CONTINUE
            }
            DaemonEvent::NamedQueuesDirty => {
                self.save_named_queues();
                EventOutcome::CONTINUE
            }
            DaemonEvent::NamedQueuesPersistFailed(error) => {
                tracing::error!(name: "daemon.named_queues_persist.failed", target: "queue", error, "failed to persist the Named queues");
                // The file does not hold the state the capture described, so
                // the capture must go: the next dirty event retries the
                // write instead of trusting a file older than the capture.
                self.named_queues_saved = None;
                EventOutcome::CONTINUE
            }
            DaemonEvent::AudiobookshelfProgress(update) => {
                self.handle_audiobookshelf_progress(&update)
            }
            DaemonEvent::AudiobookshelfBookProgress(update) => {
                self.handle_audiobookshelf_book_progress(&update)
            }
            DaemonEvent::AudiobookshelfProgressRefreshed {
                generation,
                progress,
                book_progress,
            } => {
                self.handle_audiobookshelf_progress_refreshed(generation, &progress, &book_progress)
            }
            DaemonEvent::Ctrl(cmd, client_id, reply_tx) => {
                self.handle_ctrl_event(cmd, client_id, &reply_tx)
            }
            DaemonEvent::PlaybackResolved {
                start_idx,
                start_ticks,
                source,
                client_id,
                request_id,
                generation,
                fetched,
            } => self.handle_playback_resolved(
                start_idx,
                start_ticks,
                source,
                client_id,
                request_id,
                generation,
                fetched,
            ),
            DaemonEvent::CtrlDisconnected(client_id) => self.handle_ctrl_disconnected(client_id),
            DaemonEvent::ServiceCredentialRejected(kind) => {
                self.handle_service_credential_rejected(kind)
            }
            DaemonEvent::OpenChildExited { token, success } => {
                self.open_launch.on_child_exited(&token, success);
                EventOutcome::CONTINUE
            }
            DaemonEvent::OpenAdmitted { token } => {
                self.open_launch.on_admitted(&token);
                EventOutcome::CONTINUE
            }
            DaemonEvent::LastClientGone => {
                if self.role == DaemonRole::Local
                    && !(self.owner_settings)().stay_alive
                    && !self.ctrl_clients.lock().unwrap().has_driver()
                {
                    self.handle_shutdown()
                } else {
                    EventOutcome::CONTINUE
                }
            }
            DaemonEvent::Cast(event) => {
                super::cast::handle_cast_event(self, event);
                EventOutcome::CONTINUE
            }
            DaemonEvent::OutputDevicesChanged => self.handle_output_devices_changed(),
            DaemonEvent::ChooseOutputDevice(sink_name) => {
                self.apply_chosen_sink(sink_name);
                EventOutcome::CONTINUE
            }
            DaemonEvent::ApplyOutputPriority => {
                self.apply_saved_priority();
                EventOutcome::CONTINUE
            }
            DaemonEvent::EmbySession(event) => {
                // The queue-end continuation's adoption appends a slot, so the
                // outcome marks the owner queue dirty and persists it
                // (emby-session-output-followups design D4).
                if crate::emby_session::handle_event(self, event) {
                    EventOutcome::DIRTY
                } else {
                    EventOutcome::CONTINUE
                }
            }
            DaemonEvent::Shutdown => self.handle_shutdown(),
        };

        self.persist_owner_queue_if_dirty(outcome.owner_queue_dirty);

        outcome.flow
    }
}

impl DaemonLoop {
    fn handle_transport(&mut self, command: mbv_ctrl::TransportCommand) -> EventOutcome {
        match command {
            mbv_ctrl::TransportCommand::Player(command) => {
                // The active output takes the command (design D4, row 5.3):
                // the run on Local, the receiver on Cast.
                super::cast::route_transport_command(&self.player, &mut self.owner.output, command);
            }
            mbv_ctrl::TransportCommand::Stop => {
                // Mirror `CtrlCmd::Stop` (control.rs `handle_stop`): a stop
                // makes every awaited transition identity unobservable, and
                // stops the active output's media — the local run on Local,
                // the receiver media on Cast (design D4, row 5.3).
                super::cast::stop_active_output(
                    &self.player,
                    &mut self.owner.output,
                    &self.owner.core.queue,
                    &self.ctrl_clients,
                    super::cast::StopScope::Everything,
                );
                reset_slot_jumps(
                    &mut self.owner.core.transitions,
                    &mut self.owner.queued_transition_origin,
                );
            }
            // Owner actions run through the one owner-action handler
            // (tray-pin-swap design D7); the transport path drops the result.
            mbv_ctrl::TransportCommand::OwnerAction(action) => {
                let _ = owner_action::run(self, action);
            }
            // The Tray's pinned toggle reaches the same resolver as the
            // `toggle-panel` Owner action (add-gui-pin-window D12). The Tray
            // path drops the result; a refusal is only logged.
            mbv_ctrl::TransportCommand::TogglePanel => {
                if let Err(reason) = self.toggle_pinned_surface() {
                    tracing::debug!(name: "daemon.panel_toggle.no_pinned_client", target: "panel_toggle", reason = %reason, "the pinned toggle does nothing");
                }
            }
            // The Tray's Connect and Disconnect Snapclient item
            // (add-snapcast-service D11): the saved play-here setting is the
            // switch, so it survives the Owner and the Clients.
            mbv_ctrl::TransportCommand::ToggleSnapclient => {
                if let Some(state) = crate::snapclient::toggle_play_here(self.snapclient.as_deref())
                {
                    self.snapclient_tray.publish(state);
                    // The toggle just applied the supervisor's setting, so the
                    // output worker's Snapclient match follows it
                    // (output-priority design D7).
                    self.sync_snapclient_match();
                }
            }
            mbv_ctrl::TransportCommand::Step(direction) => {
                // The owner's one step rule (design D7): the same funnel the
                // natural advance uses. The transport path drops the outcome.
                let mut ctx = super::cast::owner_context(self);
                crate::step::dispatch_relative_step(&mut ctx, direction);
            }
        }
        EventOutcome::CONTINUE
    }

    pub(super) fn handle_ws_step(&mut self, direction: mbv_ctrl::Direction) {
        self.handle_transport(mbv_ctrl::TransportCommand::Step(direction));
    }

    /// The one pinned-window toggle (add-gui-pin-window D12), shared by the
    /// `toggle-panel` Owner action and the Tray's `TogglePanel`. The newest
    /// attached pinned GUI window gets `TogglePinnedWindow`. With none, the
    /// request is refused.
    pub(super) fn toggle_pinned_surface(&mut self) -> Result<(), String> {
        let target = self.ctrl_clients.lock().unwrap().newest_pinned_surface();
        match target {
            Some(client_id) => {
                self.ctrl_clients
                    .lock()
                    .unwrap()
                    .send_to_client(client_id, &CtrlEvent::TogglePinnedWindow);
                Ok(())
            }
            None => Err("no pinned mbv window is open".to_string()),
        }
    }

    /// Broadcasts the canonical owner queue to every ctrl peer.
    pub(super) fn broadcast_owner_queue_state(&self) {
        broadcast_queue_state(
            &self.ctrl_clients,
            &self.player,
            &self.shared_queue,
            &self.owner.core.queue,
            &self.owner.core.source,
            &self.owner.core.transitions,
            None,
        );
    }

    fn persist_owner_queue_if_dirty(&mut self, owner_queue_dirty: bool) {
        if self.role != DaemonRole::Local || !owner_queue_dirty {
            return;
        }
        // The Named-queue file holds the current queue too (gui-named-queues
        // design D6), so a change of the current queue is a change of the
        // file — but only of the content the file persists; `save_named_queues`
        // skips a write whose live state still matches the last capture.
        self.save_named_queues();
        if let Some(tx) = &self.queue_persist_tx {
            let snapshot = super::stay_alive_owner_queue_snapshot(
                &self.owner,
                &self.player,
                &self.shared_queue,
            );
            if tx
                .send(super::QueuePersistenceRequest::Save(Box::new(snapshot)))
                .is_err()
            {
                tracing::error!(name: "daemon.queue_state_persist.failed", target: "queue", "queue persistence worker is unavailable");
            }
        } else if let Err(error) = self.persist_owner_queue() {
            tracing::error!(name: "daemon.queue_state_persist.failed", target: "queue", error = %error, "failed to persist Stay-alive queue");
        }
    }

    /// Persists the Named-queue state (gui-named-queues design D6). One writer
    /// here snapshots the live state at handling time — never a payload a
    /// caller took earlier, which a change handled ahead of the request could
    /// outrun — and writes it through the same worker that writes the owner
    /// queue, so the write is atomic and off the event-loop thread.
    ///
    /// The capture is recorded only when the write was accepted: a store
    /// error or a gone worker leaves it unset, and the worker reports a failed
    /// write back as `NamedQueuesPersistFailed`, which unsets it. Either way
    /// the next dirty event retries the write instead of trusting a file
    /// older than the capture.
    fn save_named_queues(&mut self) {
        if self
            .named_queues_saved
            .as_ref()
            .is_some_and(|saved| saved.matches(&self.owner, &self.shared_queue))
        {
            // The file already holds this state: a dirty event that only
            // recorded progress changed no persisted Named-queue content, so
            // the file is not written again.
            return;
        }
        let state = self.named_queues_snapshot();
        let saved = NamedQueuesSaved::capture(&self.owner, &self.shared_queue);
        let Some(tx) = &self.queue_persist_tx else {
            match (self.named_store)(state) {
                Ok(()) => self.named_queues_saved = Some(saved),
                Err(error) => {
                    tracing::error!(name: "daemon.named_queues_persist.failed", target: "queue", error = %error, "failed to persist the Named queues");
                }
            }
            return;
        };
        if tx
            .send(super::QueuePersistenceRequest::SaveNamedQueues(Box::new(
                state,
            )))
            .is_ok()
        {
            self.named_queues_saved = Some(saved);
        } else {
            tracing::error!(name: "daemon.named_queues_persist.failed", target: "queue", "queue persistence worker is unavailable");
        }
    }

    /// The Owner's whole Named-queue state as the state file holds it (design
    /// D6): the current queue from the Owner core, the resting queues from the
    /// store, and the next identity to mint.
    pub(super) fn named_queues_snapshot(&self) -> mbv_config::NamedQueuesState {
        super::named_queues_state(&self.owner, &self.shared_queue)
    }

    /// Persists the owner queue through the injected store, returning the
    /// store's error so the caller can log it in context.
    pub(super) fn persist_owner_queue(&mut self) -> Result<(), crate::DaemonLibError> {
        persist_stay_alive_owner_queue(
            &self.owner,
            &self.player,
            &self.shared_queue,
            &mut *self.store,
        )
    }

    /// Persists the Named queues through the injected store, for the shutdown
    /// path: the worker has already been flushed there, so the write must
    /// happen before the process exits.
    pub(super) fn persist_named_queues(&mut self) -> Result<(), crate::DaemonLibError> {
        let state = self.named_queues_snapshot();
        (self.named_store)(state)
    }
}
