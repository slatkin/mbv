//! The OPDS worker completions (change `add-opds-ebook-reader`, task 5.1): the
//! setup validation's answer, which commits the candidate or replaces a setup
//! of a different server, the startup worker's answer, and a worker that
//! stopped without answering.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::{
    OpdsSetupCompletion, OpdsStartupCompletion, OpdsValidatedCandidate, classify_opds_failure,
};
use mbv_core::service_runtime::{ServiceState, SetupGeneration};

impl App {
    /// Apply a validated OPDS setup (spec `opds-service` *OPDS setup validates
    /// against the OPDS root feed before commit*): a candidate for the
    /// committed server commits at once, and one for a different server
    /// replaces it. A completion from a superseded attempt is dropped whole. A
    /// rejected credential leaves any prior setup and its credential exactly as
    /// they were.
    pub(in crate::app) fn apply_opds_setup_completion(&mut self, completion: OpdsSetupCompletion) {
        if !self.opds_runtime.accepts(completion.generation) {
            tracing::debug!(name: "setup.opds.stale_completion_ignored", target: "setup", "ignored stale OPDS setup completion");
            return;
        }
        match completion.result {
            Ok(candidate) => {
                let existing = self.config.lock().unwrap().opds_setup.clone();
                if existing
                    .as_ref()
                    .is_some_and(|setup| setup.server_url != candidate.setup.server_url)
                {
                    // A different server replaces the Service, and the save the
                    // user pressed is the whole answer (spec
                    // `service-management`).
                    self.setup.opds_setup_form = None;
                    self.replace_opds_setup(
                        completion.generation,
                        completion.previous_state,
                        candidate,
                    );
                    return;
                }
                self.commit_opds_setup(completion.generation, completion.previous_state, candidate);
            }
            Err(error) => self.report_opds_setup_failure(
                completion.generation,
                completion.previous_state,
                &error,
            ),
        }
    }

    /// Report a validation that did not accept the typed values. A Service with
    /// no committed setup reports the failure's own class — Needs
    /// authentication for a refused credential, Unavailable for everything else
    /// — because no other connection is there for the state to describe. A
    /// Service that does hold one returns to the state the attempt started from
    /// and keeps it: the candidate was never stored, so the Service still
    /// reports the server it has. Only the toast tells the user either way
    /// (design D5 of `unify-service-setup-lifecycle`).
    fn report_opds_setup_failure(
        &mut self,
        generation: SetupGeneration,
        previous_state: ServiceState,
        error: &mbv_opds::OpdsError,
    ) {
        let state = if previous_state == ServiceState::NotConfigured {
            classify_opds_failure(error)
        } else {
            previous_state
        };
        self.opds_runtime.complete(generation, state);
        if let Some(form) = self.setup.opds_setup_form.as_mut() {
            form.end_attempt();
        }
        self.flash(error.to_string(), ToastSeverity::Warning);
    }

    /// Store the candidate's setup and password through the OPDS lifecycle and
    /// report Ready with the connection the validation built. A failed commit
    /// restores the state the attempt started from and reports it in a toast.
    fn commit_opds_setup(
        &mut self,
        generation: SetupGeneration,
        previous_state: ServiceState,
        candidate: OpdsValidatedCandidate,
    ) {
        let setup = candidate.setup.clone();
        match super::service::save_opds_setup_record(
            &self.config,
            candidate.setup,
            &candidate.password,
        ) {
            Ok(()) => {
                self.opds_runtime
                    .commit_ready(generation, candidate.connection);
                // The new connection answers a catalog the session has not
                // asked for yet, so its root-load mark goes: the next load pass
                // fetches the catalog this connection reached (change
                // `add-opds-ebook-reader`, review fix).
                self.reopen_opds_catalog();
                self.setup.opds_setup_form = None;
                // The Save landed, so the window refills the fields it typed
                // into (design D4).
                self.setup.opds_saved_count += 1;
                self.flash(
                    format!("OPDS {} is ready for {}", setup.server_url, setup.username),
                    ToastSeverity::Success,
                );
            }
            Err(error) => {
                self.opds_runtime.complete(generation, previous_state);
                if let Some(form) = self.setup.opds_setup_form.as_mut() {
                    form.end_attempt();
                }
                self.flash(
                    format!("Could not save OPDS setup: {error}"),
                    ToastSeverity::Warning,
                );
            }
        }
    }

    /// Apply an OPDS startup worker's answer: the root feed parsed, so the
    /// runtime holds the client and the server's `KOSync` answer, and the
    /// Service reports Ready. A rejected credential reports Needs
    /// authentication and every other failure Unavailable, with the stored
    /// setup and credential kept (spec `opds-service` *OPDS is a singleton
    /// Remote Service*, *OPDS credentials are isolated local secrets*). A
    /// completion from a superseded generation is dropped whole, and no other
    /// Service is touched either way.
    pub(in crate::app) fn apply_opds_startup_completion(
        &mut self,
        completion: OpdsStartupCompletion,
    ) {
        if !self.opds_runtime.accepts(completion.generation) {
            tracing::debug!(name: "startup.opds.stale_completion_ignored", target: "startup", "ignored stale OPDS startup completion");
            return;
        }
        match completion.result {
            Ok(connection) => {
                self.opds_runtime
                    .commit_ready(completion.generation, connection);
                // A Service that reconnected from Unavailable answers a catalog
                // the session has not asked for yet, so its root-load mark goes
                // (change `add-opds-ebook-reader`, review fix).
                self.reopen_opds_catalog();
            }
            Err(error) => {
                let state = classify_opds_failure(&error);
                self.opds_runtime.complete(completion.generation, state);
                self.flash(
                    if state == ServiceState::NeedsAuthentication {
                        "OPDS rejected its saved credential; set it up again".to_string()
                    } else {
                        format!("OPDS unavailable: {error}")
                    },
                    ToastSeverity::Warning,
                );
            }
        }
    }

    /// Report a startup worker that stopped without answering: the Service
    /// reports the state its stored setup leaves, never a launch stuck in
    /// Connecting.
    pub(in crate::app) fn handle_opds_startup_worker_disconnect(
        &mut self,
        generation: SetupGeneration,
    ) {
        if !self.opds_runtime.accepts(generation) {
            return;
        }
        let config = self.config.lock().unwrap().clone();
        let state = crate::app::state::service_runtime::startup_disconnect_state(
            config.opds_setup.is_some(),
            mbv_config::load_opds_secret().is_some(),
        );
        self.opds_runtime.complete(generation, state);
    }

    /// Report a validation worker that stopped without answering: the toast
    /// says so and the Service returns to the state the attempt started from.
    pub(in crate::app) fn handle_opds_setup_worker_disconnect(&mut self) {
        let (previous, outcome) =
            crate::app::dispatch::session::services_forms::setup_worker_disconnect_report(
                &mut self.setup.opds_setup_form,
                "OPDS",
            );
        self.opds_runtime.gate.state = previous;
        self.flash(outcome.message, outcome.severity);
    }
}
