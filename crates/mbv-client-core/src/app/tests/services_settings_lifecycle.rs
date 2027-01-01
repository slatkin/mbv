use super::*;
use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::session::service_startup::EmbySetupCandidate;
use crate::app::state::service_setup::{SetupAttempt, SetupCompletion, SetupService};
use crate::forms::FormRefusal;
use mbv_config::EmbySetup;
use mbv_core::service_runtime::ServiceState;
use mbv_ui_model::settings::ServiceActionIntent;

/// The refusal the Emby form's empty password field raises over a connection
/// its saved credential cannot cover (design D11).
fn password_required() -> FormRefusal {
    FormRefusal::at("password", "Password is required")
}

/// The refusal the Audiobookshelf form's empty API key field raises when no
/// saved key covers it (design D11).
fn api_key_required() -> FormRefusal {
    FormRefusal::at("apiKey", "API key is required")
}

/// The four values the Emby setup form submits, in [`forms::EMBY_SETUP_RULES`]
/// order: the server URL, the username, the password (empty keeps the saved
/// credential), and the Library layout.
fn emby_fields(server_url: &str, username: &str, password: &str) -> [String; 4] {
    [server_url, username, password, crate::forms::LAYOUT_GROUPED].map(str::to_owned)
}

#[test]
fn unavailable_emby_retry_is_one_bounded_generation() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().emby_setup = Some(EmbySetup::new("http://127.0.0.1:1", "user-id"));
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Emby, "token").unwrap();
    app.emby_runtime.state = ServiceState::Unavailable;
    app.open_services_settings();
    let generation = app.emby_runtime.generation();
    app.route_service_action(ServiceActionIntent::RetryEmby);
    assert_eq!(app.emby_runtime.state, ServiceState::Connecting);
    assert_ne!(app.emby_runtime.generation(), generation);
    let retry_generation = app.emby_runtime.generation();
    app.route_service_action(ServiceActionIntent::RetryEmby);
    assert_eq!(app.emby_runtime.generation(), retry_generation);
    assert!(app.setup.emby_startup_rx.is_some());
}

#[test]
fn unavailable_emby_without_secret_moves_to_needs_authentication() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().emby_setup =
        Some(EmbySetup::new("https://emby.example.test", "user-id"));
    app.emby_runtime.state = ServiceState::Unavailable;
    app.open_services_settings();
    app.route_service_action(ServiceActionIntent::RetryEmby);
    assert_eq!(app.emby_runtime.state, ServiceState::NeedsAuthentication);
    assert!(app.setup.emby_startup_rx.is_none());
}

/// Contract (spec `service-management` *Service replacement and removal clear
/// owned state*, user decision 2026-12-10): a Save over a different server
/// replaces the committed setup and its credential at once. The Save the user
/// pressed is the whole answer, so no confirmation stands in between.
#[test]
fn a_save_over_a_different_server_replaces_the_setup() {
    let _guard = TestStateDirGuard::new();
    let old_setup = EmbySetup::new("https://old.example", "old-user");
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().emby_setup = Some(old_setup);
    app.emby_runtime.state = ServiceState::Ready;
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Emby, "old-token").unwrap();
    app.open_services_settings();
    let generation = app.emby_runtime.begin_setup();

    let content = app.apply_emby_setup_completion_without_network(SetupCompletion {
        generation,
        previous_state: ServiceState::Ready,
        result: Ok(validated_emby_candidate_of(replacement_emby_startup())),
    });

    assert!(
        content.is_none(),
        "the replacement delivers its own content"
    );
    assert!(
        !matches!(
            app.pending_overlay,
            Some(mbv_ui_model::overlay::OverlayRequest::Confirm(_))
        ),
        "the Save asks nothing"
    );
    assert_eq!(
        app.config
            .lock()
            .unwrap()
            .emby_setup
            .as_ref()
            .map(|setup| setup.server_url.as_str()),
        Some("https://new.example")
    );
    assert_eq!(
        mbv_config::load_service_secret(mbv_queue::ServiceKind::Emby),
        Some("new-token".into())
    );
    assert_eq!(app.emby_runtime.state, ServiceState::Ready);
}

/// The committed Emby setup at the measurement address, naming `username` where
/// the record holds one: a legacy record holds none.
fn committed_emby_setup(username: &str) -> EmbySetup {
    let setup = EmbySetup::new("http://127.0.0.1:1", "user-id");
    if username.is_empty() {
        return setup;
    }
    setup.with_username(username)
}

