use super::*;
use crate::app::QueueLink;
use crate::app::state::link_events::LinkEvents;

#[rstest]
#[case::ctrl_attached(true, false, true, &["Video"], PlaybackEligibility::WhollyUnplayable { unplayable_count: 1 })]
#[case::emby_session(true, false, true, &["Video", "Audio"], PlaybackEligibility::Mixed { unplayable_count: 1 })]
#[case::unknown_capability(true, false, false, &["Video"], PlaybackEligibility::Ineligible)]
#[case::wholly_playable(true, false, true, &["Audio", "Audio"], PlaybackEligibility::WhollyPlayable)]
fn playback_eligibility_classifies_owner_and_selection(
    #[case] attached: bool,
    #[case] library_route: bool,
    #[case] owner_is_audio_only: bool,
    #[case] media_types: &[&str],
    #[case] expected: PlaybackEligibility,
) {
    assert_eq!(
        super::classify_playback_eligibility(
            attached,
            library_route,
            owner_is_audio_only,
            &selection(media_types),
        ),
        expected
    );
}

#[test]
fn stay_alive_single_item_play_does_not_reuse_the_previous_queue_source() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (mut app, commands) =
        crate::app::tests::make_local_daemon_app_stub_with_cmd_rx(make_items(1));
    app.local_view
        .adopt_source(mbv_queue::QueueSource::Playlist {
            id: Some("old-playlist".into()),
            name: "Old playlist".into(),
        });
    let mut item = make_item("Movie", "Movie");
    item.id = "movie-1".into();

    app.play_item(item, PlayOrigin::NavContext);

    assert!(matches!(
        commands
            .try_iter()
            .find(|command| matches!(command, CtrlCmd::UnifiedQueueReplace { .. })),
        Some(CtrlCmd::UnifiedQueueReplace {
            source: mbv_queue::QueueSource::Unknown,
            ..
        })
    ));
}

#[test]
fn wholly_unplayable_play_is_deferred_before_mutating_local_state() {
    let (mut app, command_rx) =
        make_audio_only_remote_app_stub_with_cmd_rx(Vec::new(), make_items(1));
    let mut item = make_item("Movie", "Movie");
    item.id = "movie-1".into();

    app.play_item(item.clone(), PlayOrigin::NavContext);

    assert!(app.queue_deferrals.has_local_play());
    assert_eq!(
        app.local_view.emby_items(),
        [] as [mbv_emby_model::EmbyItem; 0]
    );
    command_rx.try_recv().unwrap_err();
}

fn make_home_audio_only_owner() -> (App, std::sync::mpsc::Receiver<CtrlCmd>) {
    let (remote, player_rx, commands) =
        mbv_remote_player::RemotePlayer::stub_audio_only_with_command_rx(Vec::new(), 0);
    let config = crate::app::config::Config {
        stay_alive: true,
        ..crate::app::config::Config::default()
    };
    let app = App::new_remote_with_config(
        mbv_emby::EmbyClient::new(config.clone()),
        remote,
        LinkEvents::new(player_rx),
        &mbv_remote_player::DaemonEndpoint::Local,
        config,
    );
    (app, commands)
}

fn confirm_local_fall_through(app: &mut App) {
    app.apply_confirm_action(
        ConfirmAction::PlayLocallyInstead,
        mbv_ui_msg::KeyEvent::new(mbv_ui_msg::Key::Enter, mbv_ui_msg::KeyModifiers::NONE),
    );
}

#[test]
fn confirmed_fall_through_keeps_the_current_home_link_connected() {
    let (mut app, home_commands) = make_home_audio_only_owner();
    app.play_item(make_item("Movie", "Movie"), PlayOrigin::NavContext);

    confirm_local_fall_through(&mut app);

    assert!(app.is_local_daemon());
    assert!(
        !home_commands.try_iter().any(|command| matches!(
            command,
            CtrlCmd::PlaybackIntent(intent)
                if intent.action == mbv_ctrl::PlaybackIntentAction::Stop
        )),
        "fall-through must not stop the home link"
    );
}

