//! The OPDS Service's startup (change `add-opds-ebook-reader`, task 5.1): the
//! connection a Ready startup holds, the state a classified failure reports
//! without touching another Service, and the launch that starts OPDS beside
//! every other enabled Service rather than before them.

use super::*;
use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::session::service_startup::OpdsStartupCompletion;
use crate::app::state::service_runtime::OpdsConnection;
use crate::app::state::service_setup::Worker;
use mbv_config::Service;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_opds::{KosyncStatus, OpdsClient, OpdsError};

/// The committed setup a launch starts from. The URL is a closed loopback
/// port, so a startup worker a test starts fails at once instead of reaching a
/// server.
fn committed_setup() -> mbv_config::OpdsSetup {
    mbv_config::OpdsSetup::new("http://127.0.0.1:1", "ada")
}

/// The connection the startup worker would have built from that setup.
fn connection(kosync: KosyncStatus) -> OpdsConnection {
    OpdsConnection {
        client: OpdsClient::new("http://127.0.0.1:1", "ada", "secret"),
        kosync,
    }
}

/// One startup worker's answer, as it sends it.
fn completion(
    generation: SetupGeneration,
    result: Result<OpdsConnection, OpdsError>,
) -> OpdsStartupCompletion {
    OpdsStartupCompletion { generation, result }
}

/// A stub holding the committed setup and credential a launch starts from, with
/// its startup attempt begun under the returned generation. The test holds the
/// state-directory guard, so every durable write lands in it.
fn app_with_a_committed_setup() -> (App, SetupGeneration) {
    let mut app = make_app_stub();
    let mut scratch = app.config.lock().unwrap().clone();
    mbv_config::save_opds_setup(&mut scratch, committed_setup(), "secret")
        .expect("the committed setup");
    app.config.lock().unwrap().opds_setup = scratch.opds_setup;
    let generation = app.opds_runtime.gate.begin_setup();
    (app, generation)
}

/// Contract (spec `opds-service` *OPDS is a singleton Remote Service*): the root
/// feed answered, so the runtime holds the client and the server's `KOSync`
/// answer, and the Service reports Ready.
#[test]
fn startup_reports_ready_and_records_the_kosync_answer() {
    let _guard = TestStateDirGuard::new();
    let (mut app, generation) = app_with_a_committed_setup();

    app.apply_opds_startup_completion(completion(
        generation,
        Ok(connection(KosyncStatus::Available)),
    ));

    assert_eq!(app.opds_runtime.gate.state, ServiceState::Ready);
    assert!(app.opds_runtime.gate.committed.is_some());
    assert_eq!(app.opds_runtime.kosync, KosyncStatus::Available);
}

/// Contract (spec `opds-service` *OPDS is a singleton Remote Service*, scenario
/// *OPDS is unreachable at start*): an unreachable server reports Unavailable,
/// keeps its stored setup and credential, and leaves every other Service
/// exactly where it was.
#[test]
fn an_unreachable_server_leaves_the_other_services_untouched() {
    let _guard = TestStateDirGuard::new();
    let (mut app, generation) = app_with_a_committed_setup();
    app.emby_runtime.state = ServiceState::Ready;
    app.audiobookshelf_runtime.state = ServiceState::Ready;
    app.subsonic_runtime.gate.state = ServiceState::Ready;

    app.apply_opds_startup_completion(completion(
        generation,
        Err(OpdsError::Http {
            detail: "connection refused".into(),
        }),
    ));

    assert_eq!(app.opds_runtime.gate.state, ServiceState::Unavailable);
    assert_eq!(app.emby_runtime.state, ServiceState::Ready);
    assert_eq!(app.audiobookshelf_runtime.state, ServiceState::Ready);
    assert_eq!(app.subsonic_runtime.gate.state, ServiceState::Ready);
    assert_eq!(
        mbv_config::load_opds_secret(),
        Some("secret".into()),
        "the stored credential stays"
    );
    assert!(app.config.lock().unwrap().opds_setup.is_some());
}