/// Contract (change `per-source-settings-pages`, spec `gui-settings-screen`
/// *The setup fields show the saved values*): a Save whose password field the
/// user left empty revalidates the saved credential instead of demanding a
/// password, over an unchanged server URL and username.
#[test]
fn a_save_with_an_empty_password_revalidates_the_saved_credential() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().emby_setup = Some(committed_emby_setup("ada"));
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Emby, "token").unwrap();
    app.emby_runtime.state = ServiceState::Ready;
    app.open_services_settings();

    app.submit_emby_setup(&emby_fields("http://127.0.0.1:1", "ada", ""));

    assert_eq!(
        app.setup_status(SetupService::Emby).attempt,
        SetupAttempt::Saving,
        "the keep-save validates"
    );
    assert_eq!(app.emby_runtime.state, ServiceState::Connecting);
}

/// Contract (change `per-source-settings-pages`, design D11): a typed account
/// name beside a legacy Emby record that holds none is a changed identity, so
/// the saved credential stops covering the password field and the Save refuses
/// instead of validating the committed setup and dropping the typed name.
#[test]
fn a_typed_name_over_a_legacy_record_demands_the_password() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().emby_setup = Some(committed_emby_setup(""));
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Emby, "token").unwrap();
    app.emby_runtime.state = ServiceState::Ready;
    app.open_services_settings();
    let state_before = app.emby_runtime.state;

    app.submit_emby_setup(&emby_fields("http://127.0.0.1:1", "ada", ""));

    let status = app.setup_status(SetupService::Emby);
    assert_eq!(status.attempt, SetupAttempt::Idle, "no save armed");
    assert_eq!(app.emby_runtime.state, state_before);
    assert_eq!(status.refusal, Some(password_required()));
}

/// Contract: a changed server URL or username is a new connection the saved
/// credential cannot cover, so an empty password refuses the save and names
/// the field the user must fill.
#[test]
fn an_empty_password_over_a_changed_identity_refuses_the_save() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().emby_setup =
        Some(EmbySetup::new("http://127.0.0.1:1", "user-id").with_username("ada"));
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Emby, "token").unwrap();
    app.emby_runtime.state = ServiceState::Ready;
    app.open_services_settings();
    let state_before = app.emby_runtime.state;

    app.submit_emby_setup(&emby_fields("http://127.0.0.1:1", "someone-else", ""));

    let status = app.setup_status(SetupService::Emby);
    assert_eq!(status.attempt, SetupAttempt::Idle, "no save armed");
    assert_eq!(app.emby_runtime.state, state_before);
    assert_eq!(status.refusal, Some(password_required()));
}

/// Contract: with no saved credential the password field is the only source,
/// so an empty password refuses the save.
#[test]
fn an_empty_password_with_no_saved_credential_refuses_the_save() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().emby_setup =
        Some(EmbySetup::new("http://127.0.0.1:1", "user-id").with_username("ada"));
    app.emby_runtime.state = ServiceState::Ready;
    app.open_services_settings();

    app.submit_emby_setup(&emby_fields("http://127.0.0.1:1", "ada", ""));

    let status = app.setup_status(SetupService::Emby);
    assert_eq!(status.attempt, SetupAttempt::Idle, "no save armed");
    assert_eq!(status.refusal, Some(password_required()));
}

/// Contract: a Save whose API key field the user left empty revalidates the
/// saved key against the typed server URL.
#[test]
fn an_audiobookshelf_save_with_an_empty_key_revalidates_the_saved_key() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().audiobookshelf_setup =
        Some(mbv_config::AudiobookshelfSetup::new("http://127.0.0.1:1"));
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Audiobookshelf, "key").unwrap();
    app.audiobookshelf_runtime.state = ServiceState::Ready;
    app.open_services_settings();

    app.submit_audiobookshelf_setup(["http://127.0.0.1:1".to_owned(), String::new()]);

    assert_eq!(
        app.setup_status(SetupService::Audiobookshelf).attempt,
        SetupAttempt::Saving,
        "the keep-save validates"
    );
    assert_eq!(app.audiobookshelf_runtime.state, ServiceState::Connecting);
}

/// Contract: with no saved key the API key field is the only source, so an
/// empty field refuses the save.
#[test]
fn an_audiobookshelf_save_with_no_saved_key_refuses_the_save() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().audiobookshelf_setup =
        Some(mbv_config::AudiobookshelfSetup::new("http://127.0.0.1:1"));
    app.audiobookshelf_runtime.state = ServiceState::Ready;
    app.open_services_settings();

    app.submit_audiobookshelf_setup(["http://127.0.0.1:1".to_owned(), String::new()]);

    let status = app.setup_status(SetupService::Audiobookshelf);
    assert_eq!(status.attempt, SetupAttempt::Idle, "no save armed");
    assert_eq!(status.refusal, Some(api_key_required()));
}

