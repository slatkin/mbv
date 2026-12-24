//! The OPDS Service's Client-side lifecycle (change `add-opds-ebook-reader`,
//! task 5.1): the setup a validated candidate commits, the previous setup a
//! rejected credential keeps, the completion a superseded attempt cannot apply,
//! the purge a replacement or a removal runs, and the enable flag's two
//! directions.

use super::*;
use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::session::service_startup::{
    OpdsSetupCompletion, OpdsSetupRequest, OpdsValidatedCandidate,
};
use crate::app::state::service_runtime::OpdsConnection;
use mbv_config::Service;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_opds::{KosyncStatus, OpdsClient, OpdsError};

/// The server a committing test names. No request is sent for it: the client a
/// candidate carries is built, never used.
const COMMITTING_SERVER: &str = "https://read.example.test";

/// The `[reader]` font size the purge tests seed, so a survivor is visible.
const READER_FONT_SIZE: u16 = 24;

/// A candidate the server accepted: its setup, the password with it, and the
/// connection the validation proved.
fn candidate(server_url: &str, username: &str) -> OpdsValidatedCandidate {
    candidate_with_kosync(server_url, username, KosyncStatus::Available)
}

/// The same candidate against a server whose `KOSync` probe said `kosync`.
fn candidate_with_kosync(
    server_url: &str,
    username: &str,
    kosync: KosyncStatus,
) -> OpdsValidatedCandidate {
    OpdsValidatedCandidate {
        setup: mbv_config::OpdsSetup::new(server_url, username),
        password: "secret".into(),
        connection: connection(server_url, username, kosync),
    }
}

/// The connection a validation or a startup built from `server_url`.
fn connection(server_url: &str, username: &str, kosync: KosyncStatus) -> OpdsConnection {
    OpdsConnection {
        client: OpdsClient::new(server_url, username, "secret"),
        kosync,
    }
}

/// One setup validation's answer, as its worker sends it.
fn completion(
    generation: SetupGeneration,
    previous_state: ServiceState,
    result: Result<OpdsValidatedCandidate, OpdsError>,
) -> OpdsSetupCompletion {
    OpdsSetupCompletion {
        generation,
        previous_state,
        result,
    }
}

/// The committed setup the tests replace: the shape the config record holds.
fn committed_setup(server_url: &str, username: &str) -> mbv_config::OpdsSetup {
    mbv_config::OpdsSetup::new(server_url, username)
}

/// Commit `setup` with `password` through the OPDS lifecycle, as a Save does,
/// and mirror the record the transaction wrote into the live configuration.
fn persist_setup(app: &App, setup: mbv_config::OpdsSetup, password: &str) {
    let mut scratch = app.config.lock().unwrap().clone();
    mbv_config::save_opds_setup(&mut scratch, setup, password).expect("the setup commits");
    app.config.lock().unwrap().opds_setup = scratch.opds_setup;
}

/// The book cache directory a replacement or a removal purges, holding one
/// downloaded book.
fn seed_book_cache() -> std::path::PathBuf {
    let books = mbv_config::cache_dir().join("opds").join("books");
    std::fs::create_dir_all(&books).expect("the cache directory");
    std::fs::write(books.join("book-1.epub"), b"the old server's book").expect("a cached book");
    books
}

/// The local reading-progress document a replacement or a removal purges.
fn seed_reading_progress() -> std::path::PathBuf {
    let progress = mbv_config::state_dir().join("opds").join("progress.json");
    std::fs::create_dir_all(progress.parent().expect("the store directory"))
        .expect("the state directory");
    std::fs::write(&progress, b"{\"version\":1,\"books\":{}}").expect("a progress document");
    progress
}

/// A receiver its worker never answers: an attempt stays armed and the test
/// reads only the values the action handed over.
fn silent<T>() -> std::sync::mpsc::Receiver<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    drop(tx);
    rx
}

