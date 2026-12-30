//! Control-client-originated daemon events: control commands, resolved play
//! intents, client disconnects, and graceful shutdown.

use super::super::{
    CtrlClientId, CtrlContext, CtrlSender, CtrlTransport, DaemonLoop, DaemonOwnerContext,
    DaemonRole, audio_only_rejection, handle_ctrl_for_role, install_daemon_audiobookshelf_context,
    install_daemon_subsonic_context, owner_admin_transport_allowed, play_resolved_items,
    reconcile_filesystem_share, reconcile_packaged_audiobookshelf, reconcile_packaged_emby,
    reconcile_packaged_subsonic, reset_slot_jumps, send_to,
};
use super::EventOutcome;
use crate::control::intent_span;
use crate::output::handoff::SelectionIntent;
use crate::reconciliation::remaining;
use mbv_ctrl::{CtrlCmd, CtrlEvent, DisconnectReason, PlaybackGeneration, PlaybackRequestId};
use mbv_emby_model::EmbyItem;
use mbv_queue::QueueItem;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Upper bound for the final stop report and player-thread join during
/// graceful shutdown, so a hung request cannot hold the process open.
const SHUTDOWN_FINALIZE_HARD_BOUND: Duration = Duration::from_secs(5);

impl DaemonLoop {
    /// `DaemonEvent::Ctrl`: apply a service-setup reconcile inline, otherwise
    /// route the command through the role-gated handler.
    pub(super) fn handle_ctrl_event(
        &mut self,
        cmd: CtrlCmd,
        client_id: CtrlClientId,
        reply_tx: &CtrlSender,
    ) -> EventOutcome {
        if !self.ctrl_clients.lock().unwrap().has_client(client_id) {
            return EventOutcome::CONTINUE;
        }
        if let CtrlCmd::ApplyServiceSetup { kind, revision } = cmd {
            return self.handle_apply_service_setup(kind, revision, client_id, reply_tx);
        }
        if let CtrlCmd::ReportPinnedWindow { pinned, hidden } = cmd {
            // Records the pinned and hidden facts on this connection only
            // (add-gui-pin-window D12); the Tray's Show/Hide item reads it. A
            // peer that did not advertise `pinned-window` is ignored: the
            // registry keeps its stored fact and nothing is sent back.
            self.ctrl_clients
                .lock()
                .unwrap()
                .set_pinned_window_reported(client_id, pinned, hidden);
            return EventOutcome::CONTINUE;
        }
        if let CtrlCmd::FollowRemoteOwner { endpoint } = cmd {
            // Only a local connection changes what this Owner follows (design
            // D5): a report over TCP would make this Owner open connections.
            // A runtime with no hook — the packaged `mbvd` — follows nothing
            // by construction.
            let from_local = self.ctrl_clients.lock().unwrap().is_local_client(client_id);
            if from_local && let Some(follow) = &self.follow_remote {
                follow(endpoint);
            }
            return EventOutcome::CONTINUE;
        }
        if let CtrlCmd::ShareFilesystemTracks { op, addr, tracks } = cmd {
            // The share registry lives on the loop, so the answer is built
            // here; a share is a canonical-path check, a stat, and at most one
            // bind, so it is fast enough for the loop (design D7, D8).
            self.share_filesystem_tracks(op, addr, &tracks, client_id, reply_tx);
            return EventOutcome::CONTINUE;
        }
        if let CtrlCmd::RunOwnerAction(action) = cmd {
            // Owner actions run through the one owner-action handler
            // (tray-pin-swap design D7); the reply goes to this connection
            // only.
            let result = super::owner_action::run(self, action);
            match result {
                Ok(()) => send_to(reply_tx, &CtrlEvent::OwnerActionAccepted),
                Err(reason) => send_to(reply_tx, &CtrlEvent::OwnerActionRefused { reason }),
            };
            return EventOutcome::CONTINUE;
        }
        // Both output-prompt answers reach the one selection handler before
        // the ctrl dispatcher (cast-owner-output task 3.2), because the Cast
        // connector lives on the loop, which `CtrlContext` does not carry.
        // They carry the same target and differ only in intent
        // (switch-output-without-hand-off design D5): a selection continues
        // the active playback on the target, a switch makes the target the
        // output and hands nothing off.
        if let CtrlCmd::SelectPlaybackOutput(selection) = cmd {
            crate::cast::handle_select_playback_output(
                self,
                reply_tx,
                selection,
                SelectionIntent::Continue,
            );
            return EventOutcome::CONTINUE;
        }
        if let CtrlCmd::SwitchPlaybackOutput(selection) = cmd {
            crate::cast::handle_select_playback_output(
                self,
                reply_tx,
                selection,
                SelectionIntent::SwitchOnly,
            );
            return EventOutcome::CONTINUE;
        }
        // A window video route switch moves the active local video between this
        // Owner's own mpv child and the switching Client's window (change
        // `toggle-video-in-window`, design D2). It reaches the hand-off here for
        // the same reason the output selections do: the hand-off needs the
        // loop's owner state, which `CtrlContext` does not carry. The packaged
        // `mbvd` role hosts no window, so it leaves the command to the role
        // gate, which refuses it like the other route commands.
        if self.role == DaemonRole::Local
            && let CtrlCmd::WindowVideoRouteSwitch { in_window } = cmd
        {
            crate::output::handoff::hand_off_window_video_route(self, client_id, in_window);
            return EventOutcome::CONTINUE;
        }
        let persist_after_command = cmd.mutates_owner_queue();
        // A committed Snapcast setup changes the Tray's Connect and
        // Disconnect Snapclient item (add-snapcast-service D11): the handler
        // reconciled the supervisor from disk, so republish what it read.
        let refresh_snapclient_tray = matches!(&cmd, CtrlCmd::ApplySnapclientSetup { .. });
        handle_ctrl_for_role(cmd, self.ctrl_context(client_id, reply_tx));
        // A queue edit changed the packed owner's credential set: install or
        // drop the Service runtimes it recorded (design D3 step 5).
        self.apply_service_runtimes();
        // The replaced queue starts only now, on the runtimes just installed,
        // so the first play after a credential arrives uses that credential.
        if self.owner.pending_replace_start.is_some() {
            self.finish_pending_replace(client_id, reply_tx);
        }
        if refresh_snapclient_tray {
            crate::snapclient::publish_saved_state(&self.snapclient_tray);
            // The command reread the committed config, the same read the
            // supervisor's setting comes from, so the output worker's
            // Snapclient match follows it (output-priority design D7).
            self.sync_snapclient_match();
        }
        if persist_after_command {
            return EventOutcome::DIRTY;
        }
        EventOutcome::CONTINUE
    }

