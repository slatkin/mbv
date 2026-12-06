//! The Subsonic setup validation worker (change `add-subsonic-service`, task
//! 8.1): one `ping` with the typed values, off the core thread, so a setup is
//! committed only for a server and account that answered it (spec
//! `subsonic-service` *Setup validates before commit*).
//!
//! The worker always sends one completion before it exits; the drain and the
//! completion applier generation-gate it.

use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_subsonic::{SubsonicClient, SubsonicError};
use std::sync::mpsc;

/// The candidate a Subsonic setup validation accepted: the setup this server
/// and account would take, the password to store with it, and the client the
/// validation built from those values.
pub(in crate::app) struct SubsonicValidatedCandidate {
    pub(in crate::app) setup: mbv_config::SubsonicSetup,
    pub(in crate::app) password: String,
    pub(in crate::app) client: SubsonicClient,
}

/// A validated Subsonic candidate awaiting the replacement confirmation: the
/// new server replaces the committed one, so it waits for the user's answer.
pub(in crate::app) struct SubsonicPendingReplacement {
    pub(in crate::app) candidate: SubsonicValidatedCandidate,
    pub(in crate::app) previous_state: ServiceState,
}

/// The setup validation worker's answer: the generation it was issued under,
/// the state the attempt rolled back to, and the candidate or the failure.
pub(in crate::app) struct SubsonicSetupCompletion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) previous_state: ServiceState,
    pub(in crate::app) result: Result<SubsonicValidatedCandidate, SubsonicError>,
}

/// Validate `server_url`, `username`, and `password` with one bounded `ping`
/// and hand back the candidate a commit stores. An empty value fails as a
/// malformed request without a request being sent.
pub(in crate::app) fn start_subsonic_setup(
    server_url: String,
    username: String,
    password: String,
    generation: SetupGeneration,
    previous_state: ServiceState,
) -> mpsc::Receiver<SubsonicSetupCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = SubsonicClient::new(&server_url, &username, &password).and_then(|client| {
            let setup = client.validate_setup_bounded(SubsonicClient::REQUEST_HARD_BOUND)?;
            Ok(SubsonicValidatedCandidate {
                setup,
                password,
                client,
            })
        });
        let _ = tx.send(SubsonicSetupCompletion {
            generation,
            previous_state,
            result,
        });
    });
    rx
}

/// The state a launch starts a Subsonic runtime in: Not configured without a
/// setup, Needs authentication when the setup's credential is gone, and
/// Connecting otherwise.
pub(in crate::app) fn subsonic_initial_state(
    configured: bool,
    credential_present: bool,
) -> ServiceState {
    match (configured, credential_present) {
        (false, _) => ServiceState::NotConfigured,
        (true, true) => ServiceState::Connecting,
        (true, false) => ServiceState::NeedsAuthentication,
    }
}
