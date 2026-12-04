use super::*;
use crate::app::config::TestStateDirGuard;
use crate::app::dispatch::session::service_startup::{
    SnapcastSetupCompletion, SnapcastSetupTestCompletion, SnapcastValidatedCandidate,
};
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_snapcast::{SnapState, SnapcastEvent};
use mbv_ui_model::overlay::OverlayRequest;
use mbv_ui_msg::{Key, KeyModifiers};

fn begin_form_setup(app: &mut App, host: &str) -> SetupGeneration {
    app.fill_snapcast_setup_form(host.into(), mbv_config::DEFAULT_SNAPCAST_PORT.to_string());
    let generation = app.snapcast_runtime.begin_setup();
    let form = app.setup.snapcast_setup_form.as_mut().unwrap();
    form.generation = Some(generation);
    form.busy = true;
    generation
}

/// The worker's completed handshake: an empty server is enough for the event
/// to move the Service to Ready.
fn ready_event() -> SnapcastEvent {
    SnapcastEvent::Ready(SnapState {
        server: serde_json::from_value(serde_json::json!({ "groups": [], "streams": [] }))
            .expect("an empty server fits"),
    })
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
/// Service moves to Connecting under the new worker, and the form keeps the
/// values it submitted — a successful validation only starts the connection
/// (live-test defect 2026-12-02: the form cleared and demoted the entered
/// values to the saved row above it).
#[test]
fn successful_setup_saves_and_keeps_the_submitted_values() {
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
    let draft = app.snapcast_setup_draft().expect("the form stays open");
    assert_eq!(
        draft.fields,
        [
            "music.local".to_owned(),
            mbv_config::DEFAULT_SNAPCAST_PORT.to_string()
        ]
    );
    assert!(!draft.busy);
    assert_eq!(draft.error, "");
    let in_memory = app.config.lock().unwrap().snapcast_setup.clone().unwrap();
    assert_eq!(in_memory.host, "music.local");
    assert_eq!(in_memory.port, mbv_config::DEFAULT_SNAPCAST_PORT);
    let persisted = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(persisted.host, "music.local");
    assert_eq!(persisted.port, mbv_config::DEFAULT_SNAPCAST_PORT);
}

/// Owns the form-closing contract (live-test requirement 2026-12-02): the form
/// a saved setup keeps open closes when the worker's handshake lands — the
/// setup is complete — and the values stay in its fields until then.
#[test]
fn the_submitted_form_closes_once_the_service_reports_ready() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let generation = begin_form_setup(&mut app, "music.local");
    app.apply_snapcast_setup_completion_without_network(validated(
        generation,
        ServiceState::NotConfigured,
        "music.local",
    ));
    assert!(app.snapcast_setup_form_present());

    let tag = app.snapcast_runtime.record_worker_start();
    app.snapcast_runtime
        .event_tx
        .send((tag, ready_event()))
        .expect("the test holds the event receiver");
    assert!(app.drain_snapcast_events());

    assert_eq!(app.snapcast_runtime.state, ServiceState::Ready);
    assert!(!app.snapcast_setup_form_present());
}

/// Owns the cancel contract of a saved setup's form (the Sources pane's
/// always-visible forms, PR 1091 review 2026-12-03): cancel reverts the typed
/// fields to the committed values, keeps the form mounted, and does not roll
/// the Service back — the saved setup owns the connection by then.
#[test]
fn cancelling_a_saved_setups_form_reverts_its_fields_and_keeps_the_service() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let generation = begin_form_setup(&mut app, "music.local");
    app.apply_snapcast_setup_completion_without_network(validated(
        generation,
        ServiceState::NotConfigured,
        "music.local",
    ));
    // A typed value the user did not save.
    app.fill_snapcast_setup_form("new.example".into(), "1780".into());

    app.cancel_snapcast_setup();

    let draft = app.snapcast_setup_draft().expect("the form stays mounted");
    assert_eq!(
        draft.fields,
        ["music.local".to_owned(), "1780".to_owned()],
        "the fields carry the committed setup"
    );
    assert!(!draft.busy);
    assert_eq!(draft.error, "");
    assert_eq!(app.snapcast_runtime.state, ServiceState::Connecting);
    assert!(app.config.lock().unwrap().snapcast_setup.is_some());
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