    /// Starts the queue a packaged replacement installed, and answers the queue
    /// op it carried. The context is built here and not by the ctrl handler,
    /// because the start must run on the Service runtimes `apply_service_runtimes`
    /// just installed (design D3 step 5 of `mbvd-queue-credentials`): a first
    /// Subsonic or Audiobookshelf credential resolves only through them.
    fn finish_pending_replace(&mut self, client_id: CtrlClientId, reply_tx: &CtrlSender) {
        crate::finish_queue_command(&mut self.ctrl_context(client_id, reply_tx));
    }

    /// The context one ctrl command runs in, built in one place so the field
    /// list cannot drift between the command and its deferred replace start.
    fn ctrl_context<'a>(
        &'a mut self,
        client_id: CtrlClientId,
        reply_tx: &'a CtrlSender,
    ) -> CtrlContext<'a> {
        CtrlContext {
            reply_tx,
            client_id,
            client: &self.client,
            player: &self.player,
            audio_only: self.audio_only,
            owner: &mut self.owner,
            shared_queue: &self.shared_queue,
            ctrl_clients: &self.ctrl_clients,
            audiobookshelf: self.audiobookshelf_runtime.as_ref(),
            subsonic: self.subsonic_runtime.as_ref(),
            filesystem_share: self.filesystem_share.as_mut(),
            snapclient: self.snapclient.as_deref(),
            merged_tx: &self.merged_tx,
            owner_settings: Arc::clone(&self.owner_settings),
            role: self.role,
            op: std::cell::Cell::new(None),
        }
    }

    /// `CtrlCmd::ApplyServiceSetup`: the packaged role refuses the
    /// Audiobookshelf, Subsonic, and Filesystem kinds, and both roles apply the
    /// service-setup reconcile of the kind they host inline and answer the
    /// requesting Client; an applied Audiobookshelf setup also reinstalls the
    /// daemon's resolve context.
    fn handle_apply_service_setup(
        &mut self,
        kind: mbv_queue::ServiceKind,
        revision: u64,
        client_id: CtrlClientId,
        reply_tx: &CtrlSender,
    ) -> EventOutcome {
        if self.role == DaemonRole::Packaged && packaged_setup_unsupported(kind) {
            send_to(
                reply_tx,
                &CtrlEvent::ServiceSetupRejected {
                    kind,
                    revision,
                    reason: mbv_ctrl::ServiceSetupRejection::UnsupportedService,
                },
            );
            return EventOutcome::CONTINUE;
        }
        let transport = self.ctrl_clients.lock().unwrap().transport(client_id);
        let allowed = owner_admin_transport_allowed(self.role, kind, transport);
        let result = if allowed {
            match kind {
                mbv_queue::ServiceKind::Emby => reconcile_packaged_emby(
                    revision,
                    &mut self.emby_runtime,
                    &mut self.ws_send_tx,
                    &self.merged_tx,
                    &self.direct_commands,
                    self.audio_only,
                    &mut DaemonOwnerContext {
                        player: &self.player,
                        client: &self.client,
                        owner: &mut self.owner,
                        shared_queue: &self.shared_queue,
                        ctrl_clients: &self.ctrl_clients,
                        merged_tx: &self.merged_tx,
                        audiobookshelf: self.audiobookshelf_runtime.as_ref(),
                        subsonic: self.subsonic_runtime.as_ref(),
                        filesystem_share: self.filesystem_share.as_mut(),
                    },
                ),
                mbv_queue::ServiceKind::Audiobookshelf => reconcile_packaged_audiobookshelf(
                    revision,
                    // The runtime is being replaced here: the context
                    // cannot borrow it immutably at the same time, and
                    // the outgoing runtime is not a usable resolve
                    // source anyway.
                    &mut self.audiobookshelf_runtime,
                    &mut DaemonOwnerContext {
                        player: &self.player,
                        client: &self.client,
                        owner: &mut self.owner,
                        shared_queue: &self.shared_queue,
                        ctrl_clients: &self.ctrl_clients,
                        merged_tx: &self.merged_tx,
                        audiobookshelf: None,
                        subsonic: self.subsonic_runtime.as_ref(),
                        filesystem_share: self.filesystem_share.as_mut(),
                    },
                ),
                // The context gates Subsonic item admission only; the
                // `subsonic-queue` capability is advertised either way, so a
                // fresh Owner with no stored setup receives this first
                // `ApplyServiceSetup` (add-subsonic-service design D10). A
                // replacement or a removal also purges Subsonic Bound slots.
                mbv_queue::ServiceKind::Subsonic => reconcile_packaged_subsonic(
                    revision,
                    // The runtime is being replaced here, so the context
                    // cannot borrow it immutably at the same time.
                    &mut self.subsonic_runtime,
                    &mut DaemonOwnerContext {
                        player: &self.player,
                        client: &self.client,
                        owner: &mut self.owner,
                        shared_queue: &self.shared_queue,
                        ctrl_clients: &self.ctrl_clients,
                        merged_tx: &self.merged_tx,
                        audiobookshelf: self.audiobookshelf_runtime.as_ref(),
                        subsonic: None,
                        filesystem_share: self.filesystem_share.as_mut(),
                    },
                ),
                // The Filesystem setup reaches the Owner's share registry
                // (design D8): the reread folders and enabled flag replace the
                // ones the registry started with.
                mbv_queue::ServiceKind::Filesystem => match &mut self.filesystem_share {
                    Some(registry) => reconcile_filesystem_share(revision, registry, &self.player),
                    None => Err(mbv_ctrl::ServiceSetupRejection::UnsupportedService),
                },
            }
        } else {
            Err(mbv_ctrl::ServiceSetupRejection::TransitionRejected)
        };
        match result {
            Ok(()) => send_to(reply_tx, &CtrlEvent::ServiceSetupApplied { kind, revision }),
            Err(reason) => send_to(
                reply_tx,
                &CtrlEvent::ServiceSetupRejected {
                    kind,
                    revision,
                    reason,
                },
            ),
        };
        if result.is_ok() && kind == mbv_queue::ServiceKind::Audiobookshelf {
            install_daemon_audiobookshelf_context(
                &self.player,
                self.audiobookshelf_runtime.as_ref(),
                &self.merged_tx,
            );
        }
        // An applied Subsonic setup, or its removal, reinstalls the daemon
        // player's Subsonic context so a track slot's stream request uses the
        // current setup and credential (design D11).
        if result.is_ok() && kind == mbv_queue::ServiceKind::Subsonic {
            install_daemon_subsonic_context(
                &self.player,
                self.subsonic_runtime.as_ref(),
                &self.merged_tx,
            );
        }
        EventOutcome::CONTINUE
    }
    /// `CtrlCmd::ShareFilesystemTracks`: share every named track, or none
    /// (design D8). Only the per-user Owner, on its Unix socket, holds a
    /// registry, so any other sender is refused and binds no listener. A
    /// refused track answers the request and keeps no token of it; a listener
    /// that cannot bind has no dedicated answer, so it is an owner-computed
    /// `CommandRejected`, whose text names the address and no token.
    fn share_filesystem_tracks(
        &mut self,
        op: u64,
        addr: std::net::IpAddr,
        tracks: &[mbv_ctrl::FilesystemTrackRef],
        client_id: CtrlClientId,
        reply_tx: &CtrlSender,
    ) {
        let transport = self.ctrl_clients.lock().unwrap().transport(client_id);
        let Some(registry) = self
            .filesystem_share
            .as_mut()
            .filter(|_| transport == Some(CtrlTransport::Local))
        else {
            tracing::warn!(name: "daemon.filesystem_share.refused", target: "filesystem", tracks = tracks.len(), "refused a Filesystem share request: this connection cannot share");
            send_to(
                reply_tx,
                &CtrlEvent::CommandRejected(
                    "Filesystem shares are served only on this machine's Owner socket".to_string(),
                ),
            );
            return;
        };
        let requested: Vec<crate::ShareTrack> = tracks
            .iter()
            .map(|track| crate::ShareTrack {
                library: track.library.clone(),
                path: track.path.clone(),
            })
            .collect();
        match registry.share(&requested, addr) {
            Ok(shares) => {
                send_to(reply_tx, &CtrlEvent::FilesystemTracksShared { op, shares });
            }
            Err(crate::ShareError::Refused(refusal)) => {
                send_to(
                    reply_tx,
                    &CtrlEvent::FilesystemShareRejected {
                        op,
                        library: refusal.library,
                        path: refusal.path,
                        reason: share_rejection(refusal.reason),
                    },
                );
            }
            Err(crate::ShareError::ListenerUnavailable(error)) => {
                tracing::warn!(name: "daemon.filesystem_share.listen_failed", target: "filesystem", addr = %addr, error = %error, "no share listener could bind on the requested address");
                send_to(
                    reply_tx,
                    &CtrlEvent::CommandRejected(format!(
                        "no Filesystem share listener could bind on {addr}"
                    )),
                );
            }
        }
    }

    pub(super) fn handle_playback_resolved(
        &mut self,
        start_idx: usize,
        start_ticks: i64,
        new_source: mbv_queue::QueueSource,
        client_id: CtrlClientId,
        request_id: PlaybackRequestId,
        generation: PlaybackGeneration,
        fetched: Result<Vec<EmbyItem>, crate::DaemonLibError>,
    ) -> EventOutcome {
        // Rejoin rule (design D5): rebuild the intent span from the ids the
        // resolved event already carries; no `Span` is stored anywhere.
        let _intent_span = intent_span(client_id, request_id, generation).entered();
        if !self.ctrl_clients.lock().unwrap().has_client(client_id) {
            self.owner.intents.invalidate_connection(client_id);
            return EventOutcome::CONTINUE;
        }
        if !self
            .owner
            .intents
            .is_current(client_id, request_id, generation)
        {
            return EventOutcome::CONTINUE;
        }
        if let Err(error) = &fetched {
            if let Some(event) = self.owner.intents.rejected_if_current(
                client_id,
                request_id,
                generation,
                mbv_ctrl::PlaybackIntentRejection::ResolutionFailed,
            ) {
                self.ctrl_clients
                    .lock()
                    .unwrap()
                    .send_to_client(client_id, &CtrlEvent::PlaybackIntent(event));
            }
            tracing::warn!(
                name: "ctrl.intent.failed",
                target: "daemon",
                error = %error,
                "ctrl play resolution failed"
            );
            return EventOutcome::CONTINUE;
        }
        if let Ok(items_for_intent) = &fetched {
            let rejection = if items_for_intent.is_empty() {
                Some(mbv_ctrl::PlaybackIntentRejection::EmptyTarget)
            } else if audio_only_rejection(
                self.audio_only,
                &items_for_intent
                    .iter()
                    .cloned()
                    .map(|e| QueueItem::Emby(Box::new(e)))
                    .collect::<Vec<_>>(),
            )
            .is_some()
            {
                Some(mbv_ctrl::PlaybackIntentRejection::AudioOnly)
            } else {
                None
            };
            if let Some(reason) = rejection {
                if let Some(event) = self
                    .owner
                    .intents
                    .rejected_if_current(client_id, request_id, generation, reason)
                {
                    self.ctrl_clients
                        .lock()
                        .unwrap()
                        .send_to_client(client_id, &CtrlEvent::PlaybackIntent(event));
                }
                return EventOutcome::CONTINUE;
            }
        }
        self.owner.intents.mark_starting(request_id);
        if let Some(status) = self.owner.intents.pipe_status() {
            tracing::info!(name: "daemon.pipe_latency.status", target: "pipe_latency", request = %status.request_id, generation = status.generation, phase = ?status.phase, elapsed_ms = self.owner.intents.current.as_ref().map(|current| current.accepted_at.elapsed().as_millis()).unwrap_or_default(), "pipe playback status");
            self.ctrl_clients
                .lock()
                .unwrap()
                .send_to_client(client_id, &CtrlEvent::PipePlaybackStatus(status));
        }
        if let Ok(fetched_items) = fetched {
            // A resolved Play replaces the queue: it deliberately
            // interrupts any in-flight or queued slot jump.
            reset_slot_jumps(
                &mut self.owner.core.transitions,
                &mut self.owner.queued_transition_origin,
            );
            play_resolved_items(
                &mut DaemonOwnerContext {
                    player: &self.player,
                    client: &self.client,
                    owner: &mut self.owner,
                    shared_queue: &self.shared_queue,
                    ctrl_clients: &self.ctrl_clients,
                    merged_tx: &self.merged_tx,
                    audiobookshelf: self.audiobookshelf_runtime.as_ref(),
                    subsonic: self.subsonic_runtime.as_ref(),
                    filesystem_share: self.filesystem_share.as_mut(),
                },
                fetched_items,
                start_idx,
                start_ticks,
                new_source,
                client_id,
                request_id,
                generation,
            );
            return EventOutcome::DIRTY;
        }
        EventOutcome::CONTINUE
    }

    /// `DaemonEvent::CtrlDisconnected`: drop the client, invalidate any playback
    /// intent it owned, and end its window video route (add-gui-inline-video
    /// design D6) — the route ends with the connection that offered it, so the
    /// Player stops playing on it.
    pub(super) fn handle_ctrl_disconnected(&mut self, client_id: CtrlClientId) -> EventOutcome {
        let mut clients = self.ctrl_clients.lock().unwrap();
        clients.remove(client_id);
        crate::window_video::sync_player_route(&clients, &self.player);
        drop(clients);
        self.owner.intents.invalidate_connection(client_id);
        EventOutcome::CONTINUE
    }

    /// `DaemonEvent::Shutdown`: persist the Stay-alive queue, announce the
    /// deliberate shutdown, and stop the player.
    pub(super) fn handle_shutdown(&mut self) -> EventOutcome {
        self.ctrl_clients.lock().unwrap().begin_shutdown();
        tracing::info!(name: "daemon.shutdown.started", target: "daemon", "graceful shutdown: stopping player");
        // The Snapclient supervisor ends with its Owner (add-snapcast-service
        // design D11): the clean stop SIGTERMs the child and joins the
        // supervisor thread. `std::process::exit` follows this handler, so no
        // destructor would run it.
        if let Some(snapclient) = &mut self.snapclient {
            snapclient.shutdown();
        }
        // Announce the deliberate shutdown to every connected client
        // before closing their connections, so they exit cleanly
        // instead of treating this as an unannounced crash.
        self.ctrl_clients
            .lock()
            .unwrap()
            .notify_disconnected_all(DisconnectReason::DaemonShutdown);
        self.ctrl_clients
            .lock()
            .unwrap()
            .flush_writers(Duration::from_secs(1));
        // Stop playback and let the active run's final stop report reach its
        // server within one bound, so a hung request cannot hold the process
        // open (design D6). Persisting after the stop keeps the snapshot's
        // active slot consistent with the stopped player.
        let deadline = Instant::now() + SHUTDOWN_FINALIZE_HARD_BOUND;
        // An Emby Session device keeps the rest of the queue when the Owner
        // exits (design D15): the hand-over job's ack shares this shutdown
        // bound, and the active item plays on.
        crate::emby_session::handover::hand_over(self, deadline);
        self.player.stop_for_shutdown(remaining(deadline));
        self.player.join_or_timeout(remaining(deadline));
        if let Some(tx) = &self.queue_persist_tx {
            let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(0);
            if tx
                .send(super::super::QueuePersistenceRequest::Flush(ack_tx))
                .is_ok()
            {
                let _ = ack_rx.recv();
            }
        }
        self.persist_on_shutdown();
        EventOutcome::SHUTDOWN
    }

    /// Persists the owner queue and the Named queues as the process stops. The
    /// worker is already flushed, so both writes happen here, before the
    /// process exits.
    fn persist_on_shutdown(&mut self) {
        if self.role != DaemonRole::Local {
            return;
        }
        if let Err(error) = self.persist_owner_queue() {
            tracing::error!(name: "daemon.queue_state_persist.failed", target: "queue", error = %error, "failed to persist Stay-alive queue on shutdown");
        }
        if let Err(error) = self.persist_named_queues() {
            tracing::error!(name: "daemon.named_queues_persist.failed", target: "queue", error = %error, "failed to persist the Named queues on shutdown");
        }
    }
}

