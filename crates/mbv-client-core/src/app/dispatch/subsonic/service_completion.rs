//! The Subsonic worker completions (change `add-subsonic-service`, tasks 8.1
//! and 8.2): the setup validation's answer, which either commits the candidate
//! or asks before replacing a setup of a different server, the startup
//! worker's answer, and a worker that stopped without answering.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::{
    SubsonicStartupCompletion, SubsonicValidatedCandidate, SubsonicWorkerStep,
    classify_subsonic_failure,
};
use crate::app::state::service_setup::{SetupCompletion, SetupService};
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_subsonic::SubsonicError;

impl App {
    /// Apply a validated Subsonic setup (spec `subsonic-service` *Setup
    /// validates before commit*): the setup lifecycle drops a completion from a
    /// superseded attempt and rolls back a failed one, and a candidate reaches
    /// [`Self::commit_subsonic_candidate`].
    pub(in crate::app) fn apply_subsonic_setup_completion(
        &mut self,
        completion: SetupCompletion<SubsonicValidatedCandidate, SubsonicError>,
    ) {
        self.settle_setup(
            SetupService::Subsonic,
            completion,
            Self::commit_subsonic_candidate,
        );
    }

    /// Commit a validated candidate: one for the committed server commits at
    /// once, and one for a different server asks no question before it replaces
    /// the committed setup.
    fn commit_subsonic_candidate(
        &mut self,
        generation: SetupGeneration,
        previous_state: ServiceState,
        candidate: SubsonicValidatedCandidate,
    ) {
        let existing = self.config.lock().unwrap().subsonic_setup.clone();
        if existing
            .as_ref()
            .is_some_and(|setup| setup.server_url != candidate.setup.server_url)
        {
            // A different server is a Service replacement, and the save the
            // user pressed is the whole answer: the committed setup and
            // everything it owned go, with no confirmation in between (spec
            // `service-management`).
            self.replace_subsonic_setup(generation, previous_state, candidate);
            return;
        }
        self.commit_subsonic_setup(generation, previous_state, candidate);
    }

    /// Store the candidate's setup and password through the Subsonic
    /// lifecycle, report Ready with the client the validation built, and run
    /// the one post-Ready step every commit shares
    /// ([`Self::load_subsonic_music_folders`], design D1). A failed commit
    /// restores the state the attempt started from and reports it in a toast.
    fn commit_subsonic_setup(
        &mut self,
        generation: SetupGeneration,
        previous_state: ServiceState,
        candidate: SubsonicValidatedCandidate,
    ) {
        let setup = candidate.setup.clone();
        let levels = candidate.levels;
        match mbv_config::persist_subsonic_setup_and_secret(&candidate.setup, &candidate.password) {
            Ok(revision) => {
                let mut committed = setup.clone();
                committed.revision = revision;
                self.config.lock().unwrap().subsonic_setup = Some(committed);
                self.subsonic_runtime
                    .commit_ready(generation, candidate.client);
                // The form's layout lands after the setup it belongs to and
                // before the folders relist, so a Save that names another shape
                // lists into it with no restart (change
                // `unify-service-setup-lifecycle`, design D9).
                self.commit_subsonic_layout(levels);
                // A commit holds no folder list of its own, so the committed
                // setup runs the shared post-Ready step at once: the answer
                // stores the folders and starts the level warm-up, as the Emby
                // setup's does. A first setup would otherwise list nothing
                // until the next startup, leaving its Music library empty until
                // a restart.
                self.load_subsonic_music_folders();
                // The Save landed, so the window refills the fields it typed
                // into (design D4).
                self.setup_saved(SetupService::Subsonic);
                self.signal_subsonic_local_owner(revision);
                self.flash(
                    format!(
                        "Subsonic {} is ready for {}",
                        setup.server_url, setup.username
                    ),
                    ToastSeverity::Success,
                );
            }
            Err(error) => self.fail_setup(
                SetupService::Subsonic,
                generation,
                previous_state,
                format!("Could not save Subsonic setup: {error}"),
            ),
        }
    }

    /// Apply a Subsonic worker's answer (change `add-subsonic-service`, task
    /// 8.2): the startup worker's `ping`, which proves the credential and
    /// reports Ready with the client it built, then hands over to the one
    /// post-Ready step ([`Self::load_subsonic_music_folders`], design D1); and
    /// that step's folder list, which the runtime stores before the Music
    /// warm-up starts. A rejected credential reports Needs authentication and
    /// every other failure Unavailable, with the stored credential kept (spec
    /// `subsonic-service` *Subsonic is a singleton Remote Service*, *Every
    /// request is bounded and failures are classified*). A completion from a
    /// superseded generation is dropped whole, and no other Service is touched
    /// either way.
    pub(in crate::app) fn apply_subsonic_startup_completion(
        &mut self,
        completion: SubsonicStartupCompletion,
    ) {
        if !self.subsonic_runtime.accepts(completion.generation) {
            tracing::debug!(name: "startup.subsonic.stale_completion_ignored", target: "startup", "ignored stale Subsonic startup completion");
            return;
        }
        match completion.result {
            Ok(SubsonicWorkerStep::Pinged(client)) => {
                if self
                    .subsonic_runtime
                    .commit_ready(completion.generation, client)
                {
                    // The credential is good and the Service is Ready, so the
                    // shared step runs: it lists the Music folders and, once
                    // they land, warms the levels they browse by.
                    self.load_subsonic_music_folders();
                }
            }
            Ok(SubsonicWorkerStep::Listed(folders)) => {
                self.subsonic_runtime.folders = folders;
                // The Music folders are known now, so the level warm-up
                // starts: the Emby warm-up's own Ready hook.
                self.spawn_subsonic_music_group_warmup();
            }
            Err(error) => {
                let state = classify_subsonic_failure(&error);
                self.subsonic_runtime.complete(completion.generation, state);
                self.flash(
                    if state == ServiceState::NeedsAuthentication {
                        "Subsonic rejected its saved credential; set it up again".to_string()
                    } else {
                        format!("Subsonic unavailable: {error}")
                    },
                    ToastSeverity::Warning,
                );
            }
        }
    }

    /// Report a startup worker that stopped without answering: the Service
    /// reports the state its stored setup leaves, never a launch stuck in
    /// Connecting.
    pub(in crate::app) fn handle_subsonic_startup_worker_disconnect(
        &mut self,
        generation: SetupGeneration,
    ) {
        if !self.subsonic_runtime.accepts(generation) {
            return;
        }
        let config = self.config.lock().unwrap().clone();
        let state = crate::app::state::service_runtime::startup_disconnect_state(
            config.subsonic_setup.is_some(),
            mbv_config::load_service_secret(mbv_queue::ServiceKind::Subsonic).is_some(),
        );
        self.subsonic_runtime.complete(generation, state);
    }
}