/// Owns the durable-save-failure contract (design D3): a validated setup
/// whose save fails changes nothing in memory and leaves the running worker
/// reporting, under the generation the failed attempt left behind.
#[test]
fn failed_setup_save_keeps_the_running_worker() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let (sender, _outbound) = mbv_snapcast::SnapcastSender::test_channel();
    app.snapcast_runtime.sender = Some(sender);
    app.snapcast_runtime.state = ServiceState::Ready;
    let tag = app.snapcast_runtime.record_worker_start();

    let generation = begin_form_setup(&mut app, "new.example");
    // The durable save refuses an empty host, so the completion's save fails
    // after the validation succeeded.
    app.apply_snapcast_setup_completion_without_network(validated(
        generation,
        ServiceState::Ready,
        "  ",
    ));

    assert_eq!(app.snapcast_runtime.state, ServiceState::Ready);
    assert!(app.snapcast_runtime.worker_events_current(tag));
    let saved = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(saved.host, "music.local");
    let form = app.setup.snapcast_setup_form.as_ref().unwrap();
    assert!(!form.busy);
    assert_ne!(form.error, "");
}

/// Owns the local-option carry-over contract (change `snapclient-local-options`,
/// design D8, review finding F1): replacing the server rebuilds the record but
/// keeps the per-machine snapclient options, so a new host/port never resets
/// them. Without the carry-over a server replacement silently drops the three
/// options the user set.
#[test]
fn a_replacement_save_preserves_the_local_snapclient_options() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    mbv_config::update_snapcast_setup(|committed| {
        let mut next = committed.expect("a committed record");
        next.snapclient_mixer = Some(mbv_config::Mixer::Hardware);
        next.snapclient_soundcard = Some("alsa_output.pci-0000_00_1f.3".into());
        next.snapclient_latency_ms = Some(200);
        Some(next)
    })
    .unwrap();
    let generation = begin_form_setup(&mut app, "new.example");

    app.apply_snapcast_setup_completion_without_network(validated(
        generation,
        ServiceState::NotConfigured,
        "new.example",
    ));

    let persisted = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(persisted.host, "new.example");
    assert_eq!(
        persisted.snapclient_mixer,
        Some(mbv_config::Mixer::Hardware)
    );
    assert_eq!(
        persisted.snapclient_soundcard.as_deref(),
        Some("alsa_output.pci-0000_00_1f.3")
    );
    assert_eq!(persisted.snapclient_latency_ms, Some(200));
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

    assert_eq!(app.snapcast_runtime.state, ServiceState::NotConfigured);
    assert!(app.snapcast_runtime.sender.is_none());
    assert!(app.snapcast_runtime.snap_state.is_none());
    assert!(app.config.lock().unwrap().snapcast_setup.is_none());
    assert!(mbv_config::load_config().unwrap().snapcast_setup.is_none());
    // The removal writes no new revision, so the local Owner is signalled
    // with the last one the removed record held.
    assert_eq!(signals.try_recv(), Ok(1));
}

/// Settle a staged Snapcast preference: inject the deadline the typing left
/// behind and run the periodic maintenance tick that applies it. No sleep.
fn settle_snapcast_preference(app: &mut App) {
    app.pending_snapcast_preference_at = Some(std::time::Instant::now());
    app.run_periodic_maintenance();
}

/// Owns the preference-save contract (design D12): a preference change
/// saves through the durable boundary once the typing settles, raises the
/// setup's revision, and signals the local Owner with the persisted revision
/// so it rereads the setup.
#[test]
fn preference_save_signals_the_raised_revision() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let signals = record_signals(&mut app, Ok(()));

    app.snapcast_set_play_here(true);
    assert_eq!(
        signals.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty),
    );
    settle_snapcast_preference(&mut app);

    assert_eq!(signals.try_recv(), Ok(2));
    let saved = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert!(saved.play_here);
    assert_eq!(saved.revision, 2);
}

/// Owns the save's committed-record start (add-snapcast-service): the save
/// starts from the record on disk, not the Client's cached copy, so a
/// preference the user did not touch keeps the file's value and a play-here
/// flip the Tray made is never reverted.
#[test]
fn a_preference_save_keeps_the_committed_fields_the_user_did_not_touch() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let _signals = record_signals(&mut app, Ok(()));
    // The Tray flipped play-here after this Client loaded its copy: the file
    // is current, the cache is stale.
    let mut committed = app.config.lock().unwrap().snapcast_setup.clone().unwrap();
    committed.play_here = true;
    mbv_config::save_snapcast_setup(&committed).unwrap();
    let stale = app.config.lock().unwrap().snapcast_setup.clone().unwrap();
    app.config.lock().unwrap().snapcast_setup = Some(stale);

    app.snapcast_set_snapclient_host("  hall.local  ");
    settle_snapcast_preference(&mut app);

    let saved = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert!(saved.play_here, "the Tray's flip survives");
    assert_eq!(saved.snapclient_host.as_deref(), Some("hall.local"));
}

