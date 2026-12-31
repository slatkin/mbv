use super::*;
use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::session::service_startup::SnapcastValidatedCandidate;
use crate::app::dispatch::session::snapcast_setup_input::SnapclientValues;
use crate::app::state::service_setup::{SetupAttempt, SetupCompletion, SetupService};
use crate::forms::FormRefusal;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_ui_model::overlay::OverlayRequest;
use mbv_ui_msg::{Key, KeyModifiers};

mod preferences;
mod snapclient;
mod tls;

/// The eleven Snapcast form fields: the connection's five (host, port, CA file,
/// certificate, key), then the local Snapclient's six left at their defaults —
/// an empty override and the Pulse player with no mixer.
fn fields(host: &str, port: &str, ca: &str, cert: &str, key: &str) -> [String; 11] {
    [host, port, ca, cert, key, "", "", "", "", "pulse", ""].map(str::to_owned)
}

/// The Snapclient values a completion carries while they are not its subject:
/// the Snapclient's own defaults.
fn default_snapclient() -> SnapclientValues {
    SnapclientValues {
        host: None,
        port: None,
        player: mbv_config::Player::Pulse,
        mixer: None,
        soundcard: None,
        latency_ms: None,
    }
}

fn begin_form_setup(app: &mut App) -> SetupGeneration {
    app.snapcast_runtime.begin_setup()
}

fn validated(
    generation: SetupGeneration,
    previous_state: ServiceState,
    host: &str,
) -> SetupCompletion<SnapcastValidatedCandidate, mbv_snapcast::SnapcastError> {
    SetupCompletion {
        generation,
        previous_state,
        result: Ok(SnapcastValidatedCandidate {
            host: host.into(),
            port: mbv_config::DEFAULT_SNAPCAST_PORT,
            tls: None,
            snapclient: default_snapclient(),
        }),
    }
}

fn failed(
    generation: SetupGeneration,
    previous_state: ServiceState,
) -> SetupCompletion<SnapcastValidatedCandidate, mbv_snapcast::SnapcastError> {
    SetupCompletion {
        generation,
        previous_state,
        result: Err(mbv_snapcast::SnapcastError::ConnectFailed),
    }
}

/// A stub holding one saved setup at its first revision.
fn app_with_saved_setup() -> App {
    let app = tests::make_app_stub();
    let setup =
        mbv_config::save_snapcast_setup(&mbv_config::SnapcastSetup::new("music.local")).unwrap();
    app.config.lock().unwrap().snapcast_setup = Some(setup);
    app
}

/// Replace the local-Owner signal seam with a recorder that answers
/// `result`, and hand back the receiver of the revisions it saw.
fn record_signals(app: &mut App, result: Result<(), String>) -> std::sync::mpsc::Receiver<u64> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.snapclient_setup_signal = Box::new(move |revision| {
        tx.send(revision)
            .expect("the test holds the signal receiver");
        result.clone()
    });
    rx
}

/// Owns the setup-success contract (spec `snapcast-service`, "Setup
/// succeeds"): a validated host and port are saved in memory and on disk, the
/// Service moves to Connecting under the new worker, and the setup slot
/// records the save.
#[test]
fn successful_setup_saves_and_keeps_the_submitted_values() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let generation = begin_form_setup(&mut app);
    assert_eq!(app.snapcast_runtime.gate.state, ServiceState::Connecting);

    app.apply_snapcast_setup_completion_without_network(validated(
        generation,
        ServiceState::NotConfigured,
        "music.local",
    ));

    assert_eq!(app.snapcast_runtime.gate.state, ServiceState::Connecting);
    let status = app.setup_status(SetupService::Snapcast);
    assert_eq!(status.attempt, SetupAttempt::Idle);
    assert_eq!(status.saved, 1);
    assert_eq!(status.refusal, None);
    let in_memory = app.config.lock().unwrap().snapcast_setup.clone().unwrap();
    assert_eq!(in_memory.host, "music.local");
    assert_eq!(in_memory.port, mbv_config::DEFAULT_SNAPCAST_PORT);
    let persisted = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(persisted.host, "music.local");
    assert_eq!(persisted.port, mbv_config::DEFAULT_SNAPCAST_PORT);
}