#[test]
fn confirmed_fall_through_reinstates_a_suspended_home_link() {
    let (mut app, _) = make_home_audio_only_owner();
    let (remote, remote_rx, _) =
        mbv_remote_player::RemotePlayer::stub_audio_only_with_command_rx(Vec::new(), 0);
    let session = make_session("audio-owner", "mbv");
    let endpoint = mbv_remote_player::DaemonEndpoint::Tcp("127.0.0.1:0".parse().unwrap());
    app.switch_to_direct_remote(&session, remote, LinkEvents::new(remote_rx), &endpoint);
    assert!(app.suspended_local.is_some());
    app.play_item(make_item("Movie", "Movie"), PlayOrigin::NavContext);

    confirm_local_fall_through(&mut app);

    assert!(app.is_local_daemon());
    assert!(app.suspended_local.is_none());
}

fn connect_local_daemon(
    _: &mbv_remote_player::DaemonEndpoint,
) -> (mbv_remote_player::RemotePlayer, LinkEvents) {
    let (remote, rx) = mbv_remote_player::RemotePlayer::stub(Vec::new(), 0);
    (remote, LinkEvents::new(rx))
}

#[test]
fn confirmed_local_fall_through_stops_and_detaches_remote_owner() {
    use crate::app::test_seams::{DAEMON_ROUTE_CONNECT_OVERRIDE, DAEMON_ROUTE_CONNECT_TEST_LOCK};

    let (mut app, command_rx) =
        make_audio_only_remote_app_stub_with_cmd_rx(Vec::new(), make_items(1));
    let mut item = make_item("Movie", "Movie");
    item.id = "movie-1".into();
    app.play_item(item, PlayOrigin::NavContext);

    let _guard = DAEMON_ROUTE_CONNECT_TEST_LOCK.lock().unwrap();
    *DAEMON_ROUTE_CONNECT_OVERRIDE.lock().unwrap() = Some(connect_local_daemon);
    confirm_local_fall_through(&mut app);
    *DAEMON_ROUTE_CONNECT_OVERRIDE.lock().unwrap() = None;

    assert!(!app.queue_deferrals.has_local_play());
    assert!(app.is_local_daemon());
    assert_eq!(app.playing_queue_link(), QueueLink::Local);
    let commands: Vec<_> = command_rx.try_iter().collect();
    assert!(commands.iter().any(|command| {
        matches!(
            command,
            mbv_ctrl::CtrlCmd::PlaybackIntent(intent)
                if intent.action == mbv_ctrl::PlaybackIntentAction::Stop
        )
    }));
    assert!(
        !commands
            .iter()
            .any(|command| { matches!(command, mbv_ctrl::CtrlCmd::UnifiedQueueReplace { .. }) })
    );
}

/// emby-session-owner-output row 7.2, design D12, non-audio-fall-through
/// spec "Emby session owner": an accepted fall-through with an audio-only
/// Emby Session output stops the owner, selects Local, and only then plays the
/// selection locally.
#[test]
fn accepted_fall_through_with_an_audio_only_emby_session_output_stops_and_selects_local() {
    let (mut app, command_rx) =
        crate::app::tests::make_local_daemon_app_stub_with_cmd_rx(make_items(1));
    command_rx.try_iter().for_each(drop);
    let output = mbv_ctrl::OutputState::EmbySession {
        device_id: "device-1".to_string(),
        name: "Living Room TV".to_string(),
        connection: mbv_ctrl::OutputConnection::Connected,
        audio_only: true,
        now_playing: None,
    };
    app.playback_output = Some(output.clone());
    app.player.remote().update_playback_output_for_test(output);
    let mut item = make_item("Movie", "Movie");
    item.id = "movie-1".into();

    app.play_item(item, PlayOrigin::NavContext);
    assert!(
        app.queue_deferrals.has_local_play(),
        "an audio-only Emby Session output defers the video play"
    );

    confirm_local_fall_through(&mut app);

    let commands: Vec<_> = command_rx.try_iter().collect();
    assert!(
        matches!(commands.first(), Some(CtrlCmd::Stop)),
        "the fall-through stops the Session output first: {commands:?}"
    );
    assert!(
        matches!(
            commands.get(1),
            Some(CtrlCmd::SelectPlaybackOutput(
                mbv_ctrl::OutputSelection::Local
            ))
        ),
        "the fall-through then selects Local as the owner's output: {commands:?}"
    );
}

