use super::*;
use crate::app::inbox::AppInbox;

#[test]
fn new_remote_does_not_auto_reconnect_for_a_non_local_endpoint() {
    // Regression guard for the constructor's own gating: a construction on a
    // non-local endpoint never runs the auto-reconnect replay. The replay
    // belongs to the local-Owner attach path (issue #972 removed the explicit
    // endpoint launch mode; the constructor guard keeps a non-local
    // construction from attempting real connections).
    let _guard = crate::app::config::TestStateDirGuard::new();
    let _ = crate::app::config::save_last_remote_connection(Some(
        &crate::app::config::LastRemoteConnection::LibraryRoute {
            library: "music".to_string(),
        },
    ));
    let mut config = crate::app::config::Config {
        auto_reconnect: true,
        ..Default::default()
    };
    config
        .library_routes
        .insert("music".to_string(), "tcp://127.0.0.1:9000".to_string());
    let client = mbv_emby::EmbyClient::new(config.clone());
    let (remote, _) = mbv_remote_player::RemotePlayer::stub(Vec::new(), 0);

    let app = App::new_remote_with_config(
        client,
        remote,
        LinkId::fresh(),
        &mbv_remote_player::DaemonEndpoint::Tcp("127.0.0.1:0".parse().unwrap()),
        config,
    );

    assert!(app.active_route.is_none());
}

/// emby-session-owner-output row 7.3, design D12, owner-playback-output spec
/// "Saved record names a plain Session": launch auto-reconnect connects only
/// when the found Session offers a direct endpoint. A saved plain-Session
/// record selects no output and stays local. Guards commit 95a46f853 (restore
/// only a direct endpoint at launch).
#[test]
fn saved_plain_session_record_stays_local_without_an_output_selection() {
    use mbv_net::mock_http::MockHttp;

    let _guard = crate::app::config::TestStateDirGuard::new();
    let _ = crate::app::config::save_last_remote_connection(Some(
        &crate::app::config::LastRemoteConnection::DirectSession {
            device_name: "plain-tv".to_string(),
        },
    ));
    let mut app = make_app_stub();
    let command_rx = live_owner_channel(&mut app);
    app.config.lock().unwrap().auto_reconnect = true;
    app.config.lock().unwrap().server_url = "http://127.0.0.1:1".into();
    let config = app.config.lock().unwrap().clone();
    install_test_emby(&mut app, config);
    let http = MockHttp::new();
    http.respond(
        200,
        r#"[{"Id":"sess-1","DeviceId":"device-1","DeviceName":"plain-tv","Client":"Emby","UserName":"user"}]"#,
    );
    let client = app
        .emby_runtime
        .committed
        .as_ref()
        .unwrap()
        .lock()
        .unwrap()
        .clone()
        .with_test_agent(http.agent());
    app.emby_runtime = crate::app::state::service_runtime::EmbyRuntime::ready(std::sync::Arc::new(
        std::sync::Mutex::new(client),
    ));

    app.try_auto_reconnect();

    assert!(
        !app.direct_remote_connected,
        "a plain Session record connects no Direct remote control"
    );
    assert!(
        command_rx
            .try_iter()
            .all(|command| !matches!(command, mbv_ctrl::CtrlCmd::SelectPlaybackOutput(_))),
        "a plain Session record sends no output selection"
    );
}

struct DirectReconnectSeamGuard {
    _lock: std::sync::MutexGuard<'static, ()>,
}

impl DirectReconnectSeamGuard {
    fn install() -> Self {
        let lock = crate::app::test_seams::DIRECT_CONNECT_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *crate::app::test_seams::SESSIONS_LOAD_OVERRIDE
            .lock()
            .unwrap() = Some(|_client| Ok(playing_peer_sessions()));
        *crate::app::test_seams::DIRECT_CONNECT_OVERRIDE
            .lock()
            .unwrap() = Some(|_endpoint| Ok(playing_peer_connect()));
        Self { _lock: lock }
    }
}

impl Drop for DirectReconnectSeamGuard {
    fn drop(&mut self) {
        *crate::app::test_seams::SESSIONS_LOAD_OVERRIDE
            .lock()
            .unwrap() = None;
        *crate::app::test_seams::DIRECT_CONNECT_OVERRIDE
            .lock()
            .unwrap() = None;
    }
}

fn playing_peer_sessions() -> Vec<mbv_emby::SessionInfo> {
    let mut sess = make_session("music.local", "mbv");
    sess.id = "sess-peer".to_string();
    sess.device_id = "device-peer".to_string();
    sess.host = "192.168.1.30".to_string();
    sess.supported_commands = vec![mbv_emby::mbv_direct_tcp_port_command(47788)];
    vec![sess]
}

fn playing_peer_connect() -> mbv_remote_player::RemotePlayer {
    let mut track = mbv_emby_model::test_support::make_item("Peer Song", "Audio");
    track.runtime_ticks = 180 * mbv_emby_model::TICKS_PER_SECOND;
    let (remote, _rx) = mbv_remote_player::RemotePlayer::stub(vec![track], 0);
    remote.update_status(|status| {
        status.active = true;
        status.paused = false;
        status.current_idx = 0;
        status.queue_len = 1;
        status.position_ticks = 30 * mbv_emby_model::TICKS_PER_SECOND;
        status.runtime_ticks = 180 * mbv_emby_model::TICKS_PER_SECOND;
    });
    remote
}

