//! The Subsonic Service's startup (change `add-subsonic-service`, task 8.2):
//! the folders a Ready startup holds, the state a classified failure reports
//! without touching another Service, and the signal an Owner that cannot hold
//! Subsonic items refuses.

use super::*;
use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::session::service_startup::{
    SubsonicStartupCompletion, SubsonicValidatedCandidate, SubsonicWorkerStep,
};
use crate::app::state::service_setup::SetupCompletion;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_subsonic::{MusicFolder, SubsonicAuth, SubsonicClient, SubsonicError};

/// The Music folder a startup lists.
fn music_folder() -> MusicFolder {
    MusicFolder {
        id: "folder-1".into(),
        name: Some("Music".into()),
    }
}

/// The committed setup a launch starts from. The URL is a closed loopback
/// port, so a folder listing a commit starts fails at once instead of reaching
/// a server.
fn committed_setup() -> mbv_config::SubsonicSetup {
    mbv_config::SubsonicSetup::new("http://127.0.0.1:1", "ada")
}

/// The client the startup worker would have built from that setup.
fn client() -> SubsonicClient {
    SubsonicClient::new(
        "http://127.0.0.1:1",
        "ada",
        &SubsonicAuth::Password("secret".into()),
    )
    .expect("the committed values build a client")
}

/// One Subsonic worker's answer, as it sends it.
fn completion(
    generation: SetupGeneration,
    result: Result<SubsonicWorkerStep, SubsonicError>,
) -> SubsonicStartupCompletion {
    SubsonicStartupCompletion { generation, result }
}

/// Replace the local-Owner signal seam with a recorder that answers `result`,
/// and hand back the receiver of the revisions it saw.
fn record_signals(app: &mut App, result: Result<(), String>) -> std::sync::mpsc::Receiver<u64> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.subsonic_setup_signal = Box::new(move |revision| {
        tx.send(revision)
            .expect("the test holds the signal receiver");
        result.clone()
    });
    rx
}

/// A stub holding the committed setup and credential a launch starts from,
/// with its startup attempt begun under the returned generation. The test
/// holds the state-dir guard, so every durable write of the commit paths lands
/// in it.
fn app_with_a_committed_setup() -> (App, SetupGeneration) {
    let mut app = make_app_stub();
    app.config.lock().unwrap().subsonic_setup = Some(committed_setup());
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Subsonic, "secret")
        .expect("a saved credential");
    let generation = app.subsonic_runtime.gate.begin_setup();
    (app, generation)
}

/// Contract (spec `subsonic-service` *Subsonic is a singleton Remote Service*,
/// design D1; change `unify-service-setup-lifecycle` row 1.1): `ping` answered,
/// so the runtime holds the client and reports Ready, and the one post-Ready
/// step follows under the committed generation, its folder list stored.
#[test]
fn startup_reports_ready_and_runs_the_music_folder_load() {
    let _guard = TestStateDirGuard::new();
    let (mut app, generation) = app_with_a_committed_setup();

    app.apply_subsonic_startup_completion(completion(
        generation,
        Ok(SubsonicWorkerStep::Pinged(client())),
    ));

    assert_eq!(app.subsonic_runtime.gate.state, ServiceState::Ready);
    assert!(app.subsonic_runtime.gate.committed.is_some());
    let load = app
        .setup
        .subsonic_startup_rx
        .take()
        .expect("the Ready startup runs the shared Music folder load");
    assert!(app.subsonic_runtime.accepts(load.generation));

    app.apply_subsonic_startup_completion(completion(
        load.generation,
        Ok(SubsonicWorkerStep::Listed(vec![music_folder()])),
    ));

    assert_eq!(app.subsonic_runtime.folders, vec![music_folder()]);
}

/// Contract (spec `subsonic-service` *Subsonic is a singleton Remote Service*,
/// scenario *Subsonic is unreachable at start*): an unreachable server reports
/// Unavailable, keeps the stored credential, and leaves every other Service
/// exactly where it was.
#[test]
fn an_unreachable_server_leaves_the_other_services_untouched() {
    let _guard = TestStateDirGuard::new();
    let (mut app, generation) = app_with_a_committed_setup();
    app.emby_runtime.state = ServiceState::Ready;
    app.audiobookshelf_runtime.state = ServiceState::Ready;

    app.apply_subsonic_startup_completion(completion(generation, Err(SubsonicError::Unreachable)));

    assert_eq!(app.subsonic_runtime.gate.state, ServiceState::Unavailable);
    assert_eq!(app.emby_runtime.state, ServiceState::Ready);
    assert_eq!(app.audiobookshelf_runtime.state, ServiceState::Ready);
    assert_eq!(
        mbv_config::load_service_secret(mbv_queue::ServiceKind::Subsonic),
        Some("secret".into())
    );
}

/// Contract (spec `subsonic-service` *Every request is bounded and failures
/// are classified*): a rejected credential reports Needs authentication, not
/// the Unavailable a connectivity failure reports.
#[test]
fn a_rejected_credential_reports_needs_authentication() {
    let _guard = TestStateDirGuard::new();
    let (mut app, generation) = app_with_a_committed_setup();

    app.apply_subsonic_startup_completion(completion(
        generation,
        Err(SubsonicError::CredentialRejected),
    ));

    assert_eq!(
        app.subsonic_runtime.gate.state,
        ServiceState::NeedsAuthentication
    );
}

/// Contract (spec `subsonic-service`, design D10): a local Owner that did not
/// advertise `subsonic-queue` refuses the setup signal, and the refusal
/// flashes as a warning while the committed setup stays.
#[test]
fn a_refused_signal_flashes_the_restart_requirement() {
    let _guard = TestStateDirGuard::new();
    let (mut app, generation) = app_with_a_committed_setup();
    let signals = record_signals(
        &mut app,
        Err("the running mbv cannot hold Subsonic items; restart it".into()),
    );

    app.apply_subsonic_setup_completion(SetupCompletion {
        generation,
        previous_state: ServiceState::Connecting,
        result: Ok(SubsonicValidatedCandidate {
            setup: committed_setup(),
            password: "secret".into(),
            client: client(),
            levels: vec!["album".to_owned()],
        }),
    });

    assert!(
        app.toast_cards().iter().any(|card| {
            card.toast.text == "the running mbv cannot hold Subsonic items; restart it"
                && card.toast.severity == ToastSeverity::Warning
        }),
        "the refused signal flashes its restart requirement"
    );
    assert_eq!(signals.try_recv(), Ok(1));
    assert_eq!(
        app.config.lock().unwrap().subsonic_setup,
        Some(committed_setup())
    );
}
