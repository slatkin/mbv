use super::*;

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

/// Owns the player preference contract (change `snapclient-local-options`,
/// spec `snapcast-snapclient`): the player is a definite choice, so a saved
/// Pulse record paints as Pulse, a typed ALSA pick paints at once, and the
/// settled save persists it while the saved soundcard and latency stay in the
/// record — the Pulse player only stops applying them.
#[test]
fn the_player_preference_saves_and_keeps_the_alsa_options() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let _signals = record_signals(&mut app, Ok(()));
    mbv_config::update_snapcast_setup(|committed| {
        let mut next = committed.expect("a committed record");
        next.snapclient_soundcard = Some("alsa_output.built_in".into());
        next.snapclient_latency_ms = Some(100);
        Some(next)
    })
    .unwrap();

    assert_eq!(
        app.snapcast_service_read().snapclient_player,
        mbv_config::Player::Pulse,
        "an unset record reads as the Pulse player"
    );

    app.snapcast_set_snapclient_player(mbv_config::Player::Alsa);
    assert_eq!(
        app.snapcast_service_read().snapclient_player,
        mbv_config::Player::Alsa,
        "the typed pick paints before the save lands"
    );
    settle_snapcast_preference(&mut app);

    let saved = mbv_config::load_config().unwrap().snapcast_setup.unwrap();
    assert_eq!(saved.snapclient_player, mbv_config::Player::Alsa);
    assert_eq!(
        saved.snapclient_soundcard.as_deref(),
        Some("alsa_output.built_in"),
        "the ALSA options the user did not touch stay saved"
    );
    assert_eq!(saved.snapclient_latency_ms, Some(100));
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
    app.snapcast_runtime.gate.state = ServiceState::Ready;
    let signals = record_signals(&mut app, Ok(()));

    app.snapcast_set_snapclient_host("hall.local");
    mbv_config::remove_snapcast_setup().unwrap();
    settle_snapcast_preference(&mut app);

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

/// Contract (change `unify-service-setup-lifecycle` row 2.3, design D4): the
/// saved count tells the window when to fill the setup fields again, so a
/// preference save leaves it where it was — a Play here toggle changes the
/// local Snapclient's behaviour, not the saved setup.
#[test]
fn a_play_here_toggle_does_not_raise_the_saved_count() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    let _signals = record_signals(&mut app, Ok(()));

    app.snapcast_set_play_here(true);
    settle_snapcast_preference(&mut app);

    assert!(
        mbv_config::load_config()
            .unwrap()
            .snapcast_setup
            .unwrap()
            .play_here,
        "the preference landed"
    );
    assert_eq!(
        app.snapcast_setup_saved_count(),
        0,
        "a preference save is no setup save, so nothing refills"
    );
}
