//! The Subsonic worker completions (change `add-subsonic-service`, task 8.1):
//! the setup validation's answer, which either commits the candidate or asks
//! before replacing a setup of a different server, and a validation worker
//! that stopped without answering.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::{
    SubsonicSetupCompletion, SubsonicValidatedCandidate,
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
        self.subsonic_runtime.state = previous;
    }
}