/// Contract (spec `opds-service` *OPDS setup validates against the OPDS root
/// feed before commit*, scenario *Valid OPDS setup commits*): a candidate the
/// server accepted is stored with its credential, the Service reports Ready
/// with the connection the validation proved, and the form closes.
#[test]
fn a_valid_candidate_commits_the_setup_and_reports_ready() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.open_opds_setup();
    let generation = app.opds_runtime.begin_setup();

    app.apply_opds_setup_completion(completion(
        generation,
        ServiceState::NotConfigured,
        Ok(candidate(COMMITTING_SERVER, "ada")),
    ));

    assert_eq!(app.opds_runtime.gate.state, ServiceState::Ready);
    assert!(app.opds_runtime.gate.committed.is_some());
    assert_eq!(app.opds_runtime.kosync, KosyncStatus::Available);
    assert_eq!(
        app.config.lock().unwrap().opds_setup,
        Some(committed_setup(COMMITTING_SERVER, "ada"))
    );
    assert_eq!(
        mbv_config::load_opds_secret(),
        Some("secret".into()),
        "the password is stored in the OPDS secret file"
    );
    assert!(app.setup.opds_setup_form.is_none(), "the form closes");
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Success);
}

/// Contract (spec `opds-service` *OPDS setup validates against the OPDS root
/// feed before commit*, scenario *Server rejects credentials during
/// validation*): a rejected credential commits nothing, and a first setup the
/// server refused reports Needs authentication, which is the state a Service
/// with no committed connection behind it has to describe.
#[test]
fn a_rejected_first_setup_reports_needs_authentication() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.open_opds_setup();
    let generation = app.opds_runtime.begin_setup();

    app.apply_opds_setup_completion(completion(
        generation,
        ServiceState::NotConfigured,
        Err(OpdsError::Unauthorized),
    ));

    assert_eq!(
        app.opds_runtime.gate.state,
        ServiceState::NeedsAuthentication
    );
    assert!(app.config.lock().unwrap().opds_setup.is_none());
    assert_eq!(mbv_config::load_opds_secret(), None);
    let form = app
        .setup
        .opds_setup_form
        .as_ref()
        .expect("a failed Save keeps the form");
    assert!(!form.busy);
    assert!(
        form.running.is_none(),
        "a failed Save leaves no attempt running"
    );
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Warning);
    assert!(!app.newest_toast_text().is_empty(), "the toast reports it");
}

/// Contract (spec `opds-service` *OPDS setup validates against the OPDS root
/// feed before commit*, scenario *Server rejects credentials during
/// validation*): a rejected candidate over a committed setup stores nothing and
/// leaves that setup, its credential, and the Service state exactly as they
/// were.
#[test]
fn a_rejected_credential_keeps_the_previous_setup() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    persist_setup(
        &app,
        committed_setup("https://read.example.test", "ada"),
        "saved",
    );
    app.opds_runtime.gate.state = ServiceState::Ready;
    app.open_opds_setup();
    let generation = app.opds_runtime.begin_setup();
    if let Some(form) = app.setup.opds_setup_form.as_mut() {
        form.busy = true;
    }

    app.apply_opds_setup_completion(completion(
        generation,
        ServiceState::Ready,
        Err(OpdsError::Unauthorized),
    ));

    assert_eq!(app.opds_runtime.gate.state, ServiceState::Ready);
    assert_eq!(
        app.config.lock().unwrap().opds_setup,
        Some(committed_setup("https://read.example.test", "ada"))
    );
    assert_eq!(mbv_config::load_opds_secret(), Some("saved".into()));
}

/// Contract (spec `opds-service` *OPDS is a singleton Remote Service*): a
/// server that does not answer during a first setup reports Unavailable, not
/// Needs authentication, and no other Service's state moves with it.
#[test]
fn an_unreachable_server_reports_unavailable() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.emby_runtime.state = ServiceState::Ready;
    app.audiobookshelf_runtime.state = ServiceState::Ready;
    app.subsonic_runtime.gate.state = ServiceState::Ready;
    app.open_opds_setup();
    let generation = app.opds_runtime.begin_setup();

    app.apply_opds_setup_completion(completion(
        generation,
        ServiceState::NotConfigured,
        Err(OpdsError::Http {
            detail: "connection refused".into(),
        }),
    ));

    assert_eq!(app.opds_runtime.gate.state, ServiceState::Unavailable);
    assert_eq!(app.emby_runtime.state, ServiceState::Ready);
    assert_eq!(app.audiobookshelf_runtime.state, ServiceState::Ready);
    assert_eq!(app.subsonic_runtime.gate.state, ServiceState::Ready);
}