/// Contract (spec `opds-service` *OPDS credentials are isolated local secrets*,
/// scenario *Runtime authentication rejection*): a rejected credential reports
/// Needs authentication without deleting the saved setup.
#[test]
fn a_rejected_credential_reports_needs_authentication() {
    let _guard = TestStateDirGuard::new();
    let (mut app, generation) = app_with_a_committed_setup();

    app.apply_opds_startup_completion(completion(generation, Err(OpdsError::Unauthorized)));

    assert_eq!(
        app.opds_runtime.gate.state,
        ServiceState::NeedsAuthentication
    );
    assert!(app.config.lock().unwrap().opds_setup.is_some());
    assert_eq!(mbv_config::load_opds_secret(), Some("secret".into()));
}

/// Contract (spec `opds-service` *OPDS is a singleton Remote Service*, design
/// D3 of `extract-client-core`): a startup worker that stopped without
/// answering reports the state its stored setup leaves, never a launch stuck in
/// Connecting.
#[test]
fn a_startup_worker_that_stops_without_answering_reports_unavailable() {
    let _guard = TestStateDirGuard::new();
    let (mut app, generation) = app_with_a_committed_setup();

    app.handle_opds_startup_worker_disconnect(generation);

    assert_eq!(app.opds_runtime.gate.state, ServiceState::Unavailable);
}

/// Contract (spec `service-enablement`): the startup step starts no worker for a
/// disabled OPDS and seeds its state Disabled, whatever the saved setup says.
#[test]
fn a_disabled_opds_starts_no_worker() {
    let _guard = TestStateDirGuard::new();
    let (mut app, _generation) = app_with_a_committed_setup();
    let config = app.config.lock().unwrap().clone();
    app.config
        .lock()
        .unwrap()
        .set_service_enabled(Service::Opds, false);
    app.setup.opds_startup_request = Some(crate::app::state::service_setup::StartupRequest {
        config,
        generation: app.opds_runtime.generation(),
    });

    app.start_enabled_service_workers();

    assert_eq!(app.opds_runtime.gate.state, ServiceState::Disabled);
    assert!(app.setup.opds_startup_request.is_none());
    assert!(app.setup.opds_startup_rx.is_none());
}

/// Contract (spec `opds-service` *OPDS is a singleton Remote Service*: "Its
/// connection or failure SHALL NOT delay or alter any other Service"): a launch
/// with OPDS, Emby, and Subsonic all configured and enabled arms all three
/// startup workers, and no one of them waits on another.
#[test]
fn opds_starts_beside_the_other_services() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    {
        let mut config = app.config.lock().unwrap();
        config.emby_setup = Some(mbv_config::EmbySetup::new("http://127.0.0.1:1", "user-id"));
        config.subsonic_setup = Some(mbv_config::SubsonicSetup::new("http://127.0.0.1:1", "ada"));
    };
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Emby, "token").expect("an Emby token");
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Subsonic, "secret")
        .expect("a Subsonic credential");
    let mut scratch = app.config.lock().unwrap().clone();
    mbv_config::save_opds_setup(&mut scratch, committed_setup(), "secret")
        .expect("the committed setup");
    app.config.lock().unwrap().opds_setup = scratch.opds_setup;
    let config = app.config.lock().unwrap().clone();
    app.setup.emby_startup_request = Some(crate::app::state::service_setup::StartupRequest {
        config: config.clone(),
        generation: app.emby_runtime.generation(),
    });
    app.setup.subsonic_startup_request = Some(crate::app::state::service_setup::StartupRequest {
        config: config.clone(),
        generation: app.subsonic_runtime.generation(),
    });
    app.setup.opds_startup_request = Some(crate::app::state::service_setup::StartupRequest {
        config,
        generation: app.opds_runtime.generation(),
    });

    app.start_enabled_service_workers();

    assert!(app.setup.emby_startup_rx.is_some(), "Emby starts");
    assert!(app.setup.subsonic_startup_rx.is_some(), "Subsonic starts");
    assert!(app.setup.opds_startup_rx.is_some(), "OPDS starts");
    let opds: &Worker<OpdsStartupCompletion> = app
        .setup
        .opds_startup_rx
        .as_ref()
        .expect("the OPDS startup worker");
    assert!(app.opds_runtime.accepts(opds.generation));
}