#[test]
fn wholly_playable_play_keeps_the_existing_play_path() {
    let (mut app, command_rx) =
        make_audio_only_remote_app_stub_with_cmd_rx(Vec::new(), make_items(1));
    let mut item = make_item("Song", "Audio");
    item.id = "song-1".into();
    item.media_type = "Audio".into();

    app.play_item(item.clone(), PlayOrigin::NavContext);

    assert!(!app.queue_deferrals.has_local_play());
    let slots = command_rx
        .try_iter()
        .find_map(|command| match command {
            mbv_ctrl::CtrlCmd::UnifiedQueueReplace { slots, .. } => Some(slots),
            _ => None,
        })
        .expect("playable play should submit a queue replacement");
    assert_eq!(slots.len(), 1);
    assert_eq!(slots[0].item.id(), item.id);
}

#[test]
fn enqueue_unplayable_selection_keeps_append_submission_without_prompt() {
    let (mut app, command_rx) =
        make_audio_only_remote_app_stub_with_cmd_rx(Vec::new(), make_items(1));
    app.panel_focus = PanelFocus::Queue;
    let mut item = make_item("Movie", "Movie");
    item.id = "movie-1".into();

    app.execute_context_action(
        Some(ContextAction::EnqueueSelection(vec![item.clone()])),
        None,
    );

    assert!(!app.queue_deferrals.has_local_play());
    assert!(app.pending_overlay.is_none());
    assert_eq!(
        app.local_view.emby_items(),
        [] as [mbv_emby_model::EmbyItem; 0]
    );
    // The appended entry appears in the view only through the owner's
    // answer (row 5.3); this legacy stub owner sends no snapshot, so the
    // optimistic remote-tab content is not asserted here.
    assert!(command_rx.try_iter().any(|command| {
        matches!(
            command,
            mbv_ctrl::CtrlCmd::UnifiedQueueAppend { items, .. }
                if items.len() == 1 && items[0].id() == item.id
        )
    }));
}

/// Contract (spec `packaged-queue-credentials`): a play of an idle queue
/// replaces the owner's queue, and a replacement drops every held credential, so
/// it carries one for its Subsonic item. Guards the toast "no Subsonic
/// credential" after a Client relaunch.
#[test]
fn a_cold_start_of_a_subsonic_queue_carries_its_queue_credential() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    mbv_config::save_service_secret(mbv_queue::ServiceKind::Subsonic, "secret").unwrap();
    let mut app = make_app_stub();
    app.config.lock().unwrap().subsonic_setup =
        Some(mbv_config::SubsonicSetup::new("http://music.test", "ada"));
    let (mut remote, _events, commands) =
        mbv_remote_player::RemotePlayer::stub_with_command_rx(Vec::new(), 0);
    let mut compatibility = mbv_ctrl::CtrlCompatibility::current();
    compatibility.set(mbv_ctrl::CTRL_CAP_QUEUE_CREDENTIALS, true);
    remote.set_ctrl_compatibility_for_test(compatibility);
    remote.update_status(|status| status.active = false);
    app.seed_active_player_for_test(mbv_player::PlayerProxy::from_remote(remote, false));
    app.seed_local_queue_items_for_test(
        vec![mbv_queue::QueueItem::Subsonic(Box::new(
            mbv_queue::SubsonicQueueItem {
                library_id: "folder-1".into(),
                group_id: String::new(),
                album_id: "album-1".into(),
                track_id: "track-1".into(),
                title: "Track".into(),
                artist: "Artist".into(),
                album: "Album".into(),
                duration_secs: 120,
                cover_id: None,
                suffix: Some("flac".into()),
            },
        ))],
        0,
    );

    app.dispatch_queue_play_cursor(0);

    let kinds = commands.try_iter().find_map(|command| match command {
        CtrlCmd::UnifiedQueueReplace { credentials, .. } => Some(
            credentials
                .iter()
                .map(mbv_ctrl::QueueCredential::kind)
                .collect::<Vec<_>>(),
        ),
        _ => None,
    });
    assert_eq!(kinds, Some(vec![mbv_queue::ServiceKind::Subsonic]));
}
