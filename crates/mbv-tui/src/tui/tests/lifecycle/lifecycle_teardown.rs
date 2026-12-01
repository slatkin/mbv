use super::*;

#[test]
fn teardown_flushes_pending_settings_save() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.config_for_test(|config| config.consume_audio = true);
    app.seed_deferred_settings_save_for_test();

    app.teardown(Duration::from_secs(1));

    assert!(
        mbv_client_core::config::load_config()
            .unwrap()
            .consume_audio
    );
}

#[test]
fn teardown_persists_active_library_route_when_auto_reconnect_enabled() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.config_for_test(|config| config.auto_reconnect = true);
    app.seed_active_route_for_test(Some("music".to_string()));

    app.teardown(Duration::from_secs(1));

    assert_eq!(
        mbv_client_core::config::load_last_remote_connection().unwrap(),
        Some(
            mbv_client_core::config::LastRemoteConnection::LibraryRoute {
                library: "music".to_string()
            }
        )
    );
}

#[test]
fn teardown_never_touches_persisted_state_when_auto_reconnect_disabled() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let _ = mbv_client_core::config::save_last_remote_connection(Some(
        &mbv_client_core::config::LastRemoteConnection::LibraryRoute {
            library: "music".to_string(),
        },
    ));
    let mut app = make_app_stub();
    assert!(!app.config_for_test(|config| config.auto_reconnect));
    app.seed_active_route_for_test(None);

    app.teardown(Duration::from_secs(1));

    // Feature is off: the file from before this test's own `app` even
    // existed must be left exactly as it was, not cleared just because
    // `active_route` is currently `None`.
    assert_eq!(
        mbv_client_core::config::load_last_remote_connection().unwrap(),
        Some(
            mbv_client_core::config::LastRemoteConnection::LibraryRoute {
                library: "music".to_string()
            }
        )
    );
}

// Owns the auto-reconnect teardown rule (the local-Client exit must not
// erase the saved target): an exit that merely had no remote at the moment --
// the App never attached a remote this run and never explicitly left one --
// keeps the record a previous run saved, exactly as a Client that never
// changed the connection this run must not clear it.
#[test]
fn teardown_without_a_remote_keeps_the_saved_target() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let _ = mbv_client_core::config::save_last_remote_connection(Some(
        &mbv_client_core::config::LastRemoteConnection::DirectSession {
            device_name: "music".to_string(),
        },
    ));
    let mut app = make_app_stub();
    app.config_for_test(|config| config.auto_reconnect = true);

    app.teardown(Duration::from_secs(1));

    assert_eq!(
        mbv_client_core::config::load_last_remote_connection().unwrap(),
        Some(
            mbv_client_core::config::LastRemoteConnection::DirectSession {
                device_name: "music".to_string(),
            }
        )
    );
}

// The other side of the same rule: the user explicitly left the remote this
// run (`disconnect_remote` under Direct remote control), so teardown clears
// the record the previous run saved and the next launch stays local.
#[test]
fn teardown_after_an_explicit_disconnect_clears_the_saved_target() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let _ = mbv_client_core::config::save_last_remote_connection(Some(
        &mbv_client_core::config::LastRemoteConnection::DirectSession {
            device_name: "music".to_string(),
        },
    ));
    let mut app = make_app_stub();
    app.config_for_test(|config| config.auto_reconnect = true);
    app.seed_direct_remote_connected_for_test();
    // The Local endpoint puts `restore_local_mode` on its own local-baseline
    // early return, so the detach needs no owner connection.
    app.set_player_endpoint_for_test(mbv_remote_player::DaemonEndpoint::Local);

    app.disconnect_remote_for_test();

    app.teardown(Duration::from_secs(1));

    assert_eq!(
        mbv_client_core::config::load_last_remote_connection().unwrap(),
        None
    );
}
