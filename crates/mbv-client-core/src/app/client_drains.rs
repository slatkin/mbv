//! The Client-neutral drain bodies (design D7 of `extract-client-core`): every
//! per-tick drain whose work is `App` state, not a Client's surfaces. They sit
//! beside [`crate::app::client_core`], which sequences them: the core owns the
//! order, this module owns the event semantics.
//!
//! A Client's tick host decides *when* a phase runs and owns what follows it —
//! its projections, its mount sync, its own lifecycle. A phase whose event
//! stream carries Client-owned lifecycle hands that event back as
//! [`ClientLifecycle`] instead of acting on it: the TUI Client swaps its
//! terminal, a GUI Client has no terminal or panel to swap.
//!
//! A drain that mixes `App` state with Client-owned state is split here at
//! that seam, named on each method. The shell's Client-owned half is in
//! the TUI shell's `run::drains`.

use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use mbv_ctrl::player::PlayerEvent;
use mbv_ui_model::playback::QueueLink;

use crate::app::App;
use crate::app::dispatch::library::stores::ClientLibraryStores;
use crate::app::dispatch::session::player_event::PlayerEventFlow;
use crate::app::dispatch::session::services_forms::SetupService;
use crate::app::state::playback::HomeContent;

/// A Client-owned lifecycle event the App hands back instead of handling: the
/// process side it acts on belongs to the Client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientLifecycle {
    /// The Owner toggles this Client's pinned window. Only a Client that
    /// advertised `pinned-window` receives it; the App never dispatches it.
    TogglePinnedWindow,
    /// The Owner pins (`true`) or unpins (`false`) this Client's window. Only a
    /// Client that advertised `pinned-window` receives it; the App never
    /// dispatches it.
    SetPinnedWindow { pinned: bool },
}

impl ClientLifecycle {
    /// The Client-owned event behind one `PlayerEvent`, if it is one. Both
    /// Owner links carry them, and the App must never dispatch them. Every
    /// other Owner event stays App business, so `None` classifies, it does not
    /// hide a variant a Client should act on.
    fn from_player_event(event: &PlayerEvent) -> Option<Self> {
        match event {
            PlayerEvent::TogglePinnedWindow => Some(Self::TogglePinnedWindow),
            PlayerEvent::SetPinnedWindow { pinned } => {
                Some(Self::SetPinnedWindow { pinned: *pinned })
            }
            _ => None,
        }
    }
}

/// One step of the player-event drain: the active Owner link's events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerEventDrain {
    /// No player event was pending.
    Empty,
    /// The App handled the event. `restart` mirrors
    /// [`PlayerEventFlow::RestartLoop`]: playback asked the loop to restart the
    /// iteration.
    Handled { restart: bool },
    /// A Client-owned lifecycle event; the App never saw it.
    Client(ClientLifecycle),
}

/// One step of the suspended home-link drain: the Owner link a peer
/// connection holds while the App is attached elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeEventDrain {
    /// No suspended home link exists, or it holds no event.
    Empty,
    /// The App handled the event.
    Consumed,
    /// A Client-owned lifecycle event; the App never saw it.
    Client(ClientLifecycle),
}

/// What one startup-worker drain applied.
#[derive(Debug, Default)]
pub struct StartupWorkerDrain {
    /// A completion or a worker disconnect landed.
    pub events: bool,
    /// Home content a completion rebuilt, for the Client that presents Home.
    pub home: Option<HomeContent>,
    /// The drain applied a successful Emby startup, so the client is installed
    /// and Ready. The GUI Client starts its playback-target discovery on this
    /// fact (add-gui-library-panel design D11); the TUI Client's tick is
    /// unaffected and ignores it.
    pub emby_started: bool,
}

/// The startup-drain contract: the App stores its own copy so the
/// presenting Client's assignment is the same facts; a Client that keeps no
/// shell state (the GUI) reads the stored one. A prior completion's snapshot
/// is replaced only when a rebuild ran (row 6.1). Both paths evict the
/// Recently added sources a rebuilt library set dropped (row 6.2): the
/// eviction is App-neutral, the shell's own assignment just re-runs it.
fn store_drained_home(app: &mut App, drain: &mut StartupWorkerDrain, home: Option<HomeContent>) {
    if let Some(content) = home {
        app.home_content = content.clone();
        let _ = app.evict_gone_home_recently_added();
        drain.home = Some(content);
    }
}