/// Owns the play-here refresh contract: a play-here flip the Tray daemon
/// wrote to disk in its own process — no channel carries it — is reflected
/// in the Snapcast read once the cache refreshes, so the surface's `p` key
/// sends the flip's complement instead of the stale value's.
#[test]
fn a_play_here_flip_on_disk_is_reflected_after_refresh() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    assert!(!app.snapcast_service_read().play_here);

    // The Tray flips play-here on disk in its own process.
    mbv_config::update_snapcast_setup(|committed| {
        let mut next = committed.expect("a committed record");
        next.play_here = true;
        Some(next)
    })
    .unwrap();

    app.snapcast_refresh_play_here();

    assert!(app.snapcast_service_read().play_here);
}

/// Owns the read's projection of the local Snapclient options (change
/// `snapclient-local-options` task 4.3): the committed record's mixer,
/// soundcard, and latency appear in the read, a typed value paints over them
/// before the save lands, and the settled save leaves the same values.
#[test]
fn the_service_read_projects_the_local_options() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let _signals = record_signals(&mut app, Ok(()));
    {
        let mut config = app.config.lock().unwrap();
        let setup = config.snapcast_setup.as_mut().expect("a saved setup");
        setup.snapclient_mixer = Some(mbv_config::Mixer::Software);
        setup.snapclient_soundcard = Some("alsa_output.built_in".into());
        setup.snapclient_latency_ms = Some(100);
    };

    let committed = app.snapcast_service_read();
    assert_eq!(
        committed.snapclient_mixer,
        Some(mbv_config::Mixer::Software)
    );
    assert_eq!(
        committed.snapclient_soundcard.as_deref(),
        Some("alsa_output.built_in")
    );
    assert_eq!(committed.snapclient_latency_ms, Some(100));

    app.snapcast_set_snapclient_mixer(Some(mbv_config::Mixer::Hardware));
    app.snapcast_set_snapclient_soundcard("alsa_output.hdmi");
    app.snapcast_set_snapclient_latency_ms(Some(150));

    let typed = app.snapcast_service_read();
    assert_eq!(typed.snapclient_mixer, Some(mbv_config::Mixer::Hardware));
    assert_eq!(
        typed.snapclient_soundcard.as_deref(),
        Some("alsa_output.hdmi")
    );
    assert_eq!(typed.snapclient_latency_ms, Some(150));

    settle_snapcast_preference(&mut app);

    assert_eq!(
        app.snapcast_service_read(),
        typed,
        "the settled save carries the typed values"
    );
}

/// Owns the read's clearing projection (change `snapclient-local-options`
/// task 4.3): a typed clear paints all three options as absent at once,
/// without waiting for the durable save.
#[test]
fn the_service_read_drops_a_cleared_local_option() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let _signals = record_signals(&mut app, Ok(()));
    {
        let mut config = app.config.lock().unwrap();
        let setup = config.snapcast_setup.as_mut().expect("a saved setup");
        setup.snapclient_mixer = Some(mbv_config::Mixer::Hardware);
        setup.snapclient_soundcard = Some("alsa_output.built_in".into());
        setup.snapclient_latency_ms = Some(100);
    };

    app.snapcast_set_snapclient_mixer(None);
    app.snapcast_set_snapclient_soundcard("   ");
    app.snapcast_set_snapclient_latency_ms(None);

    let read = app.snapcast_service_read();
    assert_eq!(read.snapclient_mixer, None);
    assert_eq!(read.snapclient_soundcard, None);
    assert_eq!(read.snapclient_latency_ms, None);
}

/// Owns the settle contract (add-snapcast-service): a burst of keystrokes
/// saves once and signals the local Owner once, after the typing settles.
#[test]
fn a_keystroke_burst_saves_once_and_signals_once() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let signals = record_signals(&mut app, Ok(()));

    app.snapcast_set_snapclient_host("m");
    app.snapcast_set_snapclient_host("mu");
    app.snapcast_set_snapclient_host("music.local");
    settle_snapcast_preference(&mut app);

    assert_eq!(signals.try_recv(), Ok(2));
    assert_eq!(
        signals.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty)
    );
    let saved = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(saved.snapclient_host.as_deref(), Some("music.local"));
    assert_eq!(saved.revision, 2, "one save raised the revision once");
}

