//! The Subsonic worker completions (change `add-subsonic-service`, tasks 8.1
//! and 8.2): the setup validation's answer, which either commits the candidate
//! or asks before replacing a setup of a different server, the startup
//! worker's answer, and a worker that stopped without answering.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::{
    SubsonicSetupCompletion, SubsonicStartupCompletion, SubsonicValidatedCandidate,
    classify_subsonic_failure,
};
use mbv_core::service_runtime::{ServiceState, SetupGeneration};

impl App {
    /// Apply a validated Subsonic setup (spec `subsonic-service` *Setup
    /// validates before commit*): a candidate for the committed server commits
    /// at once, and one for a different server asks before it replaces the
    /// committed setup. A completion from a superseded attempt is dropped whole.
    pub(in crate::app) fn apply_subsonic_setup_completion(
        &mut self,
        completion: SubsonicSetupCompletion,
    ) {
        if !self.subsonic_runtime.accepts(completion.generation) {
            tracing::debug!(name: "setup.subsonic.stale_completion_ignored", target: "setup", "ignored stale Subsonic setup completion");
            return;
        }
        match completion.result {
            Ok(candidate) => {
                let existing = self.config.lock().unwrap().subsonic_setup.clone();
                if existing
                    .as_ref()
                    .is_some_and(|setup| setup.server_url != candidate.setup.server_url)
                {
                    self.subsonic_runtime
                        .complete(completion.generation, completion.previous_state);
                    self.ask_subsonic_replacement(
                        candidate,
                        completion.previous_state,
                        completion.generation,
                    );
                    return;
                }
                self.commit_subsonic_setup(
                    completion.generation,
                    completion.previous_state,
                    candidate,
                );
            }
            // A rejected credential or an unreachable server leaves the
            // previous setup, credential, and Service state exactly as they
            // were: only the form reports the failure.
            Err(error) => {
                self.subsonic_runtime
                    .complete(completion.generation, completion.previous_state);
                if let Some(form) = self.setup.subsonic_setup_form.as_mut() {
                    form.busy = false;
                    form.error = error.to_string();
                }
            }
        }
    }

    /// Store the candidate's setup and password through the Subsonic
    /// lifecycle, then report Ready with the client the validation built. A
    /// failed commit restores the state the attempt started from and reports it
    /// on the form.
    fn commit_subsonic_setup(
        &mut self,
        generation: SetupGeneration,
        previous_state: ServiceState,
        candidate: SubsonicValidatedCandidate,
    ) {
        let setup = candidate.setup.clone();
        match mbv_config::persist_subsonic_setup_and_secret(&candidate.setup, &candidate.password) {
            Ok(revision) => {
                let mut committed = setup.clone();
                committed.revision = revision;
                self.config.lock().unwrap().subsonic_setup = Some(committed);
                self.subsonic_runtime
                    .commit_ready(generation, candidate.client);
                // A commit holds no folder list of its own, so the committed
                // setup lists its Music folders at once: the answer stores them
                // and starts the level warm-up, as the Emby setup's does. A
                // first setup would otherwise list nothing until the next
                // startup, leaving its Music library empty until a restart.
                self.list_subsonic_music_folders();
                self.setup.subsonic_setup_form = None;
                self.signal_subsonic_local_owner(revision);
                self.flash(
                    format!(
                        "Subsonic {} is ready for {}",
                        setup.server_url, setup.username
                    ),
                    ToastSeverity::Success,
                );
            }
            Err(error) => {
                self.subsonic_runtime.complete(generation, previous_state);
                if let Some(form) = self.setup.subsonic_setup_form.as_mut() {
                    form.busy = false;
                    form.error = format!("Could not save Subsonic setup: {error}");
                }
            }
        }
    }

    /// Apply the startup worker's answer (change `add-subsonic-service`, task
    /// 8.2): `ping` and the Music folder list answered, so the runtime holds
    /// the client and the folders and reports Ready; a rejected credential
    /// reports Needs authentication and every other failure Unavailable, with
    /// the stored credential kept (spec `subsonic-service` *Subsonic is a
    /// singleton Remote Service*, *Every request is bounded and failures are
    /// classified*). A completion from a superseded generation is dropped
    /// whole, and no other Service is touched either way.
    pub(in crate::app) fn apply_subsonic_startup_completion(
        &mut self,
        completion: SubsonicStartupCompletion,
    ) {
        if !self.subsonic_runtime.accepts(completion.generation) {
            tracing::debug!(name: "startup.subsonic.stale_completion_ignored", target: "startup", "ignored stale Subsonic startup completion");
            return;
        }
        match completion.result {
            Ok((client, folders)) => {
                if self
                    .subsonic_runtime
                    .commit_ready(completion.generation, client)
                {
                    self.subsonic_runtime.folders = folders;
                    // The Music folders are known now, so the level warm-up
                    // starts: the Emby warm-up's own Ready hook.
                    self.spawn_subsonic_music_group_warmup();
                }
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

    /// Report a validation worker that stopped without answering: the form
    /// says so and the Service returns to the state the attempt started from.
    pub(in crate::app) fn handle_subsonic_setup_worker_disconnect(&mut self) {
        let previous =
            crate::app::dispatch::session::services_forms::setup_worker_disconnect_report(
                &mut self.setup.subsonic_setup_form,
                "Subsonic",
            );
        self.subsonic_runtime.gate.state = previous;
    }
}