/// Owns the setup-failure contract (spec `snapcast-service`, "Setup fails on
/// an unreachable host"): the previous state is restored, the previous setup
/// is unchanged in memory and on disk, and the warning toast reports it.
#[test]
fn failed_setup_keeps_the_old_one() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let old = mbv_config::SnapcastSetup::new("old.example");
    let old = mbv_config::save_snapcast_setup(&old).unwrap();
    app.config.lock().unwrap().snapcast_setup = Some(old.clone());
    app.snapcast_runtime.gate.state = ServiceState::Ready;

    let generation = begin_form_setup(&mut app);
    assert_eq!(app.snapcast_runtime.gate.state, ServiceState::Connecting);
    app.apply_snapcast_setup_completion_without_network(failed(generation, ServiceState::Ready));

    assert_eq!(app.snapcast_runtime.gate.state, ServiceState::Ready);
    assert_eq!(app.config.lock().unwrap().snapcast_setup, Some(old));
    let persisted = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(persisted.host, "old.example");
    assert_eq!(
        app.setup_status(SetupService::Snapcast).attempt,
        SetupAttempt::Idle
    );
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Warning);
    assert!(!app.newest_toast_text().is_empty(), "the toast reports it");
}

/// Owns the durable-save-failure contract (design D3): a validated setup
/// whose save fails changes nothing in memory and leaves the running worker
/// reporting, under the generation the failed attempt left behind.
#[test]
fn failed_setup_save_keeps_the_running_worker() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let (sender, _outbound) = mbv_snapcast::SnapcastSender::test_channel();
    app.snapcast_runtime.sender = Some(sender);
    app.snapcast_runtime.gate.state = ServiceState::Ready;
    let tag = app.snapcast_runtime.record_worker_start();

    let generation = begin_form_setup(&mut app);
    // The durable save refuses an empty host, so the completion's save fails
    // after the validation succeeded.
    app.apply_snapcast_setup_completion_without_network(validated(
        generation,
        ServiceState::Ready,
        "  ",
    ));

    assert_eq!(app.snapcast_runtime.gate.state, ServiceState::Ready);
    assert!(app.snapcast_runtime.worker_events_current(tag));
    let saved = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(saved.host, "music.local");
    assert_eq!(
        app.setup_status(SetupService::Snapcast).attempt,
        SetupAttempt::Idle
    );
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Warning);
    assert!(
        !app.newest_toast_text().is_empty(),
        "the toast reports the durable failure"
    );
}

/// Owns row 7.1's one-write contract of change
/// `unify-service-setup-lifecycle` (design D10, spec `snapcast-snapclient` "A
/// successful Save writes the connection and the Snapclient fields"): a Save of
/// a host and a mixer writes both in one durable save under the configuration
/// lock, keeps the saved record's Play here preference, raises the revision
/// once, and signals the local Owner once.
#[test]
fn one_save_writes_the_connection_and_the_snapclient_values() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    // Play here is no field of the form, so the record the Save replaces holds
    // it.
    mbv_config::update_snapcast_setup(|committed| {
        let mut next = committed.expect("a committed record");
        next.play_here = true;
        Some(next)
    })
    .unwrap();
    let generation = begin_form_setup(&mut app);
    let signals = record_signals(&mut app, Ok(()));

    app.apply_snapcast_setup_completion_without_network(SetupCompletion {
        generation,
        previous_state: ServiceState::NotConfigured,
        result: Ok(SnapcastValidatedCandidate {
            host: "new.example".into(),
            port: mbv_config::DEFAULT_SNAPCAST_PORT,
            tls: None,
            snapclient: SnapclientValues {
                host: Some("hall.local".into()),
                port: None,
                player: mbv_config::Player::Pulse,
                mixer: Some(mbv_config::Mixer::Hardware),
                soundcard: None,
                latency_ms: None,
            },
        }),
    });

    let persisted = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(persisted.host, "new.example");
    assert_eq!(persisted.snapclient_host.as_deref(), Some("hall.local"));
    assert_eq!(
        persisted.snapclient_mixer,
        Some(mbv_config::Mixer::Hardware)
    );
    assert!(
        persisted.play_here,
        "the Save keeps the record's Play here preference"
    );
    assert_eq!(
        persisted.revision, 3,
        "one durable save raised the revision once"
    );
    assert_eq!(signals.try_recv(), Ok(3));
    assert_eq!(
        signals.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty)
    );
}