/// Contract (change `per-source-settings-pages`, design D11): a changed
/// Audiobookshelf server URL is a connection the saved API key does not cover,
/// so an empty key field refuses the save.
#[test]
fn an_audiobookshelf_save_over_a_changed_server_refuses_the_save() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().audiobookshelf_setup =
        Some(mbv_config::AudiobookshelfSetup::new("http://127.0.0.1:1"));
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Audiobookshelf, "key").unwrap();
    app.audiobookshelf_runtime.state = ServiceState::Ready;
    app.open_services_settings();

    app.submit_audiobookshelf_setup(["http://127.0.0.1:2".to_owned(), String::new()]);

    let status = app.setup_status(SetupService::Audiobookshelf);
    assert_eq!(status.attempt, SetupAttempt::Idle, "no save armed");
    assert_eq!(status.refusal, Some(api_key_required()));
}

/// Contract: the identity guard compares the server and the user record, not
/// the whole record — the username is the server's own display name, which an
/// admin rename may change without the identity changing.
#[test]
fn a_renamed_account_is_not_a_replacement() {
    use crate::app::dispatch::session::service_startup::setup_identity_allows_commit;
    let existing = EmbySetup::new("https://emby.example", "user-1").with_username("Ada");
    let candidate = EmbySetup::new("https://emby.example", "user-1").with_username("Ada Lovelace");

    assert!(setup_identity_allows_commit(Some(&existing), &candidate));
    assert!(!setup_identity_allows_commit(
        Some(&existing),
        &EmbySetup::new("https://other.example", "user-1")
    ));
}

/// The Emby app whose empty password field refused the save: no saved
/// credential, so the password field is the only source (design D11).
fn refused_emby_app() -> App {
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().emby_setup =
        Some(EmbySetup::new("http://127.0.0.1:1", "user-id").with_username("ada"));
    app.emby_runtime.state = ServiceState::Ready;
    app.open_services_settings();
    app.submit_emby_setup(&emby_fields("http://127.0.0.1:1", "ada", ""));
    app
}

/// Contract (change `per-source-settings-pages`, design D11 *Timing*): the
/// refused field's own keystroke clears the form's refusal.
#[test]
fn a_keystroke_in_the_refused_emby_field_clears_the_refusal() {
    let _guard = TestStateDirGuard::new();
    let mut app = refused_emby_app();

    app.clear_setup_refusal(SetupService::Emby, "password");

    assert_eq!(app.setup_status(SetupService::Emby).refusal, None);
}

/// Contract (change `per-source-settings-pages`, design D11 *Timing*): a
/// keystroke in another field leaves the refusal standing.
#[test]
fn a_keystroke_in_another_emby_field_keeps_the_refusal() {
    let _guard = TestStateDirGuard::new();
    let mut app = refused_emby_app();

    app.clear_setup_refusal(SetupService::Emby, "username");

    assert_eq!(
        app.setup_status(SetupService::Emby).refusal,
        Some(password_required())
    );
}

/// A validated Emby candidate as the setup commit's completion carries it: the
/// client a credential exchange filled, an empty bootstrap, and the setup the
/// form saved.
fn validated_emby_startup() -> crate::app::dispatch::session::service_startup::Startup {
    let mut client = mbv_emby::EmbyClient::new(crate::app::config::Config::default());
    client.apply_credential_exchange(&mbv_emby::EmbyCredentialExchange {
        server_url: "http://127.0.0.1:1".into(),
        user_id: "user-id".into(),
        username: "ada".into(),
        token: "token".into(),
    });
    crate::app::dispatch::session::service_startup::Startup {
        client,
        bootstrap: mbv_emby::EmbyBootstrap::default(),
        setup: EmbySetup::new("http://127.0.0.1:1", "user-id").with_username("ada"),
    }
}

/// The validated Emby candidate a Save's worker answers with, carrying no
/// Library layout of its own.
fn validated_emby_candidate_of(
    startup: crate::app::dispatch::session::service_startup::Startup,
) -> EmbySetupCandidate {
    EmbySetupCandidate {
        startup,
        levels: Vec::new(),
    }
}