/// Owns the latency save contract (change `snapclient-local-options`, spec
/// "Typing a latency value saves and signals"): the typed latency settles
/// into exactly that field, persists `snapclient_latency_ms`, and signals the
/// local Owner, leaving every option the user did not touch absent.
#[test]
fn a_latency_change_alone_saves_only_that_field() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let signals = record_signals(&mut app, Ok(()));

    app.snapcast_set_snapclient_latency_ms(Some(150));
    settle_snapcast_preference(&mut app);

    assert_eq!(signals.try_recv(), Ok(2));
    let saved = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(saved.snapclient_latency_ms, Some(150));
    assert_eq!(saved.snapclient_mixer, None);
    assert_eq!(saved.snapclient_soundcard, None);
    assert_eq!(saved.snapclient_host, None);
    assert_eq!(saved.snapclient_port, None);
    assert!(!saved.play_here);
}

/// Owns the soundcard-clearing contract (spec "Soundcard is cleared"): a
/// field holding only whitespace clears the option instead of persisting a
/// blank device name, matching the config layer's non-empty contract.
#[test]
fn a_blank_soundcard_field_clears_the_option() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let _signals = record_signals(&mut app, Ok(()));
    mbv_config::update_snapcast_setup(|committed| {
        let mut next = committed.expect("a committed record");
        next.snapclient_soundcard = Some("alsa_output.pci-0000_00_1f.3".into());
        Some(next)
    })
    .unwrap();

    app.snapcast_set_snapclient_soundcard("   ");
    settle_snapcast_preference(&mut app);

    let saved = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(saved.snapclient_soundcard, None);
}

/// Owns the removed-record contract (add-snapcast-service): a committed
/// record removed elsewhere drops the typed preference and refreshes memory
/// instead of resurrecting the setup, and the record's absence is the honest
/// runtime state too: the worker stops and the Service returns to Not
/// configured, as a confirmed removal leaves it (PR 1091 review,
/// 2026-12-03).
#[test]
fn a_removed_committed_record_drops_the_pending_preference() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let (sender, _outbound) = mbv_snapcast::SnapcastSender::test_channel();
    app.snapcast_runtime.sender = Some(sender);
    app.snapcast_runtime.state = ServiceState::Ready;
    let signals = record_signals(&mut app, Ok(()));

    app.snapcast_set_snapclient_host("hall.local");
    mbv_config::remove_snapcast_setup().unwrap();
    settle_snapcast_preference(&mut app);

    assert!(app.config.lock().unwrap().snapcast_setup.is_none());
    assert!(mbv_config::load_config().unwrap().snapcast_setup.is_none());
    assert_eq!(app.snapcast_runtime.state, ServiceState::NotConfigured);
    assert!(app.snapcast_runtime.sender.is_none());
    assert!(app.snapcast_runtime.snap_state.is_none());
    assert_eq!(
        signals.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty)
    );
}

/// Owns the rejected-signal contract (design D12): a local Owner that cannot
/// apply the setup answers with its reason, which flashes as a warning toast;
/// the save itself still lands.
#[test]
fn rejected_signal_flashes_the_reason_as_a_warning() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let _signals = record_signals(
        &mut app,
        Err("the running mbv does not host a Snapclient; restart it".into()),
    );

    app.snapcast_set_snapclient_host("  hall.local  ");
    settle_snapcast_preference(&mut app);

    assert_eq!(
        app.newest_toast_text(),
        "the running mbv does not host a Snapclient; restart it"
    );
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Warning);
    let saved = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(saved.snapclient_host.as_deref(), Some("hall.local"));
}

/// Owns the local-owner target of the signal (design D12): the seam reaches
/// the local control socket whatever Player owner is attached, so a save
/// while a Direct remote owner is attached still signals the local Owner.
#[test]
fn save_with_a_remote_owner_attached_still_signals_the_local_owner() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    app.direct_remote_connected = true;
    let signals = record_signals(&mut app, Ok(()));

    app.snapcast_set_snapclient_port(Some(1705));
    settle_snapcast_preference(&mut app);

    assert_eq!(signals.try_recv(), Ok(2));
}

