//! The enabled flag's runtime contract (change `per-source-settings-pages`,
//! design D3/D4): a disabled Service starts no worker at startup, the toggle
//! persists the flag before it acts, and it starts or stops the worker it
//! names while every saved setup stays.

use super::*;
use crate::app::config::TestStateDirGuard;
use mbv_config::{EmbySetup, Service};
use mbv_core::service_runtime::ServiceState;

/// The configured Emby setup the tests below start from.
fn emby_config() -> crate::app::config::Config {
    crate::app::config::Config {
        emby_setup: Some(EmbySetup::new("http://127.0.0.1:1", "user-id")),
        ..Default::default()
    }
}

/// The configured Subsonic setup the tests below start from. The URL is a
/// closed loopback port, so the startup worker a toggle starts fails at once
/// instead of reaching a server.
fn subsonic_config() -> crate::app::config::Config {
    crate::app::config::Config {
        subsonic_setup: Some(mbv_config::SubsonicSetup::new("http://127.0.0.1:1", "ada")),
        ..Default::default()
    }
}

/// A saved Subsonic credential, so the Service counts as configured.
fn save_subsonic_credential() {
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Subsonic, "secret").unwrap();
}

/// A saved Emby credential, so the Service counts as configured.
fn save_emby_credential() {
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Emby, "token").unwrap();
}

/// Make the next settings save fail: the save path reads `config.toml` back
/// before it writes, so a file it cannot parse fails the save after the
/// in-memory flag was already written.
fn break_the_config_save() {
    std::fs::write(mbv_config::config_path(), "[services").unwrap();
}

/// Contract (spec `service-enablement`, "Disabled Remote Service at start"):
/// the startup step starts no worker for a disabled Service and seeds its
/// state Disabled, whatever the saved setup says.
#[test]
fn a_disabled_emby_starts_no_worker() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let config = emby_config();
    *app.config.lock().unwrap() = config.clone();
    save_emby_credential();
    app.config
        .lock()
        .unwrap()
        .set_service_enabled(Service::Emby, false);
    app.setup.emby_startup_request = Some(crate::app::state::service_setup::StartupRequest {
        config,
        generation: app.emby_runtime.generation(),
    });

    app.start_enabled_service_workers();

    assert_eq!(app.emby_runtime.state, ServiceState::Disabled);
    assert!(app.setup.emby_startup_request.is_none());
    assert!(app.setup.emby_startup_rx.is_none());
}

/// Contract (spec `service-enablement`, "Disabled Feeds at start"): no feed
/// fetch starts while the Feeds Service is disabled, even with subscriptions
/// configured.
#[test]
fn a_disabled_feeds_starts_no_fetch() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.feed_tab.subscriptions = vec![mbv_config::FeedSubscription {
        name: "News".into(),
        url: "https://example.test/feed".into(),
        kind: mbv_queue::FeedKind::Audio,
    }];
    app.config
        .lock()
        .unwrap()
        .set_service_enabled(Service::Feeds, false);

    app.start_enabled_service_workers();

    assert!(!app.feed_tab.loading);
}

/// Contract (spec `service-enablement`, "A disabled Service is not started or
/// connected": a disabled Service SHALL NOT load its content; PR 1095 review):
/// a manual refresh while Feeds is disabled spawns no fetch — feed fetches need
/// nothing but the subscription list, so unlike Emby and Audiobookshelf they
/// would otherwise reload the tab behind the flag.
#[test]
fn a_disabled_feeds_manual_refresh_starts_no_fetch() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.feed_tab.subscriptions = vec![mbv_config::FeedSubscription {
        name: "News".into(),
        url: "https://example.test/feed".into(),
        kind: mbv_queue::FeedKind::Audio,
    }];
    app.config
        .lock()
        .unwrap()
        .set_service_enabled(Service::Feeds, false);

    app.refresh_feeds();

    assert!(!app.feed_tab.loading);
    assert_eq!(app.feed_tab.pending_results, 0);
}

/// Contract (spec `service-enablement`, "A disabled Service is not started or
/// connected": a disabled Service SHALL NOT load its content; PR 1095 review):
/// the startup step creates no idle feed and spawns no fetch for it while Feeds
/// is disabled, though an RSS URL is configured.
#[test]
fn a_disabled_feeds_starts_no_idle_feed() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.config.lock().unwrap().idle_feed_rss_url = "https://example.test/rss".into();
    app.config
        .lock()
        .unwrap()
        .set_service_enabled(Service::Feeds, false);

    app.start_client_services();

    assert!(app.idle_feed.is_none());
}

