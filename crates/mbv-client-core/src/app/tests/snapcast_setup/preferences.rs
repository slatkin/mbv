use super::*;

/// Owns the at-once contract (change `unify-service-setup-lifecycle`, design
/// D10, spec `snapcast-snapclient` "The Play here preference saves at once"): it
/// is no field of the Snapcast setup form, so a flip is one durable save under
/// the configuration lock that raises the setup's revision and one Owner signal
/// with the persisted revision.
#[test]
fn play_here_saves_at_once_and_signals_once() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let signals = record_signals(&mut app, Ok(()));

    app.snapcast_set_play_here(true);

    let saved = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert!(saved.play_here, "the flip needs no settle to land");
    assert_eq!(saved.revision, 2, "one save raised the revision once");
    assert_eq!(signals.try_recv(), Ok(2));
    assert_eq!(
        signals.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty)
    );
}

/// Owns the save's committed-record start (add-snapcast-service): the save
/// starts from the record on disk, not the Client's cached copy, so a value the
/// user did not touch keeps the file's value.
#[test]
fn a_play_here_save_keeps_the_committed_fields_the_user_did_not_touch() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let _signals = record_signals(&mut app, Ok(()));
    // The record on disk names a Snapclient host the Client's copy never saw.
    mbv_config::update_snapcast_setup(|committed| {
        let mut next = committed.expect("a committed record");
        next.snapclient_host = Some("hall.local".into());
        Some(next)
    })
    .unwrap();

    app.snapcast_set_play_here(true);

    let saved = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert!(saved.play_here);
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

/// Owns the removed-record contract (add-snapcast-service): a committed
/// record removed elsewhere is not resurrected by the Play here save, and the
/// record's absence is the honest runtime state too: the worker stops and the
/// Service returns to Not configured, as a confirmed removal leaves it (PR 1091
/// review, 2026-12-03).
#[test]
fn a_removed_committed_record_is_not_resurrected() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let (sender, _outbound) = mbv_snapcast::SnapcastSender::test_channel();
    app.snapcast_runtime.sender = Some(sender);
    app.snapcast_runtime.gate.state = ServiceState::Ready;
    let signals = record_signals(&mut app, Ok(()));

    mbv_config::remove_snapcast_setup().unwrap();
    app.snapcast_set_play_here(true);

    assert!(app.config.lock().unwrap().snapcast_setup.is_none());
    assert!(mbv_config::load_config().unwrap().snapcast_setup.is_none());
    assert_eq!(app.snapcast_runtime.gate.state, ServiceState::NotConfigured);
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

    app.snapcast_set_play_here(true);

    assert_eq!(
        app.newest_toast_text(),
        "the running mbv does not host a Snapclient; restart it"
    );
    assert_eq!(app.newest_toast_severity(), ToastSeverity::Warning);
    let saved = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert!(saved.play_here);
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

    app.snapcast_set_play_here(true);

    assert_eq!(signals.try_recv(), Ok(2));
}

/// Contract (change `unify-service-setup-lifecycle` row 2.3, design D4): the
/// saved count tells the window when to fill the setup fields again, so a
/// Play here save leaves it where it was — the preference changes the local
/// Snapclient's behaviour, not the saved setup.
#[test]
fn a_play_here_save_does_not_raise_the_saved_count() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let _signals = record_signals(&mut app, Ok(()));

    app.snapcast_set_play_here(true);

    assert!(
        mbv_config::load_config()
            .unwrap()
            .snapcast_setup
            .unwrap()
            .play_here,
        "the preference landed"
    );
    assert_eq!(
        app.setup_status(SetupService::Snapcast).saved,
        0,
        "a preference save is no setup save, so nothing refills"
    );
}