impl App {
    /// Drain the Emby startup and Emby setup worker channels. Each channel
    /// delivers its one completion to this drain, which applies it through the
    /// App-side completion handlers; the rebuilt Home content is handed back
    /// for the Client that presents Home, and the App stores its own copy.
    pub fn drain_startup_workers(&mut self) -> StartupWorkerDrain {
        let mut drain = StartupWorkerDrain::default();
        if let Some(worker) = self.setup.emby_startup_rx.take() {
            let generation = worker.generation;
            match worker.rx.try_recv() {
                // Emby bootstrap wrote Home content; a stale or errored
                // completion returns None.
                Ok(completion) => {
                    drain.events = true;
                    let home = self.apply_emby_completion(completion);
                    drain.emby_started |= home.is_some();
                    store_drained_home(self, &mut drain, home);
                }
                Err(TryRecvError::Empty) => self.setup.emby_startup_rx = Some(worker),
                Err(TryRecvError::Disconnected) => {
                    drain.events = true;
                    self.handle_emby_startup_worker_disconnect(generation);
                }
            }
        }
        if let Some(rx) = self.setup.emby_setup_rx.take() {
            // Emby setup drain re-bootstraps Home content; a stale or declined
            // completion returns None.
            match rx.try_recv() {
                Ok(completion) => {
                    drain.events = true;
                    let home = self.apply_emby_setup_completion(completion);
                    drain.emby_started |= home.is_some();
                    store_drained_home(self, &mut drain, home);
                }
                Err(TryRecvError::Empty) => self.setup.emby_setup_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    drain.events = true;
                    self.handle_emby_setup_worker_disconnect();
                }
            }
        }
        drain.events |= self.drain_emby_account_name();
        if let Some(rx) = self.setup.emby_test_rx.take() {
            match rx.try_recv() {
                Ok(completion) => {
                    drain.events = true;
                    self.report_setup_test(
                        SetupService::Emby,
                        "Emby setup checks out",
                        completion.result.map_err(|error| error.to_string()),
                    );
                }
                Err(TryRecvError::Empty) => self.setup.emby_test_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    drain.events = true;
                    self.setup.emby_test_rx = None;
                    self.end_setup_attempt(SetupService::Emby);
                }
            }
        }
        if let Some(rx) = self.setup.snapcast_test_rx.take() {
            match rx.try_recv() {
                Ok(completion) => {
                    drain.events = true;
                    self.report_setup_test(
                        SetupService::Snapcast,
                        "Snapcast setup checks out",
                        completion.result.map_err(|error| error.to_string()),
                    );
                }
                Err(TryRecvError::Empty) => self.setup.snapcast_test_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    drain.events = true;
                    self.setup.snapcast_test_rx = None;
                    self.end_setup_attempt(SetupService::Snapcast);
                }
            }
        }
        if let Some(rx) = self.setup.snapcast_setup_rx.take() {
            match rx.try_recv() {
                Ok(completion) => {
                    drain.events = true;
                    self.apply_snapcast_setup_completion(completion);
                }
                Err(TryRecvError::Empty) => self.setup.snapcast_setup_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    drain.events = true;
                    self.handle_snapcast_setup_worker_disconnect();
                }
            }
        }
        drain.events |= self.drain_subsonic_workers();
        drain.events |= self.drain_opds_workers();
        drain.events |= self.drain_filesystem_worker();
        drain
    }

    /// Drain the Filesystem folder read (change `add-filesystem-service`, task
    /// 7.1), answering whether it produced work.
    fn drain_filesystem_worker(&mut self) -> bool {
        let Some(worker) = self.setup.filesystem_folder_rx.take() else {
            return false;
        };
        match worker.rx.try_recv() {
            Ok(completion) => {
                self.apply_filesystem_folder_completion(completion);
                true
            }
            Err(TryRecvError::Empty) => {
                self.setup.filesystem_folder_rx = Some(worker);
                false
            }
            Err(TryRecvError::Disconnected) => {
                self.handle_filesystem_folder_worker_disconnect(worker.generation);
                true
            }
        }
    }

    /// Drain the three OPDS Service channels (change `add-opds-ebook-reader`,
    /// task 5.1: the setup validation, the setup Test, and the startup worker),
    /// answering whether one of them produced work.
    fn drain_opds_workers(&mut self) -> bool {
        let mut produced = false;
        if let Some(rx) = self.setup.opds_test_rx.take() {
            match rx.try_recv() {
                Ok(completion) => {
                    produced = true;
                    self.report_setup_test(
                        SetupService::Opds,
                        "OPDS setup checks out",
                        completion.result.map_err(|error| error.to_string()),
                    );
                }
                Err(TryRecvError::Empty) => self.setup.opds_test_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    produced = true;
                    self.setup.opds_test_rx = None;
                    self.end_setup_attempt(SetupService::Opds);
                }
            }
        }
        if let Some(rx) = self.setup.opds_setup_rx.take() {
            match rx.try_recv() {
                Ok(completion) => {
                    produced = true;
                    self.apply_opds_setup_completion(completion);
                }
                Err(TryRecvError::Empty) => self.setup.opds_setup_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    produced = true;
                    self.handle_opds_setup_worker_disconnect();
                }
            }
        }
        if let Some(rx) = self.setup.opds_startup_rx.take() {
            match rx.rx.try_recv() {
                Ok(completion) => {
                    produced = true;
                    self.apply_opds_startup_completion(completion);
                }
                Err(TryRecvError::Empty) => self.setup.opds_startup_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    produced = true;
                    self.handle_opds_startup_worker_disconnect(rx.generation);
                }
            }
        }
        produced
    }

    /// Drain the three Subsonic Service channels (change
    /// `add-subsonic-service`: the setup validation, the setup Test, and the
    /// startup worker), answering whether one of them produced work.
    fn drain_subsonic_workers(&mut self) -> bool {
        let mut produced = false;
        if let Some(rx) = self.setup.subsonic_test_rx.take() {
            match rx.try_recv() {
                Ok(completion) => {
                    produced = true;
                    self.report_setup_test(
                        SetupService::Subsonic,
                        "Subsonic setup checks out",
                        completion.result.map_err(|error| error.to_string()),
                    );
                }
                Err(TryRecvError::Empty) => self.setup.subsonic_test_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    produced = true;
                    self.setup.subsonic_test_rx = None;
                    self.end_setup_attempt(SetupService::Subsonic);
                }
            }
        }
        if let Some(rx) = self.setup.subsonic_setup_rx.take() {
            match rx.try_recv() {
                Ok(completion) => {
                    produced = true;
                    self.apply_subsonic_setup_completion(completion);
                }
                Err(TryRecvError::Empty) => self.setup.subsonic_setup_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    produced = true;
                    self.handle_subsonic_setup_worker_disconnect();
                }
            }
        }
        if let Some(rx) = self.setup.subsonic_startup_rx.take() {
            match rx.rx.try_recv() {
                Ok(completion) => {
                    produced = true;
                    self.apply_subsonic_startup_completion(completion);
                }
                Err(TryRecvError::Empty) => self.setup.subsonic_startup_rx = Some(rx),
                Err(TryRecvError::Disconnected) => {
                    produced = true;
                    self.handle_subsonic_startup_worker_disconnect(rx.generation);
                }
            }
        }
        produced
    }

    /// Drain one event from the suspended home link. It has no tick of its own,
    /// so a Client consumes every pending event before it returns.
    ///
    /// The suspended home link is not the active owner; its output state must
    /// never drive `App::playback_output`, which mirrors the active owner's
    /// last `CtrlEvent::PlaybackOutput` (cast-owner-output design D13). The
    /// active link's dispatch arm in `handle_player_event` owns that state.
    pub fn drain_home_event(&mut self) -> HomeEventDrain {
        let event = if self.suspended_local.is_some() {
            self.deferred_home_events
                .pop_front()
                .or_else(|| self.queue_link(QueueLink::Local).1.try_recv().ok())
        } else {
            None
        };
        let Some(event) = event else {
            return HomeEventDrain::Empty;
        };
        if let Some(lifecycle) = ClientLifecycle::from_player_event(&event) {
            return HomeEventDrain::Client(lifecycle);
        }
        match event {
            PlayerEvent::UnifiedQueueUpdated(snapshot) => self.adopt_home_snapshot(&snapshot),
            PlayerEvent::QueueOpResult {
                op,
                outcome: mbv_ctrl::QueueOpOutcome::Applied(snapshot),
            } => {
                // The new-queue control's own answer is not a queue snapshot
                // (design D8): it ends that request and opens the queue it
                // names.
                if !self.take_new_queue_answer(op, Some(&snapshot)) {
                    self.adopt_home_snapshot(&snapshot);
                }
            }
            // The one home-link playback event the pending-delete path needs: a
            // confirmed removal of the now-playing row stops the shown (local)
            // owner and removes the slot from the `Stopped` that answers that
            // stop. Every other playback event of the suspended link belongs to
            // the local run's presentation, which the active link owns.
            PlayerEvent::Stopped {
                slot_id, consume, ..
            } => self.finish_home_stop(slot_id, consume),
            // A rejected answer ends the Named-queue command it answers and
            // tells the user why (design D8); an edit's own rejection already
            // flashed from the pump that waited for it, so an op that ends no
            // Named-queue command stays silent.
            PlayerEvent::QueueOpResult {
                op,
                outcome: mbv_ctrl::QueueOpOutcome::Rejected(reason),
            } => {
                self.report_named_queue_rejection(op, reason);
            }
            PlayerEvent::RemoteDisconnected(_) => {
                self.suspended_local = None;
                self.raise_daemon_lost_modal();
            }
            PlayerEvent::DaemonShutdownAnnounced => {
                self.handle_daemon_shutdown_announced(true);
            }
            PlayerEvent::PlaybackOutput(_) => {
                tracing::debug!(name: "home_link.playback_output.ignored", target: "shell", "ignoring playback-output event from the suspended home link");
            }
            // The local Owner sends its output-device state only on change
            // (design D8 of `output-priority`), so a state that arrives while a
            // peer holds the active link must be kept here: the Owner will not
            // send it again when the Client returns to local.
            PlayerEvent::OutputDevices(state) => self.audio_output_state = Some(state),
            // The suspended home link is the local Owner's link too, so the
            // Named-queue traffic a GUI Client negotiated arrives here while a
            // peer holds the active link (gui-named-queues design D7).
            PlayerEvent::NamedQueue(event) => self.adopt_named_queue_event(event),
            // The local Owner is still this Client's window owner while a peer
            // holds the active link, so its requests that the window host a
            // run's mpv core and that the window come forward arrive here
            // (`add-gui-inline-video` design D7, D19). Both are stored, and the
            // Client's window takes them after the tick.
            PlayerEvent::WindowVideoCoreRequest {
                run,
                socket_path,
                options,
            } => {
                self.store_window_video_core_request(run, socket_path, options);
            }
            PlayerEvent::WindowVideoCoreStop { run } => {
                self.withdraw_window_video_core_request(run);
            }
            PlayerEvent::FocusWindow { activation_token } => {
                self.store_focus_window_request(activation_token);
            }
            _ => {}
        }
        HomeEventDrain::Consumed
    }

    /// Drain one event from the active Owner link, adopting its snapshot. The
    /// answer pump defers non-answer events to `deferred_player_events`; they
    /// replay before the live receiver so tick-level handling stays ordered
    /// (row 5.1).
    pub fn drain_player_event(&mut self) -> PlayerEventDrain {
        let event = self
            .deferred_player_events
            .pop_front()
            .or_else(|| self.player_rx.try_recv().ok());
        let Some(event) = event else {
            return PlayerEventDrain::Empty;
        };
        if let Some(lifecycle) = ClientLifecycle::from_player_event(&event) {
            return PlayerEventDrain::Client(lifecycle);
        }
        let flow = self.handle_player_event(event);
        PlayerEventDrain::Handled {
            restart: flow == PlayerEventFlow::RestartLoop,
        }
    }

    /// Take one pending library event and apply its App-owned half
    /// ([`Self::handle_lib_event`]). This is the drain a Client that keeps no
    /// library content state runs.
    ///
    /// A Client that does keep that state joins its own per-event drain to the
    /// same handler instead: the event tree stays crate-internal, so the drain
    /// that reads the events is the Client's, and the App half is this one
    /// handler for both.
    pub fn drain_lib_event(&mut self) -> bool {
        self.drain_lib_event_with_stores(None)
    }

    /// Take one pending library event and apply it through `stores`, the
    /// Client's own library stores (`decouple-client-core` design D4a (c)):
    /// each event applies its collected effects through `stores` after the
    /// event and before the next one. A Client that keeps no such stores
    /// passes `None`, which is what [`Self::drain_lib_event`] does.
    pub(in crate::app) fn drain_lib_event_with_stores(
        &mut self,
        stores: Option<&mut dyn ClientLibraryStores>,
    ) -> bool {
        let Ok(event) = self.channels.lib_rx.try_recv() else {
            return false;
        };
        self.handle_lib_event(event, stores);
        true
    }

    /// Drain ctrl transport commands. Owner actions are resolved inside the
    /// Owner process (tray-pin-swap task 3.5), and the pinned panel and the
    /// Snapclient toggle belong to that process too, which runs those
    /// requests itself: the Client never receives any of them.
    pub fn drain_transport_events(&mut self) -> bool {
        let mut had_events = false;
        while let Ok(transport) = self.transport_rx.try_recv() {
            had_events = true;
            match transport {
                mbv_ctrl::TransportCommand::Step(direction) => {
                    let _ = self.request_relative_step(direction);
                }
                mbv_ctrl::TransportCommand::Player(command) => {
                    let _ = self.player.send_command(command);
                }
                mbv_ctrl::TransportCommand::Stop => {
                    self.player.stop();
                }
                mbv_ctrl::TransportCommand::OwnerAction(_)
                | mbv_ctrl::TransportCommand::TogglePanel
                | mbv_ctrl::TransportCommand::ToggleSnapclient => {}
            }
        }
        had_events
    }

    /// Drain one Emby websocket event into the App. A Client projects the
    /// content it presents after each event; `UserDataChanged` refetches
    /// Continue Watching inside the handler.
    pub fn drain_ws_event(&mut self) -> bool {
        let Ok(event) = self.ws_rx.try_recv() else {
            return false;
        };
        self.handle_ws_event(event);
        true
    }

    /// Drain one Audiobookshelf socket event into the App. A Client projects
    /// the content it presents after each event.
    pub fn drain_audiobookshelf_socket_event(&mut self) -> bool {
        let Ok(event) = self.audiobookshelf_socket_rx.try_recv() else {
            return false;
        };
        self.handle_audiobookshelf_socket_event(event);
        true
    }

    /// Drain every pending Snapcast worker event into the App
    /// (`add-snapcast-service` design D3); the application semantics sit in
    /// `dispatch::session::snapcast_events`. `true` when any event arrived.
    pub fn drain_snapcast_events(&mut self) -> bool {
        let mut had_events = false;
        while let Ok((tag, event)) = self.snapcast_runtime.event_rx.try_recv() {
            had_events = true;
            self.handle_snapcast_event(tag, event);
        }
        had_events
    }

    /// Drain idle-feed items and trigger its 30-minute refetch.
    pub fn drain_idle_feed(&mut self) -> bool {
        let Some(ref mut idle_feed) = self.idle_feed else {
            return false;
        };
        let mut had_events = false;
        while let Ok(items) = idle_feed.items_rx.try_recv() {
            had_events = true;
            idle_feed.items = items;
            idle_feed.current_index = 0;
        }
        // Re-fetch every 30 minutes
        if idle_feed.last_fetch.elapsed() >= Duration::from_mins(30) {
            idle_feed.last_fetch = Instant::now();
            self.spawn_idle_feed_fetch();
        }
        had_events
    }

    /// Periodic maintenance between ticks: delayed settings save, websocket
    /// keepalive, capability refresh, and the window video route the local
    /// Owner link holds.
    ///
    /// # Panics
    ///
    /// Panics while saving when the configuration lock is poisoned: a writer
    /// panicked holding it, and the cached configuration cannot be trusted.
    pub fn run_periodic_maintenance(&mut self) {
        // A re-attached Owner link holds no route offer, so the state this
        // Client last sent is re-stated here, and the setting and the peer's
        // capability stay the only gates (`add-gui-inline-video` design D7).
        self.sync_window_video_route_offer();
        if let Some(at) = self.settings_save_at
            && Instant::now() >= at
        {
            let cfg = self.config.lock().unwrap().clone();
            crate::app::config::save_config_with_ui(&cfg, &self.ui_config_snapshot());
            self.settings_save_at = None;
        }

        // Keep this session visible to other Emby clients
        if let Some(ref tx) = self.ws_send_tx
            && self.last_keepalive.elapsed() >= Duration::from_secs(30)
        {
            let _ = tx.send_text("{\"MessageType\":\"KeepAlive\"}".to_string());
            self.last_keepalive = Instant::now();
        }
        if self.ws_send_tx.is_some() && self.last_capabilities.elapsed() >= Duration::from_secs(600)
        {
            if let Some(client) = self.emby_snapshot() {
                std::thread::spawn(move || client.register_capabilities());
            }
            self.last_capabilities = Instant::now();
        }
    }
}
