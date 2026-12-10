//! The Subsonic workers (change `add-subsonic-service`, tasks 8.1 and 8.2):
//! the setup validation's one `ping` with the typed values, off the core
//! thread, so a setup is committed only for a server and account that answered
//! it (spec `subsonic-service` *Setup validates before commit*), the startup
//! worker's `ping` from the committed setup, and the Music folder load every
//! path that reaches Ready runs after it (design D1).
//!
//! Each worker always sends one completion before it exits; the drain and the
//! completion appliers generation-gate it.

use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_queue::ServiceKind;
use mbv_subsonic::{MusicFolder, SubsonicAuth, SubsonicClient, SubsonicError};
use std::sync::mpsc;

/// The candidate a Subsonic setup validation accepted: the setup this server
/// and account would take, the password to store with it, the client the
/// validation built from those values, and the Library layout the form's pick
/// carried, which the commit writes (change `unify-service-setup-lifecycle`,
/// design D9).
pub(in crate::app) struct SubsonicValidatedCandidate {
    pub(in crate::app) setup: mbv_config::SubsonicSetup,
    pub(in crate::app) password: String,
    pub(in crate::app) client: SubsonicClient,
    pub(in crate::app) levels: Vec<String>,
}

/// What the Subsonic worker in flight answered: the startup worker's `ping`,
/// with the client it built, or the shared Music folder load's list of the
/// folders `getMusicFolders` returned (design D1).
pub(in crate::app) enum SubsonicWorkerStep {
    Pinged(SubsonicClient),
    Listed(Vec<MusicFolder>),
}

/// One Subsonic worker's answer: the step it reached, the generation it was
/// issued under, and the folders or the failure it hit.
pub(in crate::app) struct SubsonicStartupCompletion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) result: Result<SubsonicWorkerStep, SubsonicError>,
}

/// The Subsonic worker in flight, with the generation it was issued under.
pub(in crate::app) struct SubsonicStartupReceiver {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) rx: mpsc::Receiver<SubsonicStartupCompletion>,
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

/// The candidate a setup submit hands the validation: the typed values, the
/// Library layout the form's pick carried (change
/// `unify-service-setup-lifecycle`, design D9), the attempt generation, and the
/// state the attempt rolls back to.
pub(in crate::app) struct SubsonicSetupRequest {
    pub(in crate::app) server_url: String,
    pub(in crate::app) username: String,
    pub(in crate::app) password: String,
    pub(in crate::app) levels: Vec<String>,
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) previous_state: ServiceState,
}

/// Validate the request's server, account, and password with one bounded
/// `ping` and hand back the candidate a commit stores. An empty value fails as
/// a malformed request without a request being sent.
pub(in crate::app) fn start_subsonic_setup(
    request: SubsonicSetupRequest,
) -> mpsc::Receiver<SubsonicSetupCompletion> {
    let SubsonicSetupRequest {
        server_url,
        username,
        password,
        levels,
        generation,
        previous_state,
    } = request;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let auth = SubsonicAuth::Password(password.clone());
        let result = SubsonicClient::new(&server_url, &username, &auth).and_then(|client| {
            let setup = client.validate_setup_bounded(SubsonicClient::REQUEST_HARD_BOUND)?;
            Ok(SubsonicValidatedCandidate {
                setup,
                password,
                client,
                levels,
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

/// The answer of a Subsonic setup Test (the Service page's Test button): the
/// typed values checked against the server with nothing saved.
#[derive(Debug)]
pub(in crate::app) struct SubsonicSetupTestCompletion {
    pub(in crate::app) result: Result<(), SubsonicError>,
}

/// Test `server_url`, `username`, and `password` with one bounded `ping` and
/// save nothing: the answer lands in the form's success or error line. The
/// worker always sends one completion before it exits.
pub(in crate::app) fn start_subsonic_setup_test(
    server_url: String,
    username: String,
    password: String,
) -> mpsc::Receiver<SubsonicSetupTestCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let auth = SubsonicAuth::Password(password);
        let result = SubsonicClient::new(&server_url, &username, &auth).and_then(|client| {
            client
                .validate_setup_bounded(SubsonicClient::REQUEST_HARD_BOUND)
                .map(drop)
        });
        let _ = tx.send(SubsonicSetupTestCompletion { result });
    });
    rx
}

/// The state a Subsonic failure reports (spec `subsonic-service` *Every
/// request is bounded and failures are classified*): a rejected credential is
/// Needs authentication, and every other failure class is Unavailable.
pub(in crate::app) fn classify_subsonic_failure(error: &SubsonicError) -> ServiceState {
    match error {
        SubsonicError::CredentialRejected => ServiceState::NeedsAuthentication,
        SubsonicError::Unreachable
        | SubsonicError::ServerError { .. }
        | SubsonicError::Malformed { .. }
        | SubsonicError::UnsupportedVersion { .. } => ServiceState::Unavailable,
    }
}

/// The client of the configured Subsonic setup, from its committed record and
/// the Service secret boundary. A missing setup or credential is `Malformed`:
/// no request was sent, so no server answered.
pub(in crate::app) fn subsonic_client(
    config: &crate::app::config::Config,
) -> Result<SubsonicClient, SubsonicError> {
    let setup = config
        .subsonic_setup
        .as_ref()
        .ok_or_else(|| SubsonicError::Malformed {
            detail: "no Subsonic setup is stored".into(),
        })?;
    let password = mbv_config::load_service_secret(ServiceKind::Subsonic).ok_or_else(|| {
        SubsonicError::Malformed {
            detail: "the Subsonic credential is missing".into(),
        }
    })?;
    let auth = SubsonicAuth::Password(password);
    SubsonicClient::new(&setup.server_url, &setup.username, &auth)
}

/// The startup worker (change `add-subsonic-service`, task 8.2): one `ping`,
/// after the first frame, so a launch with a committed setup proves its
/// credential without listing anything. The Music folder load is the separate
/// step every path that reaches Ready runs (`load_subsonic_music_folders`, design
/// D1), so no commit repeats this worker's credential check. The worker always
/// sends one completion before it exits; the drain generation-gates it.
pub(in crate::app) fn start_subsonic_startup(
    config: crate::app::config::Config,
    generation: SetupGeneration,
) -> SubsonicStartupReceiver {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = subsonic_client(&config).and_then(|client| {
            client.ping()?;
            Ok(SubsonicWorkerStep::Pinged(client))
        });
        let _ = tx.send(SubsonicStartupCompletion { generation, result });
    });
    SubsonicStartupReceiver { generation, rx }
}

/// The shared Music folder load: `getMusicFolders` for the committed setup,
/// under the generation the gate holds. It is the one step after a Subsonic
/// credential is known good (design D1), so the startup completion and every
/// commit path -- first setup, repair, replacement -- run it instead of the
/// startup worker, whose `ping` would check the credential a second time. The
/// worker always sends one completion before it exits; its answer stores the
/// folders and starts the level warm-up.
pub(in crate::app) fn start_subsonic_folder_load(
    config: crate::app::config::Config,
    generation: SetupGeneration,
) -> SubsonicStartupReceiver {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = subsonic_client(&config)
            .and_then(|client| client.music_folders().map(SubsonicWorkerStep::Listed));
        let _ = tx.send(SubsonicStartupCompletion { generation, result });
    });
    SubsonicStartupReceiver { generation, rx }
}