/// The wire form of one [`crate::ShareRefusalReason`], so the Owner's answer
/// names the rule the track breaks without the Client knowing a daemon type
/// (design D8).
fn share_rejection(reason: crate::ShareRefusalReason) -> mbv_ctrl::FilesystemShareRejection {
    match reason {
        crate::ShareRefusalReason::ServiceDisabled => {
            mbv_ctrl::FilesystemShareRejection::ServiceDisabled
        }
        crate::ShareRefusalReason::LibraryNotAdded => {
            mbv_ctrl::FilesystemShareRejection::LibraryNotAdded
        }
        crate::ShareRefusalReason::OutsideLibrary => {
            mbv_ctrl::FilesystemShareRejection::OutsideLibrary
        }
        crate::ShareRefusalReason::NotAudioFile => mbv_ctrl::FilesystemShareRejection::NotAudioFile,
        crate::ShareRefusalReason::Unreadable => mbv_ctrl::FilesystemShareRejection::Unreadable,
    }
}

/// Whether a packaged owner has no stored setup of `kind`, so it rejects that
/// kind's `ApplyServiceSetup` on every transport with `UnsupportedService`
/// (design D3, D8): its Audiobookshelf and Subsonic credentials arrive as Queue
/// credentials, and a Filesystem track is served by the Owner that holds the
/// file. Its Emby setup is its own, stored by `mbvd --connect emby`.
fn packaged_setup_unsupported(kind: mbv_queue::ServiceKind) -> bool {
    matches!(
        kind,
        mbv_queue::ServiceKind::Audiobookshelf
            | mbv_queue::ServiceKind::Subsonic
            | mbv_queue::ServiceKind::Filesystem
    )
}
