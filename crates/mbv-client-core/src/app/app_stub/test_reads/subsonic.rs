//! The Subsonic Service's test seams (change `add-subsonic-service`, task
//! 8.3): the answers a setup Save and a setup Test receive, so a Client's test
//! drives the submit, the commit, the refusal, and the Test line without
//! opening a connection. The seams sit in their own child module so
//! `test_reads.rs` stays within its line ceiling, as the Audiobookshelf seeds
//! do.

use mbv_subsonic::{SubsonicClient, SubsonicError};

use super::super::App;
use crate::app::dispatch::session::service_startup::{
    SubsonicSetupCompletion, SubsonicSetupRequest, SubsonicValidatedCandidate,
};

/// What the next Subsonic setup Save answers: the candidate a server that
/// accepts the typed values yields, or the failure a refusing one reports.
#[derive(Clone, Debug)]
enum SetupAnswer {
    Accept,
    Reject(SubsonicError),
}

impl SetupAnswer {
    /// The completion result for the values the submit hands the seam.
    fn result(
        &self,
        server_url: &str,
        username: &str,
        password: &str,
    ) -> Result<SubsonicValidatedCandidate, SubsonicError> {
        match self {
            Self::Accept => SubsonicClient::new(server_url, username, password).map(|client| {
                SubsonicValidatedCandidate {
                    setup: mbv_config::SubsonicSetup::new(server_url, username),
                    password: password.to_owned(),
                    client,
                }
            }),
            Self::Reject(failure) => Err(failure.clone()),
        }
    }
}

impl App {
    /// Answer the next Subsonic setup Save as a server that accepts the typed
    /// values does: the validation seam builds the candidate, and the submit,
    /// the drain, and the commit run as production runs them, with no request
    /// sent.
    #[cfg(any(test, feature = "test"))]
    pub fn accept_subsonic_setup_for_test(&mut self) {
        self.answer_subsonic_setup_for_test(SetupAnswer::Accept);
    }

    /// Answer the next Subsonic setup Save with the refusal a server that
    /// rejects the credential reports: nothing is committed, and the form says
    /// why.
    #[cfg(any(test, feature = "test"))]
    pub fn reject_subsonic_setup_for_test(&mut self) {
        self.answer_subsonic_setup_for_test(SetupAnswer::Reject(SubsonicError::CredentialRejected));
    }

    /// Hold the next Subsonic setup Save's answer back, as a validation that
    /// still runs does: the form stays busy until a cancel ends it.
    #[cfg(any(test, feature = "test"))]
    pub fn hold_subsonic_setup_pending_for_test(&mut self) {
        self.subsonic_setup_validation = Box::new(|_request| {
            let (tx, rx) = std::sync::mpsc::channel();
            drop(tx);
            rx
        });
    }

    /// Answer the next Subsonic setup Test with `result`, as its worker does:
    /// the form reports the outcome and nothing is saved.
    #[cfg(any(test, feature = "test"))]
    pub fn answer_subsonic_setup_test_for_test(&mut self, result: Result<(), SubsonicError>) {
        self.subsonic_setup_test = Box::new(move |_server_url, _username, _password| {
            let (tx, rx) = std::sync::mpsc::channel();
            let _ = tx.send(
                crate::app::dispatch::session::service_startup::SubsonicSetupTestCompletion {
                    result: result.clone(),
                },
            );
            rx
        });
    }

    /// Install the validation seam over `answer`: the closure answers the
    /// attempt's request, as the worker does.
    #[cfg(any(test, feature = "test"))]
    fn answer_subsonic_setup_for_test(&mut self, answer: SetupAnswer) {
        self.subsonic_setup_validation = Box::new(move |request: SubsonicSetupRequest| {
            let (tx, rx) = std::sync::mpsc::channel();
            let _ = tx.send(SubsonicSetupCompletion {
                generation: request.generation,
                previous_state: request.previous_state,
                result: answer.result(&request.server_url, &request.username, &request.password),
            });
            rx
        });
    }
}