/// Contract (design D3's generation fence): a completion from an attempt a
/// newer one superseded changes neither the Service state nor the stored setup.
#[test]
fn a_completion_from_a_superseded_attempt_is_dropped() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    persist_setup(
        &app,
        committed_setup("https://read.example.test", "ada"),
        "saved",
    );
    app.opds_runtime.gate.state = ServiceState::Ready;
    let stale = app.opds_runtime.begin_setup();
    let latest = app.opds_runtime.begin_setup();

    app.apply_opds_setup_completion(completion(
        stale,
        ServiceState::Ready,
        Ok(candidate("https://other.example.test", "ada")),
    ));

    assert!(app.opds_runtime.accepts(latest));
    assert!(!app.opds_runtime.accepts(stale));
    assert_eq!(app.opds_runtime.gate.state, ServiceState::Connecting);
    assert!(
        app.opds_runtime.gate.committed.is_none(),
        "the stale candidate committed no client"
    );
    assert_eq!(
        app.config.lock().unwrap().opds_setup,
        Some(committed_setup("https://read.example.test", "ada"))
    );
    assert_eq!(mbv_config::load_opds_secret(), Some("saved".into()));
}

/// Contract (spec `opds-service` *Downloaded books are cached locally and
/// purged on Service replacement or removal*, scenario *OPDS Service is
/// replaced*): saving another server replaces the stored setup and its
/// credential, purges the books and reading positions the previous setup owned,
/// and keeps the `[reader]` display preferences, which name no server item.
#[test]
fn a_replacement_purges_the_old_state_and_keeps_the_reader_preferences() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    persist_setup(
        &app,
        committed_setup("https://read.example.test", "ada"),
        "old-secret",
    );
    app.config.lock().unwrap().reader.epub_font_size_px = READER_FONT_SIZE;
    mbv_config::save_config_settings(&app.config.lock().unwrap().clone())
        .expect("the reader preferences persist");
    let books = seed_book_cache();
    let progress = seed_reading_progress();
    app.opds_runtime.gate.state = ServiceState::Ready;
    let generation = app.opds_runtime.begin_setup();

    app.replace_opds_setup(
        generation,
        ServiceState::Ready,
        candidate_with_kosync(
            "https://other-read.example.test",
            "alan",
            KosyncStatus::Unavailable,
        ),
    );

    assert!(!books.exists(), "the previous server's books are purged");
    assert!(
        !progress.exists(),
        "the previous server's reading progress is purged"
    );
    let committed = app
        .config
        .lock()
        .unwrap()
        .opds_setup
        .clone()
        .expect("the replacement commits");
    assert_eq!(committed.server_url, "https://other-read.example.test");
    assert_eq!(committed.username, "alan");
    assert_eq!(committed.revision, 2);
    assert_eq!(mbv_config::load_opds_secret(), Some("secret".into()));
    assert_eq!(app.opds_runtime.gate.state, ServiceState::Ready);
    assert_eq!(
        app.opds_runtime.kosync,
        KosyncStatus::Unavailable,
        "the replacement's own probe answers for the new server"
    );
    let stored = mbv_config::load_config().expect("the saved configuration parses");
    assert_eq!(
        stored.reader.epub_font_size_px, READER_FONT_SIZE,
        "the reader preferences outlive the replacement"
    );
}

/// Contract (spec `opds-service` *Downloaded books are cached locally and
/// purged on Service replacement or removal*, scenario *OPDS Service is
/// replaced*): a removal drops the setup record, its secret file, and the books
/// and reading positions the catalog filled, and keeps the `[reader]`
/// preferences.
#[test]
fn a_removal_purges_the_state_and_deletes_the_secret() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    persist_setup(
        &app,
        committed_setup("https://read.example.test", "ada"),
        "old-secret",
    );
    app.config.lock().unwrap().reader.page_zoom_percent = 150;
    mbv_config::save_config_settings(&app.config.lock().unwrap().clone())
        .expect("the reader preferences persist");
    app.opds_runtime.gate.state = ServiceState::Ready;
    app.opds_runtime.kosync = KosyncStatus::Available;
    let books = seed_book_cache();
    let progress = seed_reading_progress();

    app.remove_opds_confirmed();

    assert!(app.config.lock().unwrap().opds_setup.is_none());
    assert_eq!(
        mbv_config::load_opds_secret(),
        None,
        "the secret file goes with the setup"
    );
    assert!(!books.exists(), "the cached books are purged");
    assert!(!progress.exists(), "the reading progress is purged");
    assert_eq!(app.opds_runtime.gate.state, ServiceState::NotConfigured);
    assert!(app.opds_runtime.gate.committed.is_none());
    assert_eq!(app.opds_runtime.kosync, KosyncStatus::Unavailable);
    let stored = mbv_config::load_config().expect("the saved configuration parses");
    assert!(stored.opds_setup.is_none());
    assert_eq!(
        stored.reader.page_zoom_percent, 150,
        "the reader preferences outlive the removal"
    );
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Success);
}

