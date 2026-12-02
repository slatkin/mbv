use super::*;
use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::session::service_startup::{
    SnapcastSetupCompletion, SnapcastValidatedCandidate,
};
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_ui_model::overlay::OverlayRequest;
use mbv_ui_msg::{Key, KeyModifiers};

fn begin_form_setup(app: &mut App, host: &str) -> SetupGeneration {
    app.fill_snapcast_setup_form(host.into(), String::new());
    let generation = app.snapcast_runtime.begin_setup();
    let form = app.setup.snapcast_setup_form.as_mut().unwrap();
    form.generation = Some(generation);
    form.busy = true;
    generation
}

fn validated(
    generation: SetupGeneration,
    previous_state: ServiceState,
    host: &str,
) -> SnapcastSetupCompletion {
    SnapcastSetupCompletion {
        generation,
        previous_state,
        result: Ok(SnapcastValidatedCandidate {
            host: host.into(),
            port: mbv_config::DEFAULT_SNAPCAST_PORT,
        }),
    }
}

fn failed(generation: SetupGeneration, previous_state: ServiceState) -> SnapcastSetupCompletion {
    SnapcastSetupCompletion {
        generation,
        previous_state,
        result: Err(mbv_snapcast::SnapcastError::ConnectFailed),
    }
}

/// Owns the setup-success contract (spec `snapcast-service`, "Setup
/// succeeds"): a validated host and port are saved in memory and on disk,
/// the form clears, and the Service leaves Connecting only through the
/// worker, so the completion itself sets Connecting.
#[test]
fn successful_setup_saves_and_connects() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let generation = begin_form_setup(&mut app, "music.local");
    assert_eq!(app.snapcast_runtime.state, ServiceState::Connecting);

    app.apply_snapcast_setup_completion_without_network(validated(
        generation,
        ServiceState::NotConfigured,
        "music.local",
    ));

    assert_eq!(app.snapcast_runtime.state, ServiceState::Connecting);
    assert!(app.setup.snapcast_setup_form.is_none());
    let in_memory = app.config.lock().unwrap().snapcast_setup.clone().unwrap();
    assert_eq!(in_memory.host, "music.local");
    assert_eq!(in_memory.port, mbv_config::DEFAULT_SNAPCAST_PORT);
    let persisted = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(persisted.host, "music.local");
    assert_eq!(persisted.port, mbv_config::DEFAULT_SNAPCAST_PORT);
}

/// Owns the setup-failure contract (spec `snapcast-service`, "Setup fails on
/// an unreachable host"): the error lands in the form, the previous state is
/// restored, and the previous setup is unchanged in memory and on disk.
#[test]
fn failed_setup_keeps_the_old_one() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let old = mbv_config::SnapcastSetup::new("old.example");
    let old = mbv_config::save_snapcast_setup(&old).unwrap();
    app.config.lock().unwrap().snapcast_setup = Some(old.clone());
    app.snapcast_runtime.state = ServiceState::Ready;

    let generation = begin_form_setup(&mut app, "new.example");
    assert_eq!(app.snapcast_runtime.state, ServiceState::Connecting);
    app.apply_snapcast_setup_completion_without_network(failed(generation, ServiceState::Ready));

    assert_eq!(app.snapcast_runtime.state, ServiceState::Ready);
    assert_eq!(app.config.lock().unwrap().snapcast_setup, Some(old));
    let persisted = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(persisted.host, "old.example");
    let form = app.setup.snapcast_setup_form.as_ref().unwrap();
    assert!(!form.busy);
    assert_ne!(form.error, "");
}

/// Owns the generation guard (design D3): a completion from a superseded
/// attempt — here the user cancelled the form while validation ran — is
/// ignored, so it neither saves nor changes the state.
#[test]
fn stale_completion_is_ignored() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let generation = begin_form_setup(&mut app, "music.local");
    app.cancel_snapcast_setup();
    assert_eq!(app.snapcast_runtime.state, ServiceState::NotConfigured);

    app.apply_snapcast_setup_completion_without_network(validated(
        generation,
        ServiceState::NotConfigured,
        "music.local",
    ));

    assert_eq!(app.snapcast_runtime.state, ServiceState::NotConfigured);
    assert!(app.config.lock().unwrap().snapcast_setup.is_none());
    assert!(mbv_config::load_config().unwrap().snapcast_setup.is_none());
}

/// Owns the removal contract (spec `snapcast-service`, "The user removes
/// Snapcast"): removal asks for confirmation, and the confirmed removal
/// deletes the saved setup, drops the held state, and returns the Service to
/// Not configured.
#[test]
fn confirmed_removal_clears_only_snapcast() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let setup =
        mbv_config::save_snapcast_setup(&mbv_config::SnapcastSetup::new("music.local")).unwrap();
    app.config.lock().unwrap().snapcast_setup = Some(setup);
    app.snapcast_runtime.state = ServiceState::Ready;

    app.request_snapcast_removal();
    let action = match app.pending_overlay.as_ref() {
        Some(OverlayRequest::Confirm(modal)) => modal.on_confirm.clone(),
        _ => panic!("confirmation request missing"),
    };
    assert_eq!(action, ConfirmAction::RemoveSnapcast);

    app.apply_confirm_action(
        action,
        mbv_ui_msg::KeyEvent::new(Key::Enter, KeyModifiers::NONE),
    );

    assert_eq!(app.snapcast_runtime.state, ServiceState::NotConfigured);
    assert!(app.snapcast_runtime.sender.is_none());
    assert!(app.snapcast_runtime.snap_state.is_none());
    assert!(app.config.lock().unwrap().snapcast_setup.is_none());
    assert!(mbv_config::load_config().unwrap().snapcast_setup.is_none());
}
