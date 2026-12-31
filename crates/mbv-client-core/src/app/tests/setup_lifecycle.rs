//! The setup lifecycle's attempt rule (spec `service-management`, *A setup
//! attempt always ends*), driven through Subsonic's seams (change
//! `collapse-service-setup-lifecycle`, row 2.2): a Save that outlives its
//! Service, a Test that follows a Save, and a worker that stopped without an
//! answer each end their attempt and free the form.

use crate::app::App;
use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::SubsonicValidatedCandidate;
use crate::app::state::service_setup::{SetupAttempt, SetupService};
use crate::app::tests;
use mbv_config::Service;
use mbv_core::service_runtime::ServiceState;
use mbv_subsonic::{SubsonicAuth, SubsonicClient, SubsonicError};
use rstest::rstest;
use std::sync::{Mutex, mpsc};

/// The server the lifecycle tests name. A closed loopback port, so no test
/// reaches a real server.
const SERVER: &str = "http://127.0.0.1:1";

/// The four fields a Save or a Test sends, in the form's order.
fn fields(password: &str) -> [String; 4] {
    [
        SERVER.to_owned(),
        "ada".to_owned(),
        password.to_owned(),
        "album".to_owned(),
    ]
}

/// The candidate a server that accepted the typed values yields.
fn accepted_candidate() -> SubsonicValidatedCandidate {
    SubsonicValidatedCandidate {
        setup: mbv_config::SubsonicSetup::new(SERVER, "ada"),
        password: "secret".into(),
        client: SubsonicClient::new(SERVER, "ada", &SubsonicAuth::Password("secret".into()))
            .expect("the candidate's own values build a client"),
        levels: vec!["album".to_owned()],
    }
}

/// Install a validation seam that hands out one receiver, and return the sender
/// that answers it: the test decides when the Save's worker answers.
fn hold_next_save(
    app: &mut App,
) -> mpsc::Sender<Result<SubsonicValidatedCandidate, SubsonicError>> {
    let (tx, rx) = mpsc::channel();
    let held = Mutex::new(Some(rx));
    app.subsonic_setup_validation = Box::new(move |_request| {
        held.lock()
            .unwrap()
            .take()
            .expect("the test starts one Save")
    });
    tx
}

/// A receiver whose worker stopped without answering.
fn stopped_worker<T>() -> mpsc::Receiver<T> {
    let (tx, rx) = mpsc::channel();
    drop(tx);
    rx
}

/// Contract (spec `service-management` *A setup attempt always ends*): a Save
/// whose Service is disabled before its answer ends its attempt, commits
/// nothing, and leaves the Service Disabled.
#[test]
fn a_save_whose_service_is_disabled_ends_without_committing() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let answer = hold_next_save(&mut app);
    app.submit_subsonic_setup(fields("secret"));

    app.set_service_enabled(Service::Subsonic, false);
    answer
        .send(Ok(accepted_candidate()))
        .expect("the drain holds the receiver");
    app.drain_startup_workers();

    assert_eq!(
        app.setup_status(SetupService::Subsonic).attempt,
        SetupAttempt::Idle
    );
    assert_eq!(app.subsonic_runtime.gate.state, ServiceState::Disabled);
    assert!(app.config.lock().unwrap().subsonic_setup.is_none());
}

/// Contract (spec `service-management` *A setup attempt always ends*): a Test
/// after a successful Save reaches its worker, because the Save's drain freed
/// the attempt the Test needs.
#[test]
fn a_test_after_a_successful_save_reaches_its_worker() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.answer_subsonic_folder_load_for_test(Vec::new());
    app.accept_subsonic_setup_for_test();
    app.submit_subsonic_setup(fields("secret"));
    app.drain_startup_workers();
    let (tested_tx, tested_rx) = mpsc::channel();
    app.subsonic_setup_test = Box::new(move |server_url, _username, _password| {
        let _ = tested_tx.send(server_url);
        stopped_worker()
    });

    app.test_subsonic_setup(fields("secret"));

    assert_eq!(tested_rx.try_recv(), Ok(SERVER.to_owned()));
    assert_eq!(
        app.setup_status(SetupService::Subsonic).attempt,
        SetupAttempt::Testing
    );
}

/// The attempt a stopped-worker case starts.
#[derive(Clone, Copy, Debug)]
enum Attempt {
    Save,
    Test,
}

/// Start `attempt` with the typed fields, as the form's button does.
fn start_attempt(app: &mut App, attempt: Attempt) {
    match attempt {
        Attempt::Save => app.submit_subsonic_setup(fields("secret")),
        Attempt::Test => app.test_subsonic_setup(fields("secret")),
    }
}

/// Contract (spec `service-management` *A setup attempt always ends*): a
/// Save's or a Test's worker that stopped without an answer frees the form,
/// keeps the Service at the state it held, and raises one warning toast. The
/// stub seams hand out workers that stopped.
#[rstest]
#[case::save_stops(Attempt::Save, "Subsonic setup stopped unexpectedly; retry")]
#[case::test_stops(Attempt::Test, "Subsonic test stopped unexpectedly; retry")]
fn a_stopped_worker_frees_the_form_and_keeps_the_service_ready(
    #[case] attempt: Attempt,
    #[case] message: &'static str,
) {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.subsonic_runtime.gate.state = ServiceState::Ready;
    start_attempt(&mut app, attempt);

    app.drain_startup_workers();

    assert_eq!(
        app.setup_status(SetupService::Subsonic).attempt,
        SetupAttempt::Idle
    );
    assert_eq!(app.subsonic_runtime.gate.state, ServiceState::Ready);
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Warning);
    assert_eq!(app.newest_toast_text(), message);
}