/// Contract (spec `opds-service` *OPDS is a singleton Remote Service*): a
/// removal asked of a Service with no saved setup raises no confirmation,
/// because there is nothing to clear.
#[test]
fn a_removal_without_a_saved_setup_asks_nothing() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();

    app.request_opds_removal();

    assert!(
        app.pending_overlay.is_none(),
        "a Service with no saved setup raises no confirmation"
    );
}

/// Contract (spec `service-enablement`, *A flag is written*): disabling OPDS
/// stops its runtime and the saved setup and credential it would start from
/// again stay.
#[test]
fn disabling_opds_drops_its_runtime_keeping_the_setup() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    persist_setup(
        &app,
        committed_setup("https://read.example.test", "ada"),
        "saved",
    );
    app.opds_runtime.gate.state = ServiceState::Ready;

    app.set_service_enabled(Service::Opds, false);

    assert_eq!(app.opds_runtime.gate.state, ServiceState::Disabled);
    assert!(app.opds_runtime.gate.committed.is_none());
    assert_eq!(app.opds_runtime.kosync, KosyncStatus::Unavailable);
    let committed = mbv_config::load_config().expect("the saved configuration parses");
    assert!(!committed.service_enabled(Service::Opds));
    assert!(committed.opds_setup.is_some());
    assert_eq!(mbv_config::load_opds_secret(), Some("saved".into()));
}

/// Contract (spec `service-enablement`, *Re-enabling a disabled Service*):
/// enabling OPDS starts its startup worker from the saved setup, so the Service
/// leaves Disabled for Connecting.
#[test]
fn enabling_opds_starts_it_from_the_saved_setup() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    persist_setup(&app, committed_setup("http://127.0.0.1:1", "ada"), "saved");
    app.config
        .lock()
        .unwrap()
        .set_service_enabled(Service::Opds, false);
    app.opds_runtime.gate.state = ServiceState::Disabled;

    app.set_service_enabled(Service::Opds, true);

    assert_eq!(app.opds_runtime.gate.state, ServiceState::Connecting);
    assert!(app.setup.opds_startup_rx.is_some());
    assert!(
        mbv_config::load_config()
            .expect("the saved configuration parses")
            .service_enabled(Service::Opds)
    );
}

/// Contract (design D11's keep-save): a submit that leaves the password empty
/// over the committed connection hands its worker the saved credential, and a
/// Test does the same, so a repair of the same account needs no password.
#[test]
fn an_empty_password_saves_and_tests_with_the_stored_credential() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    persist_setup(&app, committed_setup(COMMITTING_SERVER, "ada"), "saved");
    let (saved_tx, saved_rx) = std::sync::mpsc::channel();
    app.opds_setup_validation = Box::new(move |request: OpdsSetupRequest| {
        let _ = saved_tx.send(request.password);
        silent()
    });
    let (tested_tx, tested_rx) = std::sync::mpsc::channel();
    app.opds_setup_test = Box::new(
        move |_server_url: String, _username: String, password: String| {
            let _ = tested_tx.send(password);
            silent()
        },
    );
    app.fill_opds_setup_form([
        COMMITTING_SERVER.to_owned(),
        "ada".to_owned(),
        String::new(),
    ]);

    app.submit_opds_setup();
    app.test_opds_setup(COMMITTING_SERVER, "ada", "");

    assert_eq!(saved_rx.try_recv(), Ok("saved".to_string()));
    assert_eq!(tested_rx.try_recv(), Ok("saved".to_string()));
    assert!(
        app.setup
            .opds_setup_form
            .as_ref()
            .is_some_and(|form| form.busy),
        "the Save runs until its worker answers"
    );
    assert!(app.setup.opds_test_rx.is_some());
}