/// Owns the generation guard (design D3): a completion from a superseded
/// attempt — here the user cancelled the form while validation ran — is
/// ignored, so it neither saves nor changes the state.
#[test]
fn stale_completion_is_ignored() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let generation = begin_form_setup(&mut app);
    // A second attempt moves the generation on, so the first attempt's
    // completion belongs to a setup the runtime no longer runs.
    app.snapcast_runtime.begin_setup();

    app.apply_snapcast_setup_completion_without_network(validated(
        generation,
        ServiceState::NotConfigured,
        "music.local",
    ));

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
    app.snapcast_runtime.gate.state = ServiceState::Ready;

    let signals = record_signals(&mut app, Ok(()));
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

    assert_eq!(app.snapcast_runtime.gate.state, ServiceState::NotConfigured);
    assert!(app.snapcast_runtime.sender.is_none());
    assert!(app.snapcast_runtime.snap_state.is_none());
    assert!(app.config.lock().unwrap().snapcast_setup.is_none());
    assert!(mbv_config::load_config().unwrap().snapcast_setup.is_none());
    // The removal writes no new revision, so the local Owner is signalled
    // with the last one the removed record held.
    assert_eq!(signals.try_recv(), Ok(1));
}

/// Owns the re-submit rollback contract (PR 1091 review, 2026-12-03): a
/// submit captures the Service state as of that submit, so a failed
/// re-submit restores the state the runtime was in at the submit.
#[test]
fn a_failed_resubmit_rolls_back_to_the_state_at_the_submit() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    app.snapcast_runtime.gate.state = ServiceState::Ready;
    app.snapcast_setup_validation = Box::new(move |_request| {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Err(mbv_snapcast::SnapcastError::ConnectFailed))
            .expect("the test holds the completion receiver");
        rx
    });

    app.submit_snapcast_setup(&fields(
        "music.local",
        &mbv_config::DEFAULT_SNAPCAST_PORT.to_string(),
        "",
        "",
        "",
    ));

    app.drain_startup_workers();
    assert_eq!(app.snapcast_runtime.gate.state, ServiceState::Ready);
}

/// Owns the row 2.2 contract of change `unify-service-setup-lifecycle` (design
/// D5): a Save that runs puts the setup slot in `Saving` and flashes its
/// progress text.
#[test]
fn a_running_save_reports_its_progress_text() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();

    app.submit_snapcast_setup(&fields(
        "music.local",
        &mbv_config::DEFAULT_SNAPCAST_PORT.to_string(),
        "",
        "",
        "",
    ));

    let status = app.setup_status(SetupService::Snapcast);
    assert_eq!(status.attempt, SetupAttempt::Saving, "the Save runs");
    assert_eq!(
        app.newest_toast_text(),
        "Validating Snapcast setup…",
        "the attempt's progress toast was raised"
    );
}

