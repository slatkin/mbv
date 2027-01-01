use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::inbox::AppEvent;
use crate::app::state::service_setup::{
    CompletionGuard, ServiceSetupEvent, SetupCompletion, SetupService,
};
use mbv_core::service_runtime::ServiceState;

impl App {
    fn signal_running_local_daemon(&mut self, revision: u64) {
        let signal = mbv_remote_player::signal_local_daemon_service_setup(
            mbv_queue::ServiceKind::Audiobookshelf,
            revision,
        )
        .map_err(|error| error.to_string());
        self.report_refused_owner_signal(signal);
    }

    pub(in crate::app) fn clear_audiobookshelf_authentication(
        &mut self,
    ) -> Result<(), mbv_config::ConfigError> {
        let current_generation = self.audiobookshelf_runtime.generation();
        self.stop_audiobookshelf_socket();
        self.audiobookshelf_runtime
            .cancel_setup(current_generation, ServiceState::NeedsAuthentication);
        self.clear_audiobookshelf_catalog();
        self.stop_active_service_playback(mbv_queue::ServiceKind::Audiobookshelf);
        self.audiobookshelf_runtime.committed = None;
        mbv_config::clear_service_secret_result(mbv_queue::ServiceKind::Audiobookshelf)
    }

    /// The one Audiobookshelf step after the credential is known good (design
    /// D1): open the Socket.IO connection that carries listening progress and
    /// load the committed setup's library, both under the committed
    /// generation. A commit carries neither a connection nor a library of its
    /// own, so the startup completion calls this after its credential check and
    /// every commit path calls it after `commit_ready`, with no restart and no
    /// second credential check. The load is issued under that generation, so
    /// the gate accepts its answer, which fills the Browse shelves.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub(in crate::app) fn start_audiobookshelf_after_ready(
        &mut self,
        generation: mbv_core::service_runtime::SetupGeneration,
    ) {
        self.start_audiobookshelf_socket(generation);
        let (in_flight, guard) = CompletionGuard::issue(
            self.inbox.sender(),
            generation,
            ServiceSetupEvent::AudiobookshelfCatalog,
        );
        self.setup.audiobookshelf_catalog_rx = Some(in_flight);
        crate::app::dispatch::session::service_startup::start_audiobookshelf_catalog(
            self.config.lock().unwrap().clone(),
            generation,
            guard,
        );
    }

    /// Settle a finished Audiobookshelf Save (design D5): a superseded attempt
    /// applies nothing, a failed one rolls back, and a candidate commits.
    pub(in crate::app) fn apply_audiobookshelf_setup_completion(
        &mut self,
        completion: SetupCompletion<
            crate::app::dispatch::session::service_startup::AudiobookshelfValidatedCandidate,
            mbv_audiobookshelf::AudiobookshelfError,
        >,
    ) {
        self.settle_setup(
            SetupService::Audiobookshelf,
            completion,
            Self::commit_audiobookshelf_setup,
        );
    }

    /// Commit a validated Audiobookshelf candidate: a different server is a
    /// Service replacement, and otherwise the candidate becomes the committed
    /// setup.
    fn commit_audiobookshelf_setup(
        &mut self,
        generation: mbv_core::service_runtime::SetupGeneration,
        previous_state: ServiceState,
        candidate: crate::app::dispatch::session::service_startup::AudiobookshelfValidatedCandidate,
    ) {
        let existing = self.config.lock().unwrap().audiobookshelf_setup.clone();
        if existing
            .as_ref()
            .is_some_and(|setup| setup.server_url != candidate.setup.server_url)
        {
            // A different server is a Service replacement, and the
            // save the user pressed is the whole answer: the committed
            // setup and everything it owned go, with no confirmation
            // in between (spec `service-management`).
            self.replace_audiobookshelf_setup(generation, previous_state, candidate);
            return;
        }
        let user = candidate.user.clone();
        let setup = candidate.setup.clone();
        let result = mbv_audiobookshelf::commit_audiobookshelf_candidate(
            mbv_audiobookshelf::AudiobookshelfValidatedSetup::new(
                candidate.setup,
                candidate.user,
                candidate.api_key,
            ),
        );
        let Ok((_, revision)) = result else {
            self.fail_setup(
                SetupService::Audiobookshelf,
                generation,
                previous_state,
                "Could not save Audiobookshelf setup".into(),
            );
            return;
        };
        let mut committed = setup.clone();
        committed.revision = revision;
        self.config.lock().unwrap().audiobookshelf_setup = Some(committed);
        self.audiobookshelf_runtime
            .commit_ready(generation, user.clone());
        // A commit carries no connection and no library of its own,
        // so the shared post-Ready step opens the progress
        // connection and loads the committed server's library now:
        // a first setup would otherwise show no shelves and take no
        // progress until the next launch.
        self.start_audiobookshelf_after_ready(generation);
        // The Save landed, so the window refills the fields it typed
        // into (design D4).
        self.setup_saved(SetupService::Audiobookshelf);
        self.signal_running_local_daemon(revision);
        self.flash(
            format!(
                "Audiobookshelf {} is ready for {}",
                setup.server_url, user.username
            ),
            ToastSeverity::Success,
        );
    }

    pub(in crate::app) fn remove_audiobookshelf_confirmed(&mut self) {
        self.stop_audiobookshelf_socket();
        self.stop_active_service_playback(mbv_queue::ServiceKind::Audiobookshelf);
        if let Err(error) = mbv_config::remove_audiobookshelf_setup_and_secret() {
            // Rollback: restore setup/secret handled inside transaction rollback;
            // The transaction restores durable setup, secret, and queue state;
            // in-memory queues have not been changed on this path.
            self.flash(
                format!("Could not remove Audiobookshelf safely: {error}"),
                ToastSeverity::Error,
            );
            return;
        }

        self.clear_audiobookshelf_catalog();
        self.clear_service_queue_memory(mbv_queue::ServiceKind::Audiobookshelf);
        self.config.lock().unwrap().audiobookshelf_setup = None;
        self.audiobookshelf_runtime.remove_setup();
        // The confirmed removal dropped the saved setup, so the window refills
        // the fields it typed into (design D4).
        self.setup_saved(SetupService::Audiobookshelf);
        self.signal_running_local_daemon(0);
        self.flash(
            "Audiobookshelf removed; Emby and Feeds remain available".into(),
            ToastSeverity::Success,
        );
    }

    /// Commit `candidate` over a committed setup of a different server: the
    /// save the user pressed is the whole answer, so the previous server's
    /// state and credential go with it and no confirmation stands in between
    /// (spec `service-management`).
    pub(in crate::app) fn replace_audiobookshelf_setup(
        &mut self,
        generation: mbv_core::service_runtime::SetupGeneration,
        previous_state: ServiceState,
        candidate: crate::app::dispatch::session::service_startup::AudiobookshelfValidatedCandidate,
    ) {
        if !self.audiobookshelf_runtime.accepts(generation) {
            return;
        }
        self.stop_active_service_playback(mbv_queue::ServiceKind::Audiobookshelf);
        let user = candidate.user.clone();
        let setup = candidate.setup.clone();

        let result = mbv_audiobookshelf::replace_audiobookshelf_candidate(
            mbv_audiobookshelf::AudiobookshelfValidatedSetup::new(
                candidate.setup,
                candidate.user,
                candidate.api_key,
            ),
            || Ok(()),
            || {},
        );
        match result {
            Ok((_, revision)) => {
                self.audiobookshelf_runtime
                    .cancel_setup(generation, previous_state);
                let replacement_generation = self.audiobookshelf_runtime.generation();
                self.clear_audiobookshelf_catalog();
                self.clear_service_queue_memory(mbv_queue::ServiceKind::Audiobookshelf);
                let mut committed = setup.clone();
                committed.revision = revision;
                self.config.lock().unwrap().audiobookshelf_setup = Some(committed);
                self.audiobookshelf_runtime
                    .commit_ready(replacement_generation, user.clone());
                // The clear dropped the old server's library, and the
                // replacement holds none of its own: the shared post-Ready step
                // opens the new server's progress connection and loads its
                // library now, with no restart.
                self.start_audiobookshelf_after_ready(replacement_generation);
                // The confirmed replacement saved a new setup, so the window
                // refills the fields it typed into (design D4).
                self.setup_saved(SetupService::Audiobookshelf);
                self.signal_running_local_daemon(revision);
                self.flash(
                    format!(
                        "Audiobookshelf {} is ready for {}",
                        setup.server_url, user.username
                    ),
                    ToastSeverity::Success,
                );
            }
            Err(error) => {
                self.audiobookshelf_runtime.state = previous_state;
                self.flash(
                    format!("Could not replace Audiobookshelf safely: {error}"),
                    ToastSeverity::Error,
                );
            }
        }
    }

    // ---- Audiobookshelf Socket.IO lifecycle (tasks 2.5-2.6) ----

    /// Open an Audiobookshelf Socket.IO connection for the given setup
    /// generation. Shuts down any existing socket first (for replace).
    pub(in crate::app) fn start_audiobookshelf_socket(
        &mut self,
        generation: mbv_core::service_runtime::SetupGeneration,
    ) {
        // Shutdown any existing socket first (replace scenario).
        self.stop_audiobookshelf_socket();

        let Some((setup, key)) =
            crate::app::dispatch::session::service_startup::audiobookshelf_setup_and_key(
                &self.config.lock().unwrap(),
            )
        else {
            return;
        };
        let Some(url) = mbv_audiobookshelf::socket::socket_url(&setup.server_url) else {
            return;
        };
        let tag = self.audiobookshelf_socket_tag;
        let sender = self.inbox.sender();
        self.audiobookshelf_socket_tx =
            Some(mbv_audiobookshelf::socket::start(url, key, move |event| {
                sender.send(AppEvent::AudiobookshelfSocket { tag, event })
            }));
        self.audiobookshelf_socket_generation = Some(generation);
    }

    /// Shut down the Audiobookshelf Socket.IO connection (if any) and move
    /// the socket tag on, so its buffered events are ignored.
    pub(in crate::app) fn stop_audiobookshelf_socket(&mut self) {
        if let Some(tx) = self.audiobookshelf_socket_tx.take() {
            let _ = tx.send(());
        }
        self.audiobookshelf_socket_tag += 1;
        self.audiobookshelf_socket_generation = None;
    }

    /// Handle a decoded socket event. The progress-merge body (task 3.1-3.3)
    /// is delegated to `apply_audiobookshelf_socket_progress`.
    pub(in crate::app) fn handle_audiobookshelf_socket_event(
        &mut self,
        ev: mbv_audiobookshelf::socket::SocketEvent,
    ) {
        match ev {
            // Authenticated is a deliberate no-op here; Open, ConnectAck are
            // consumed by the background thread and never forwarded to the
            // app.
            mbv_audiobookshelf::socket::SocketEvent::Authenticated
            | mbv_audiobookshelf::socket::SocketEvent::Open { .. }
            | mbv_audiobookshelf::socket::SocketEvent::ConnectAck => {}
            mbv_audiobookshelf::socket::SocketEvent::InvalidToken => {
                // Task 2.3: surface the same ABS authentication failure
                // classification used elsewhere; do NOT clear the installed
                // API key alone from this.
                self.audiobookshelf_runtime.state = ServiceState::NeedsAuthentication;
                self.flash(
                    "Audiobookshelf rejected its credential over the socket connection".into(),
                    ToastSeverity::Warning,
                );
            }
            mbv_audiobookshelf::socket::SocketEvent::ProgressUpdated(progress) => {
                self.apply_audiobookshelf_socket_progress(&progress);
            }
        }
    }

    /// Apply a `user_item_progress_updated` event from the socket.
    ///
    /// Generation-gate, skip the active Player-owned slot, relay progress to
    /// the home owner, and merge the event into browse state without a REST call.
    fn apply_audiobookshelf_socket_progress(
        &mut self,
        progress: &mbv_audiobookshelf::socket::AudiobookshelfProgress,
    ) {
        // Task 3.3: drop events from a superseded connection generation.
        let Some(r#gen) = self.audiobookshelf_socket_generation else {
            return;
        };
        if !self.audiobookshelf_runtime.accepts(r#gen) {
            return;
        }

        // Task 3.2: never touch the actively Player-owned slot.
        let content_id = mbv_queue::QueueItemContentId::Audiobookshelf {
            library_item_id: progress.library_item_id.clone(),
            episode_id: progress.episode_id.clone(),
        };
        if self.player_owns_active_match(&content_id) {
            return;
        }

        // Task 3.1: only merge when the episode is known in browse or
        // queue (the socket spec says unmatched episodes SHALL apply
        // no change — no browse-map insert, unlike the daemon route).
        let known = self.audiobookshelf_browse.iter().any(|state| {
            state.has_episode_progress(&progress.library_item_id, &progress.episode_id)
                || state
                    .detail_cache
                    .get(&progress.library_item_id)
                    .is_some_and(|eps| {
                        eps.iter().any(|ep| {
                            ep.library_item_id == progress.library_item_id
                                && ep.episode_id == progress.episode_id
                        })
                    })
        }) || self.local_view.slots().iter().any(|slot| {
            slot.item.as_audiobookshelf().is_some_and(|ep| {
                ep.library_item_id == progress.library_item_id
                    && ep.episode_id == progress.episode_id
            })
        });
        if !known {
            return;
        }

        // Task 3.1: merge in place (no REST call) via the existing
        // shared reconcile path that the daemon-route ack also uses.
        let update = mbv_ctrl::ProgressUpdate {
            content_id,
            position_ticks: crate::app::dispatch::audiobookshelf::browse::seconds_to_ticks(
                progress.current_time_seconds,
            ),
            finished: progress.is_finished,
        };
        let result = {
            let player = self.queue_link(crate::app::QueueLink::Local);
            player.remote().send_queue_op(
                mbv_remote_player::QueueOp::ApplyProgress {
                    updates: vec![update],
                },
                None,
            )
        };
        if let Err(error) = result {
            self.flash(error.to_string(), ToastSeverity::Warning);
        }
        self.reconcile_audiobookshelf_progress(
            &progress.library_item_id,
            &progress.episode_id,
            progress.current_time_seconds,
            progress.is_finished,
        );
    }

    /// Returns `true` when the active slot in the Player owner's queue matches
    /// the given provider-qualified content identity. Shared by the socket
    /// merge and the accepted-mark local apply (standard-media-context-menus
    /// design D6): both paths must leave the actively owned session untouched.
    pub(in crate::app) fn player_owns_active_match(
        &self,
        content_id: &mbv_queue::QueueItemContentId,
    ) -> bool {
        let status = self.player.status_snapshot();
        status.active
            && self
                .playback_queue()
                .item_at(status.current_idx)
                .is_some_and(|item| item.content_id() == *content_id)
    }
}