/// Contract (spec `service-enablement`, "A flag is written"): turning a Service
/// off writes the flag to the config file and stops its worker, keeping the
/// saved setup the Service would start from again.
#[test]
fn disabling_a_service_persists_the_flag_and_stops_the_worker() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    *app.config.lock().unwrap() = emby_config();
    save_emby_credential();
    app.emby_runtime.state = ServiceState::Ready;

    app.set_service_enabled(Service::Emby, false);

    assert_eq!(app.emby_runtime.state, ServiceState::Disabled);
    assert!(app.emby_runtime.committed.is_none());
    let committed = mbv_config::load_config().unwrap();
    assert!(!committed.service_enabled(Service::Emby));
    assert!(committed.emby_setup.is_some());
}

/// Contract (spec `service-enablement`, "Re-enabling a disabled Service"):
/// turning a Service back on writes the flag and starts its worker from the
/// saved setup, so the Service leaves Disabled.
#[test]
fn enabling_a_service_starts_its_worker_from_the_saved_setup() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    *app.config.lock().unwrap() = emby_config();
    save_emby_credential();
    app.config
        .lock()
        .unwrap()
        .set_service_enabled(Service::Emby, false);
    app.emby_runtime.state = ServiceState::Disabled;

    app.set_service_enabled(Service::Emby, true);

    assert_eq!(app.emby_runtime.state, ServiceState::Connecting);
    assert!(app.setup.emby_startup_rx.is_some());
    assert!(
        mbv_config::load_config()
            .unwrap()
            .service_enabled(Service::Emby)
    );
}

/// Contract (spec `service-enablement`, "A flag is written"; design D9):
/// disabling Subsonic stops its runtime, and the saved setup and credential it
/// would start from again stay.
#[test]
fn disabling_subsonic_drops_its_runtime_keeping_the_setup() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    *app.config.lock().unwrap() = subsonic_config();
    save_subsonic_credential();
    app.subsonic_runtime.gate.state = ServiceState::Ready;

    app.set_service_enabled(Service::Subsonic, false);

    assert_eq!(app.subsonic_runtime.gate.state, ServiceState::Disabled);
    let committed = mbv_config::load_config().unwrap();
    assert!(!committed.service_enabled(Service::Subsonic));
    assert!(committed.subsonic_setup.is_some());
    assert_eq!(
        mbv_config::load_service_secret(mbv_queue::ServiceKind::Subsonic),
        Some("secret".into())
    );
}

/// Contract (spec `service-enablement`, "Re-enabling a disabled Service";
/// design D9): enabling Subsonic starts its startup worker from the saved
/// setup, so the Service leaves Disabled and Connecting.
#[test]
fn enabling_subsonic_starts_it_from_the_saved_setup() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    *app.config.lock().unwrap() = subsonic_config();
    save_subsonic_credential();
    app.config
        .lock()
        .unwrap()
        .set_service_enabled(Service::Subsonic, false);
    app.subsonic_runtime.gate.state = ServiceState::Disabled;

    app.set_service_enabled(Service::Subsonic, true);

    assert_eq!(app.subsonic_runtime.gate.state, ServiceState::Connecting);
    assert!(app.setup.subsonic_startup_rx.is_some());
    assert!(
        mbv_config::load_config()
            .unwrap()
            .service_enabled(Service::Subsonic)
    );
}

/// Contract (spec `service-enablement`, "A flag is written"; PR 1095 review):
/// the runtime state changes only after a save that succeeded, so a failed
/// save leaves the previous flag in memory and the running worker in place.
#[test]
fn a_failed_save_keeps_the_previous_flag_and_leaves_the_runtime() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    *app.config.lock().unwrap() = emby_config();
    save_emby_credential();
    app.emby_runtime.state = ServiceState::Ready;
    break_the_config_save();

    app.set_service_enabled(Service::Emby, false);

    assert!(app.config.lock().unwrap().service_enabled(Service::Emby));
    assert_eq!(app.emby_runtime.state, ServiceState::Ready);
}