/// Owns the same row's failure half: a failed Test raises its one toast at the
/// warning severity and leaves no attempt or refusal in the setup slot
/// (design D5).
#[test]
fn a_failed_test_raises_a_toast_and_leaves_no_result() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.snapcast_setup_test = Box::new(|_input| {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Err(mbv_snapcast::SnapcastError::ConnectFailed.to_string()))
            .expect("the test holds the completion receiver");
        rx
    });

    app.test_snapcast_setup(&fields("new.example", "1780", "", "", ""));
    app.drain_startup_workers();

    let status = app.setup_status(SetupService::Snapcast);
    assert_eq!(
        status.attempt,
        SetupAttempt::Idle,
        "the Test left no attempt armed"
    );
    assert_eq!(status.refusal, None, "the Test left no refusal");
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Warning);
    assert_eq!(
        app.newest_toast_text(),
        "could not connect to the Snapserver"
    );
}

/// Owns the setup form's port-range contract (PR 1091 review, 2026-12-03):
/// a port of 0 is rejected with the 1-65535 message — `0` parses as a u16
/// but is not a valid port. The refusal names the port field and carries the
/// message (change `per-source-settings-pages`, design D11), so the page
/// paints it under that field and not as the form-wide error.
#[test]
fn a_zero_port_is_rejected() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();

    app.submit_snapcast_setup(&fields("music.local", "0", "", "", ""));

    let status = app.setup_status(SetupService::Snapcast);
    assert_eq!(
        status.refusal,
        Some(FormRefusal::at(
            "snapcastPort",
            "Port must be a number between 1 and 65535"
        ))
    );
    assert_eq!(status.attempt, SetupAttempt::Idle, "no attempt armed");
}

/// Owns the Test contract (the Service page's Test button): a Test checks the
/// typed host and port against the Snapserver without writing the committed
/// record in memory or on disk, without moving the runtime, and without
/// signalling the local Owner; its answer is the one toast it raises (change
/// `unify-service-setup-lifecycle`, design D5).
#[test]
fn a_setup_test_writes_nothing_but_the_form() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    app.snapcast_runtime.gate.state = ServiceState::Ready;
    let signals = record_signals(&mut app, Ok(()));
    let (typed_tx, typed_rx) = std::sync::mpsc::channel();
    app.snapcast_setup_test = Box::new(move |input| {
        typed_tx
            .send((input.host, input.port))
            .expect("the test holds the typed-pair receiver");
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Ok(()))
            .expect("the test holds the completion receiver");
        rx
    });
    let committed = app.config.lock().unwrap().snapcast_setup.clone();

    app.test_snapcast_setup(&fields("new.example", "1780", "", "", ""));
    app.drain_startup_workers();

    assert_eq!(
        app.config.lock().unwrap().snapcast_setup,
        committed,
        "the committed record is untouched"
    );
    assert_eq!(
        mbv_config::load_config()
            .unwrap()
            .snapcast_setup
            .as_ref()
            .map(|s| s.host.as_str()),
        Some("music.local"),
        "the record on disk is untouched"
    );
    assert_eq!(app.snapcast_runtime.gate.state, ServiceState::Ready);
    assert_eq!(
        signals.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty),
        "the local Owner hears nothing"
    );
    assert_eq!(
        typed_rx.try_recv(),
        Ok(("new.example".to_owned(), 1780)),
        "the Test ran with the typed values"
    );
    let status = app.setup_status(SetupService::Snapcast);
    assert_eq!(status.attempt, SetupAttempt::Idle);
    assert_eq!(app.newest_toast_text(), "Snapcast setup checks out");
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Success);
}