/// Contract (change `unify-service-setup-lifecycle` row 1.3, design D1): a
/// first-setup commit reaches Ready through the one post-Ready Emby step, and
/// that step runs exactly once — one client mount, one Ready, one bootstrap
/// content apply. The step's content half re-arms Home's Recently added
/// refresh, so the count of that arming is the count of the step's runs: a
/// commit that also did the work itself, or called the step twice, would raise
/// it twice.
#[test]
fn a_first_setup_commit_runs_the_post_ready_step_once() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let generation = app.emby_runtime.begin_setup();
    let armings_before = app.home_recent_refresh_epoch;

    let content = app.apply_emby_setup_completion_without_network(SetupCompletion {
        generation,
        previous_state: ServiceState::NeedsAuthentication,
        result: Ok(validated_emby_candidate_of(validated_emby_startup())),
    });

    assert!(content.is_some(), "the commit reaches Ready");
    assert_eq!(app.emby_runtime.state, ServiceState::Ready);
    assert!(app.emby_runtime.committed.is_some(), "one client mounted");
    assert_eq!(
        app.home_recent_refresh_epoch,
        armings_before + 1,
        "the shared step's bootstrap content ran once"
    );
    assert!(
        app.ws_send_tx.is_none(),
        "the no-network seam opened no websocket"
    );
}

/// An attached launch marks Emby Ready from the saved credential and runs no
/// startup worker, so the settings page's username field stayed blank (user
/// report 2026-12-05). The account-name worker's answer fills the committed
/// setup's name.
#[test]
fn an_attached_launch_fills_the_account_name_from_the_server() {
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().emby_setup = Some(committed_emby_setup(""));
    let (in_flight, guard) = crate::app::state::service_setup::CompletionGuard::issue(
        app.inbox.sender(),
        app.emby_runtime.generation(),
        crate::app::state::service_setup::ServiceSetupEvent::EmbyAccountName,
    );
    guard.answer(Some("ada".to_string()));
    app.setup.emby_account_name_rx = Some(in_flight);

    assert!(app.drain_startup_workers().events);

    assert_eq!(app.emby_setup_committed().username, "ada");
}

/// Review finding B4: a replaced account-name worker answers after the
/// replacement has landed and cleared the field. The next drain reads that late
/// answer and discards it, so no stale event stays in the inbox.
#[test]
fn a_replaced_account_name_answer_leaves_no_deferred_event_once_the_field_is_empty() {
    use crate::app::state::service_setup::{CompletionGuard, ServiceSetupEvent};
    let mut app = tests::make_app_stub();
    let generation = app.emby_runtime.generation();
    let (_replaced, replaced_guard) = CompletionGuard::issue(
        app.inbox.sender(),
        generation,
        ServiceSetupEvent::EmbyAccountName,
    );
    let (in_flight, guard) = CompletionGuard::issue(
        app.inbox.sender(),
        generation,
        ServiceSetupEvent::EmbyAccountName,
    );
    app.setup.emby_account_name_rx = Some(in_flight);
    guard.answer(None);
    assert!(app.drain_startup_workers().events);

    replaced_guard.answer(None);
    assert!(app.inbox.next_session().is_none());
    assert!(app.has_deferred_events());

    app.drain_startup_workers();

    assert!(!app.has_deferred_events());
}

/// The validated replacement of the committed Emby setup: a Save over a
/// different server, with no socket opened (the completion's no-network seam).
fn replacement_emby_startup() -> crate::app::dispatch::session::service_startup::Startup {
    let mut client = mbv_emby::EmbyClient::new(crate::app::config::Config::default());
    client.apply_credential_exchange(&mbv_emby::EmbyCredentialExchange {
        server_url: "https://new.example".into(),
        user_id: "new-user".into(),
        username: "new-user".into(),
        token: "new-token".into(),
    });
    crate::app::dispatch::session::service_startup::Startup {
        client,
        bootstrap: mbv_emby::EmbyBootstrap::default(),
        setup: EmbySetup::new("https://new.example/", "new-user"),
    }
}

/// Contract (change `unify-service-setup-lifecycle` row 2.3, design D4): the
/// window has no page load, so the core tells it when to fill the setup fields
/// again by raising Emby's saved count. A replacement saves a setup and raises
/// it once.
#[test]
fn a_replacement_raises_the_saved_count() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().emby_setup = Some(EmbySetup::new("https://old.example", "old-user"));
    app.emby_runtime.state = ServiceState::Ready;
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Emby, "old-token").unwrap();
    // A saved subtitle preference keeps the replacement off the server it
    // would otherwise read the preferences from.
    app.config.lock().unwrap().subtitle_mode = "Forced".into();
    let generation = app.emby_runtime.begin_setup();

    let content = app.apply_emby_setup_completion_without_network(SetupCompletion {
        generation,
        previous_state: ServiceState::Ready,
        result: Ok(validated_emby_candidate_of(replacement_emby_startup())),
    });

    assert!(
        content.is_none(),
        "the replacement delivers its own content"
    );
    assert_eq!(
        app.setup_status(SetupService::Emby).saved,
        1,
        "the replacement saved a setup, so the fields refill once"
    );
}