/// The local Owner's stub. Its inbox already holds the Owner's first
/// `NamedQueueList` under the returned link.
fn local_stub_with_named_queue_list() -> (mbv_remote_player::RemotePlayer, LinkId, AppInbox) {
    let (remote, _rx) = mbv_remote_player::RemotePlayer::stub(Vec::new(), 0);
    let inbox = AppInbox::new();
    let link = LinkId::fresh();
    let default_id = mbv_queue::NamedQueueId::from_raw(1);
    let sent = inbox.owner_sink(link)(mbv_remote_player::RemoteEvent::Player(
        mbv_ctrl::player::PlayerEvent::NamedQueue(mbv_ctrl::NamedQueueEvent::List {
            queues: vec![mbv_ctrl::NamedQueueEntry {
                id: default_id,
                name: "Default".to_string(),
                len: 0,
            }],
            current: default_id,
        }),
    ));
    assert!(sent);
    (remote, link, inbox)
}

/// Regression: when a GUI Client attaches to the local Owner with a saved
/// `DirectSession`, `client_capabilities` must be installed before launch
/// auto-reconnect so `show_peer_entry` records `ShownEntry::Peer`, the local
/// Owner's first `NamedQueueList` does not switch the panel back to the idle
/// local queue, and the playing peer's status/controls project immediately.
#[test]
fn gui_launch_auto_reconnect_shows_the_playing_peer_past_local_named_queue_list() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let _seams = DirectReconnectSeamGuard::install();
    mbv_config::save_last_remote_connection(Some(
        &mbv_config::LastRemoteConnection::DirectSession {
            device_name: "music.local".to_string(),
        },
    ))
    .unwrap();
    let config = crate::app::config::Config {
        auto_reconnect: true,
        ..Default::default()
    };
    let client = mbv_emby::EmbyClient::new(config.clone());
    let (local_remote, local_link, inbox) = local_stub_with_named_queue_list();

    let mut app = App::new_remote_optional_with_config(
        Some(client),
        local_remote,
        local_link,
        inbox,
        &mbv_remote_player::DaemonEndpoint::Local,
        config,
        mbv_images::ImageDecode::SourceOnly,
        crate::app::transport_client_capabilities(),
    );

    assert!(app.direct_remote_connected);
    assert_eq!(
        app.shown_entry(),
        Some(crate::app::state::playback::ShownEntry::Peer)
    );

    let _ = app.drain_home_event();

    assert_eq!(
        app.shown_entry(),
        Some(crate::app::state::playback::ShownEntry::Peer),
        "the local Owner's NamedQueueList must not replace the auto-reconnected peer entry"
    );
    assert_eq!(app.playing_queue_link(), crate::app::QueueLink::Peer);
    assert_eq!(
        app.now_playing_status(),
        mbv_ui_model::playback_target::NowPlayingStatus::Playing
    );
    let projection = app.queue_playback_projection();
    assert!(projection.shown);
    assert!(projection.show_controls);
    assert_eq!(projection.host, "music.local");
    assert!(projection.host_is_remote);
    assert_eq!(
        projection.attached_target,
        crate::app::AttachedTargetKind::DirectPeer
    );
    assert_eq!(projection.now_playing_title.as_deref(), Some("Peer Song"));
}

/// Regression: when a GUI Client attaches to the local Owner without a cached
/// Emby client (async Emby startup), a saved `DirectSession` is deferred
/// without flashing an error and connects once Emby becomes ready.
#[test]
fn async_emby_launch_defers_direct_session_auto_reconnect_until_emby_is_ready() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let _seams = DirectReconnectSeamGuard::install();
    mbv_config::save_last_remote_connection(Some(
        &mbv_config::LastRemoteConnection::DirectSession {
            device_name: "music.local".to_string(),
        },
    ))
    .unwrap();
    let config = crate::app::config::Config {
        auto_reconnect: true,
        emby_setup: Some(mbv_config::EmbySetup::new(
            "http://127.0.0.1:8096",
            "user-1",
        )),
        ..Default::default()
    };
    let (local_remote, local_link, inbox) = local_stub_with_named_queue_list();

    let mut app = App::new_remote_optional_with_config(
        None,
        local_remote,
        local_link,
        inbox,
        &mbv_remote_player::DaemonEndpoint::Local,
        config.clone(),
        mbv_images::ImageDecode::SourceOnly,
        crate::app::transport_client_capabilities(),
    );

    assert!(app.pending_emby_auto_reconnect);
    assert!(!app.direct_remote_connected);
    assert!(
        !app.newest_toast_text().contains("Auto-reconnect"),
        "deferred reconnect must not flash a startup failure toast"
    );

    let client = mbv_emby::EmbyClient::new(config);
    let _ = app.start_emby_after_ready(client, mbv_emby::EmbyBootstrap::default(), false);

    assert!(!app.pending_emby_auto_reconnect);
    assert!(app.direct_remote_connected);
    assert_eq!(
        app.shown_entry(),
        Some(crate::app::state::playback::ShownEntry::Peer)
    );
    assert_eq!(app.playing_queue_link(), crate::app::QueueLink::Peer);
}
