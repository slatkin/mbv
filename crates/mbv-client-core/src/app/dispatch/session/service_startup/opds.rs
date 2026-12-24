//! The OPDS workers (change `add-opds-ebook-reader`, task 5.1): the setup
//! validation's root-feed fetch with the typed values, off the core thread, so
//! a setup is committed only for a server and account whose catalog answered
//! it (spec `opds-service` *OPDS setup validates against the OPDS root feed
//! before commit*), and the startup worker's fetch from the committed setup.
//!
//! Both run the same two-step check: the root feed parses as Atom, which
//! proves the credentials and the catalog, then the server's `KOSync` endpoint
//! is probed, which never fails the attempt (spec `opds-service`
//! *`KOSync` reading-progress sync is auto-detected and optional*).
//!
//! Each worker always sends one completion before it exits; the drain and the
//! completion appliers generation-gate it.

use crate::app::state::service_runtime::OpdsConnection;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_opds::{OpdsClient, OpdsError};
use std::sync::mpsc;

/// The candidate an OPDS setup validation accepted: the setup this server and
/// account would take, the password to store with it, and the connection the
/// validation proved.
pub(in crate::app) struct OpdsValidatedCandidate {
    pub(in crate::app) setup: mbv_config::OpdsSetup,
    pub(in crate::app) password: String,
    pub(in crate::app) connection: OpdsConnection,
}

/// The setup validation worker's answer: the generation it was issued under,
/// the state the attempt rolled back to, and the candidate or the failure.
pub(in crate::app) struct OpdsSetupCompletion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) previous_state: ServiceState,
    pub(in crate::app) result: Result<OpdsValidatedCandidate, OpdsError>,
}

/// The candidate a setup submit hands the validation: the typed values, the
/// attempt generation, and the state the attempt rolls back to.
pub(in crate::app) struct OpdsSetupRequest {
    pub(in crate::app) server_url: String,
    pub(in crate::app) username: String,
    pub(in crate::app) password: String,
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) previous_state: ServiceState,
}

/// One startup worker's answer: the connection it proved, or the failure that
/// stopped it.
pub(in crate::app) struct OpdsStartupCompletion {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) result: Result<OpdsConnection, OpdsError>,
}

/// The startup worker in flight, with the generation it was issued under.
pub(in crate::app) struct OpdsStartupReceiver {
    pub(in crate::app) generation: SetupGeneration,
    pub(in crate::app) rx: mpsc::Receiver<OpdsStartupCompletion>,
}

/// The answer of an OPDS setup Test (the Service page's Test button): the
/// typed values checked against the server with nothing saved.
#[derive(Debug)]
pub(in crate::app) struct OpdsSetupTestCompletion {
    pub(in crate::app) result: Result<(), OpdsError>,
}

/// Validate the request's server, account, and password against its catalog
/// and hand back the candidate a commit stores. Every value is required, so an
/// empty one fails as a malformed request without a request being sent.
pub(in crate::app) fn start_opds_setup(
    request: OpdsSetupRequest,
) -> mpsc::Receiver<OpdsSetupCompletion> {
    let OpdsSetupRequest {
        server_url,
        username,
        password,
        generation,
        previous_state,
    } = request;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let setup = mbv_config::OpdsSetup::new(&server_url, &username);
        let result =
            check_connection(&setup.server_url, &setup.username, &password).map(|connection| {
                OpdsValidatedCandidate {
                    setup,
                    password,
                    connection,
                }
            });
        let _ = tx.send(OpdsSetupCompletion {
            generation,
            previous_state,
            result,
        });
    });
    rx
}

/// Test `server_url`, `username`, and `password` against the catalog and save
/// nothing: the answer lands as a toast. The worker always sends one
/// completion before it exits.
pub(in crate::app) fn start_opds_setup_test(
    server_url: String,
    username: String,
    password: String,
) -> mpsc::Receiver<OpdsSetupTestCompletion> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let setup = mbv_config::OpdsSetup::new(&server_url, &username);
        let result = check_connection(&setup.server_url, &setup.username, &password).map(drop);
        let _ = tx.send(OpdsSetupTestCompletion { result });
    });
    rx
}

/// The startup worker (change `add-opds-ebook-reader`, task 5.1): one root-feed
/// fetch after the first frame, so a launch with a committed setup proves its
/// credential and its catalog without downloading anything. The worker always
/// sends one completion before it exits; the drain generation-gates it.
pub(in crate::app) fn start_opds_startup(
    config: crate::app::config::Config,
    generation: SetupGeneration,
) -> OpdsStartupReceiver {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = opds_client(&config).and_then(|client| {
            client.fetch_root_feed()?;
            Ok(OpdsConnection {
                kosync: client.probe_kosync(),
                client,
            })
        });
        let _ = tx.send(OpdsStartupCompletion { generation, result });
    });
    OpdsStartupReceiver { generation, rx }
}

/// The state an OPDS failure reports (spec `opds-service` *OPDS is a singleton
/// Remote Service*): a rejected credential is Needs authentication, and every
/// other failure class is Unavailable.
pub(in crate::app) fn classify_opds_failure(error: &OpdsError) -> ServiceState {
    match error {
        OpdsError::Unauthorized => ServiceState::NeedsAuthentication,
        OpdsError::Http { .. }
        | OpdsError::Forbidden
        | OpdsError::NotFound
        | OpdsError::ServiceUnavailable
        | OpdsError::Xml { .. }
        | OpdsError::Io(_)
        | OpdsError::InvalidUrl { .. }
        | OpdsError::Json { .. } => ServiceState::Unavailable,
    }
}

/// The client of the configured OPDS setup, from its committed record and the
/// Service secret boundary. A missing setup or credential is `Unauthorized`:
/// no request was sent, so nothing answered.
pub(in crate::app) fn opds_client(
    config: &crate::app::config::Config,
) -> Result<OpdsClient, OpdsError> {
    let setup = config.opds_setup.as_ref().ok_or(OpdsError::Unauthorized)?;
    let password = mbv_config::load_opds_secret().ok_or(OpdsError::Unauthorized)?;
    Ok(OpdsClient::new(
        &setup.server_url,
        &setup.username,
        &password,
    ))
}

/// The two-step check a validation and a startup share: the root catalog feed
/// parses as OPDS Atom, which proves the credentials and the catalog, then the
/// server's `KOSync` endpoint is probed. The probe never fails the check, so a
/// server without progress sync still validates (spec `opds-service`).
fn check_connection(
    server_url: &str,
    username: &str,
    password: &str,
) -> Result<OpdsConnection, OpdsError> {
    let client = OpdsClient::new(server_url, username, password);
    client.fetch_root_feed()?;
    Ok(OpdsConnection {
        kosync: client.probe_kosync(),
        client,
    })
}
