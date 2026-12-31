//! The OPDS worker completions (change `add-opds-ebook-reader`, task 5.1, and
//! change `collapse-service-setup-lifecycle`, row 3.1): the setup validation's
//! answer, which the setup lifecycle settles and which commits the candidate or
//! replaces a setup of a different server, the startup worker's answer, and a
//! worker that stopped without answering.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::{
    OpdsStartupCompletion, OpdsValidatedCandidate, classify_opds_failure,
};
use crate::app::state::service_setup::{SetupCompletion, SetupService};
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_opds::OpdsError;

impl App {
    /// Apply a validated OPDS setup (spec `opds-service` *OPDS setup validates
    /// against the OPDS root feed before commit*): the setup lifecycle drops a
    /// completion from a superseded attempt and rolls back a failed one, and a
    /// candidate reaches [`Self::commit_opds_candidate`]. A rejected credential
    /// leaves any prior setup and its credential exactly as they were.
    pub(in crate::app) fn apply_opds_setup_completion(
        &mut self,
        completion: SetupCompletion<OpdsValidatedCandidate, OpdsError>,
    ) {
        self.settle_setup(SetupService::Opds, completion, Self::commit_opds_candidate);
    }

    /// Commit a validated candidate: one for the committed server commits at
    /// once, and one for a different server replaces it. The save the user
    /// pressed is the whole answer (spec `service-management`).
    fn commit_opds_candidate(
        &mut self,
        generation: SetupGeneration,
        previous_state: ServiceState,
        candidate: OpdsValidatedCandidate,
    ) {
        let existing = self.config.lock().unwrap().opds_setup.clone();
        if existing
            .as_ref()
            .is_some_and(|setup| setup.server_url != candidate.setup.server_url)
        {
            self.replace_opds_setup(generation, previous_state, candidate);
            return;
        }
        self.commit_opds_setup(generation, previous_state, candidate);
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
                // The Save landed, so the window refills the fields it typed
                // into (design D4).
                self.setup_saved(SetupService::Opds);
                self.flash(
                    format!("OPDS {} is ready for {}", setup.server_url, setup.username),
                    ToastSeverity::Success,
                );
            }
            Err(error) => self.fail_setup(
                SetupService::Opds,
                generation,
                previous_state,
                format!("Could not save OPDS setup: {error}"),
            ),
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
}