/// Owns the re-submit rollback contract (PR 1091 review, 2026-12-03): a
/// submit captures the Service state as of that submit, so a failed
/// re-submit of the form a saved setup keeps open restores the state the
/// runtime was in at the submit — not the state the form opened from, which
/// would park a saved, connected setup behind a Not-configured state no
/// intent acts on.
#[test]
fn a_failed_resubmit_rolls_back_to_the_state_at_the_submit() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    // The form a saved setup keeps open: opened while the Service was Not
    // configured, the save succeeded, and the worker's handshake landed.
    app.fill_snapcast_setup_form(
        "music.local".into(),
        mbv_config::DEFAULT_SNAPCAST_PORT.to_string(),
    );
    app.snapcast_runtime.state = ServiceState::Ready;
    let (states_tx, states_rx) = std::sync::mpsc::channel();
    app.snapcast_setup_validation = Box::new(move |_host, _port, generation, previous_state| {
        states_tx
            .send(previous_state)
            .expect("the test holds the state receiver");
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(SnapcastSetupCompletion {
            generation,
            previous_state,
            result: Err(mbv_snapcast::SnapcastError::ConnectFailed),
        })
        .expect("the test holds the completion receiver");
        rx
    });

    app.submit_snapcast_setup();

    // The submit captured the state at the submit, not the form-open Not
    // configured state.
    assert_eq!(states_rx.try_recv(), Ok(ServiceState::Ready));
    app.drain_startup_workers();
    assert_eq!(app.snapcast_runtime.state, ServiceState::Ready);
}

/// Owns the setup form's port-range contract (PR 1091 review, 2026-12-03):
/// a port of 0 is rejected with the 1-65535 message — `0` parses as a u16
/// but is not a valid port.
#[test]
fn a_zero_port_is_rejected() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.fill_snapcast_setup_form("music.local".into(), "0".into());

    app.submit_snapcast_setup();

    let draft = app.snapcast_setup_draft().expect("the form stays open");
    assert_eq!(draft.error, "Port must be a number between 1 and 65535");
    assert_eq!(draft.focus, 1);
    assert!(!draft.busy);
    assert!(app.setup.snapcast_setup_rx.is_none(), "no attempt armed");
}

/// Owns the Test contract (the Sources pane's Test button): a Test checks the
/// typed host and port against the Snapserver without writing the committed
/// record in memory or on disk, without moving the runtime, and without
/// signalling the local Owner; its answer lands in the form's success line.
#[test]
fn a_setup_test_writes_nothing_but_the_form() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    app.snapcast_runtime.state = ServiceState::Ready;
    let signals = record_signals(&mut app, Ok(()));
    let (typed_tx, typed_rx) = std::sync::mpsc::channel();
    app.snapcast_setup_test = Box::new(move |host, port| {
        typed_tx
            .send((host, port))
            .expect("the test holds the typed-pair receiver");
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(
            crate::app::dispatch::session::service_startup::SnapcastSetupTestCompletion {
                result: Ok(()),
            },
        )
        .expect("the test holds the completion receiver");
        rx
    });
    let committed = app.config.lock().unwrap().snapcast_setup.clone();
    // The Services section shows, so its always-visible forms are mounted.
    app.ensure_services_setup_forms();

    app.test_snapcast_setup("new.example", "1780");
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
    assert_eq!(app.snapcast_runtime.state, ServiceState::Ready);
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
    let draft = app.snapcast_setup_draft().expect("the form stays");
    assert_eq!(draft.error, "");
    assert_eq!(draft.success, "Snapcast setup checks out");
}

/// Owns the PR 1091 review finding 3 contract (2026-12-03): a failed Save
/// does not swallow later Test reports. The failure clears the form's busy
/// flag while its generation stays armed, and the armed-window guard reads
/// the busy flag alone — so a Test completion that lands after the failed
/// Save is applied: the busy flag clears and the success line reports.
#[test]
fn failed_save_does_not_swallow_later_test_reports() {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    let generation = begin_form_setup(&mut app, "new.example");
    app.apply_snapcast_setup_completion_without_network(failed(
        generation,
        ServiceState::NotConfigured,
    ));
    let form = app.setup.snapcast_setup_form.as_ref().unwrap();
    assert!(!form.busy, "the failed Save cleared the busy flag");
    assert!(
        form.generation.is_some(),
        "the failed Save left the generation armed"
    );
    assert_ne!(form.error, "", "the failure reported its error");

    app.snapcast_setup_test = Box::new(|_host, _port| {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(SnapcastSetupTestCompletion { result: Ok(()) })
            .expect("the test holds the completion receiver");
        rx
    });
    app.test_snapcast_setup("new.example", "1780");
    app.drain_startup_workers();

    let draft = app.snapcast_setup_draft().expect("the form stays");
    assert!(!draft.busy, "the Test completion cleared the busy flag");
    assert_eq!(draft.success, "Snapcast setup checks out");
    assert_eq!(draft.error, "", "the success line replaced the error");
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
