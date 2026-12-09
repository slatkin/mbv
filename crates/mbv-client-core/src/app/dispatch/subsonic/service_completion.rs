//! The Subsonic worker completions (change `add-subsonic-service`, tasks 8.1
//! and 8.2): the setup validation's answer, which either commits the candidate
//! or asks before replacing a setup of a different server, the startup
//! worker's answer, and a worker that stopped without answering.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::{
    SubsonicSetupCompletion, SubsonicSetupTestCompletion, SubsonicStartupCompletion,
    SubsonicValidatedCandidate, classify_subsonic_failure, subsonic_initial_state,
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
                // A committed setup is Ready: its level warm-up starts from the
                // folder list the runtime holds, as the Emby warm-up does. A
                // first setup holds no folder list yet, so it warms nothing up
                // until a startup lists the folders.
                self.spawn_subsonic_music_group_warmup();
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

    /// Apply the setup Test's answer (the Service page's Test button, task
    /// 8.3): the form reports the outcome through the shared helper
    /// ([`apply_setup_test_report`]), and the committed record, the worker,
    /// and the Owner signal are untouched.
    pub(in crate::app) fn apply_subsonic_setup_test_completion(
        &mut self,
        completion: SubsonicSetupTestCompletion,
    ) {
        let Some(form) = self.setup.subsonic_setup_form.as_mut() else {
            return;
        };
        crate::app::dispatch::session::services_forms::apply_setup_test_report(
            form,
            "Subsonic setup checks out",
            completion.result.map_err(|error| error.to_string()),
        );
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
        let state = match subsonic_initial_state(
            config.subsonic_setup.is_some(),
            mbv_config::load_service_secret(mbv_queue::ServiceKind::Subsonic).is_some(),
        ) {
            ServiceState::Connecting => ServiceState::Unavailable,
            state => state,
        };
        self.subsonic_runtime.complete(generation, state);
    }

    /// Report a validation worker that stopped without answering: the form
    /// says so and the Service returns to the state the attempt started from.
    pub(in crate::app) fn handle_subsonic_setup_worker_disconnect(&mut self) {
        let previous = self
            .setup
            .subsonic_setup_form
            .as_ref()
            .map_or(ServiceState::NotConfigured, |form| form.previous_state);
        if let Some(form) = self.setup.subsonic_setup_form.as_mut() {
            form.busy = false;
            form.error = "Subsonic setup stopped unexpectedly; retry".into();
        }
        self.subsonic_runtime.gate.state = previous;
    }
}