/// Owns the PR 1091 review finding 3 contract (2026-12-03): a failed Save
/// does not swallow later Test reports. A Test completion that lands after the
/// failed Save is applied and its success toast replaces the failure toast.
#[test]
fn failed_save_does_not_swallow_later_test_reports() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let generation = begin_form_setup(&mut app);
    app.apply_snapcast_setup_completion_without_network(failed(
        generation,
        ServiceState::NotConfigured,
    ));
    assert_eq!(
        app.setup_status(SetupService::Snapcast).attempt,
        SetupAttempt::Idle
    );
    assert_eq!(
        app.newest_toast_severity(),
        ToastSeverity::Warning,
        "the failure raised its toast"
    );

    app.snapcast_setup_test = Box::new(|_input| {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Ok(()))
            .expect("the test holds the completion receiver");
        rx
    });
    app.test_snapcast_setup(&fields("new.example", "1780", "", "", ""));
    app.drain_startup_workers();

    assert_eq!(
        app.setup_status(SetupService::Snapcast).attempt,
        SetupAttempt::Idle
    );
    assert_eq!(app.newest_toast_text(), "Snapcast setup checks out");
    assert_eq!(
        app.newest_toast_severity(),
        ToastSeverity::Success,
        "the Test's success replaced the failure's toast"
    );
}

/// Owns the re-adoption catch-up (add-snapcast-service): re-adopting a
/// still-running worker after a failed or cancelled setup re-arms its events
/// and queues one `Server.GetStatus` through the held sender, so a `Ready` or
/// `Lost` the attempt dropped is replaced by the status answer instead of
/// leaving the held state stale.
#[test]
fn readopting_a_worker_queues_a_status_request() {
    let mut app = tests::make_app_stub();
    let (sender, outbound) = mbv_snapcast::SnapcastSender::test_channel();
    app.snapcast_runtime.sender = Some(sender);
    let tag = app.snapcast_runtime.record_worker_start();
    assert!(app.snapcast_runtime.pending.is_empty());

    app.snapcast_runtime.readopt_worker();

    assert!(app.snapcast_runtime.worker_events_current(tag));
    assert_eq!(app.snapcast_runtime.pending.len(), 1);
    assert!(
        app.snapcast_runtime
            .pending
            .values()
            .all(|pending| pending.method == "Server.GetStatus")
    );
    let queued = outbound.try_recv().expect("the request went out");
    let frame: serde_json::Value =
        serde_json::from_str(queued.frame_text().expect("frame")).unwrap();
    assert_eq!(frame["method"], "Server.GetStatus");
}

/// Owns the re-adoption's dropped-`Lost` contract (PR 1091 review,
/// 2026-12-03): a `Lost` that arrived while a re-setup attempt ran dropped
/// with the attempt's generation, so every request in flight when the attempt
/// began can never be answered. Re-adoption forgets them, as a connection loss
/// does — the queued `Server.GetStatus` is the only answer still awaited, and
/// no coalescing slot stays latched behind a request that ended — so a slider
/// keeps sending instead of stopping until some later loss.
#[test]
fn readopting_a_worker_forgets_the_attempts_unanswered_requests() {
    let mut app = tests::make_app_stub();
    let (sender, _outbound) = mbv_snapcast::SnapcastSender::test_channel();
    app.snapcast_runtime.sender = Some(sender);
    app.snapcast_runtime.record_worker_start();
    // What the attempt left in flight: one volume request and the slider slot
    // that waits on its answer.
    let volume = app.snapcast_runtime.rpc.client_set_volume("c1", false, 40);
    let volume_id = volume.id();
    app.snapcast_runtime
        .pending
        .insert(volume_id, mbv_snapcast::PendingRequest::of(&volume));
    let key = ("c1".to_string(), "volume");
    assert_eq!(
        app.snapcast_runtime.sliders.submit(key.clone(), 40),
        Some(40)
    );
    app.snapcast_runtime.begin_setup();

    app.snapcast_runtime.readopt_worker();

    assert!(
        !app.snapcast_runtime.pending.contains_key(&volume_id),
        "the attempt's request is no longer awaited"
    );
    assert!(
        app.snapcast_runtime
            .pending
            .values()
            .all(|pending| pending.method == "Server.GetStatus"),
        "only the catch-up is still awaited"
    );
    assert_eq!(
        app.snapcast_runtime.sliders.effective(&key),
        None,
        "no coalescing slot stays latched"
    );
}