/// Contract (spec `service-enablement`, "A flag is written"; PR 1095 review):
/// writing the value the flag already holds saves nothing and starts nothing.
/// The broken save path proves it — a write would have restored the flag's
/// negation and started the worker.
#[test]
fn setting_the_flag_it_already_holds_starts_nothing() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    *app.config.lock().unwrap() = emby_config();
    save_emby_credential();
    app.emby_runtime.state = ServiceState::Disabled;
    break_the_config_save();

    app.set_service_enabled(Service::Emby, true);

    assert!(app.config.lock().unwrap().service_enabled(Service::Emby));
    assert_eq!(app.emby_runtime.state, ServiceState::Disabled);
    assert!(app.setup.emby_startup_rx.is_none());
}

/// Contract (design D4, the toggle's stale-completion rule): a setup
/// completion issued before the toggle is discarded exactly as a setup
/// replacement discards one, so enabling a Service cannot land a validation
/// that already finished.
#[test]
fn a_setup_completion_from_before_the_toggle_is_discarded() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let config = emby_config();
    *app.config.lock().unwrap() = config.clone();
    let generation = app.emby_runtime.begin_setup();

    app.set_service_enabled(Service::Emby, false);
    let content = app.apply_emby_setup_completion_without_network(
        crate::app::state::service_setup::SetupCompletion {
            generation,
            previous_state: ServiceState::Ready,
            result: Ok(
                crate::app::dispatch::session::service_startup::EmbySetupCandidate {
                    startup: crate::app::dispatch::session::service_startup::Startup {
                        client: mbv_emby::EmbyClient::new(config),
                        bootstrap: mbv_emby::EmbyBootstrap::default(),
                        setup: EmbySetup::new("http://127.0.0.1:1", "user-id"),
                    },
                    levels: Vec::new(),
                },
            ),
        },
    );

    assert!(content.is_none());
    assert_eq!(app.emby_runtime.state, ServiceState::Disabled);
}

/// Contract (design D9's Client half): disabling Snapcast stops its worker and
/// signals the local Owner on the committed record's own revision, so the
/// Owner rereads the flag — and the saved setup stays for re-enabling.
#[test]
fn disabling_snapcast_stops_the_worker_and_signals_its_revision() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let saved =
        mbv_config::save_snapcast_setup(&mbv_config::SnapcastSetup::new("music.local")).unwrap();
    *app.config.lock().unwrap() = crate::app::config::Config {
        snapcast_setup: Some(saved.clone()),
        ..Default::default()
    };
    let (tx, rx) = std::sync::mpsc::channel();
    app.snapclient_setup_signal = Box::new(move |revision| {
        let _ = tx.send(revision);
        Ok(())
    });
    app.snapcast_runtime.gate.state = ServiceState::Ready;

    app.set_service_enabled(Service::Snapcast, false);

    assert_eq!(app.snapcast_runtime.gate.state, ServiceState::Disabled);
    assert_eq!(rx.try_recv(), Ok(saved.revision));
    assert!(app.config.lock().unwrap().snapcast_setup.is_some());
}

/// Contract (design D4, the toggle's Snapcast half): enabling a Service whose
/// worker already runs leaves that worker's generation and state alone. A
/// generation bump would reject every event the running worker reports while
/// no new worker starts, so the Service would stay stuck at Connecting. The
/// flag is off here because a toggle only reaches the worker start when it
/// changes the flag.
#[test]
fn enabling_a_running_snapcast_worker_keeps_its_generation_and_state() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let saved =
        mbv_config::save_snapcast_setup(&mbv_config::SnapcastSetup::new("music.local")).unwrap();
    *app.config.lock().unwrap() = crate::app::config::Config {
        snapcast_setup: Some(saved),
        ..Default::default()
    };
    app.config
        .lock()
        .unwrap()
        .set_service_enabled(Service::Snapcast, false);
    let (sender, _outbound) = mbv_snapcast::SnapcastSender::test_channel();
    app.snapcast_runtime.sender = Some(sender);
    let tag = app.snapcast_runtime.record_worker_start();
    app.snapcast_runtime.gate.state = ServiceState::Ready;

    app.set_service_enabled(Service::Snapcast, true);

    assert_eq!(app.snapcast_runtime.gate.state, ServiceState::Ready);
    assert!(
        app.snapcast_runtime.worker_events_current(tag),
        "the running worker's generation stands, so its events still apply"
    );
    assert!(
        mbv_config::load_config()
            .unwrap()
            .service_enabled(Service::Snapcast),
        "the flag the toggle wrote stands"
    );
}
