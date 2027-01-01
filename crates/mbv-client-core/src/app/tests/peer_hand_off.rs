//! The Sessions hand-off fork's two target kinds when the row names another
//! Player owner: a non-Emby slot hands the queue to that peer's own Player
//! owner (which plays every Service kind it admits), an Emby slot keeps the
//! Emby Session output the local Owner drives, and a paused source leaves the
//! peer paused. The prompt's raise and its switch answer live with the
//! selection flows in `output_handoff` and `session_connect`.

use std::sync::mpsc;

use crate::app::state::panel_targets::PanelTarget;
use crate::app::tests::output_handoff::pending_confirm_modal;
use crate::app::tests::*;
use mbv_ui_msg::{Key, KeyEvent, KeyModifiers};

fn key(code: Key) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

/// The Sessions hand-off fork's target `music.local` as its Emby row shows it:
/// another Player owner (`mbvd`) that advertises a direct control endpoint.
fn peer_owner_session() -> mbv_emby::SessionInfo {
    let mut sess = make_session("music.local", "mbv");
    sess.id = "sess-mbvd".to_string();
    sess.device_id = "device-mbvd".to_string();
    sess.host = "192.168.1.30".to_string();
    sess.supported_commands = vec![mbv_emby::mbv_direct_tcp_port_command(47788)];
    sess
}

/// An Audiobookshelf podcast slot the queue can carry to a peer Player owner.
fn podcast_slot() -> mbv_queue::QueueItem {
    mbv_queue::QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Episode(
        mbv_queue::AudiobookshelfQueueItem {
            library_item_id: "show-a".into(),
            episode_id: "episode-a".into(),
            title: "Episode A".into(),
            show_title: None,
            author: None,
            description: None,
            duration_ticks: None,
            position_ticks: 0,
            played: false,
            pub_date_secs: None,
            is_finished: false,
            cover_path: None,
        },
    ))
}

/// The fork's setup for both target kinds: this Client is attached to the
/// peer Player owner `music.local`, whose row is the fork's target, and the
/// home Owner holds `active` as its active slot at 42 seconds, playing or
/// paused.
fn peer_owner_hand_off_app(
    active: mbv_queue::QueueItem,
    paused: bool,
) -> (
    crate::app::App,
    mpsc::Receiver<mbv_ctrl::CtrlCmd>,
    mpsc::Receiver<mbv_ctrl::CtrlCmd>,
    mbv_emby::SessionInfo,
) {
    peer_owner_hand_off_app_with_peer_queue(active, paused, Vec::new())
}

fn peer_owner_hand_off_app_with_peer_queue(
    active: mbv_queue::QueueItem,
    paused: bool,
    peer_queue: Vec<mbv_emby_model::EmbyItem>,
) -> (
    crate::app::App,
    mpsc::Receiver<mbv_ctrl::CtrlCmd>,
    mpsc::Receiver<mbv_ctrl::CtrlCmd>,
    mbv_emby::SessionInfo,
) {
    let mut home_compat = mbv_ctrl::CtrlCompatibility::current();
    home_compat.set(mbv_ctrl::CTRL_CAP_PLAYBACK_OUTPUT, true);
    home_compat.set(mbv_ctrl::CTRL_CAP_EMBY_SESSION_OUTPUT, true);
    home_compat.set(mbv_ctrl::CTRL_CAP_QUEUE_REPLACE_START_POSITION, true);
    home_compat.set(mbv_ctrl::CTRL_CAP_ANSWERED_QUEUE_OPS, false);
    let (mut app, home_cmd_rx) =
        make_local_daemon_app_stub_with_cmd_rx_and_compat(Vec::new(), home_compat);
    app.seed_local_queue_items_with_active_for_test(vec![active], 0, 0);

    let target = peer_owner_session();
    let mut peer_compat = mbv_ctrl::CtrlCompatibility::current();
    peer_compat.set(mbv_ctrl::CTRL_CAP_QUEUE_REPLACE_START_POSITION, true);
    peer_compat.set(mbv_ctrl::CTRL_CAP_ANSWERED_QUEUE_OPS, false);
    let (mut peer, _peer_rx, peer_cmd_rx) =
        mbv_remote_player::RemotePlayer::stub_with_command_rx(peer_queue, 0);
    peer.set_ctrl_compatibility_for_test(peer_compat);
    let (attach_rx, _dropped_tx) = app.new_link_for_test();
    app.switch_to_direct_remote(
        &target,
        peer,
        attach_rx,
        &mbv_remote_player::DaemonEndpoint::Tcp("192.168.1.30:47788".parse().unwrap()),
    );
    app.suspended_local
        .as_ref()
        .expect("the peer attachment suspends the home link")
        .player
        .remote()
        .update_status(|status| {
            status.active = true;
            status.paused = paused;
            status.position_ticks = 42 * mbv_emby_model::TICKS_PER_SECOND;
        });
    app.panel_targets = vec![PanelTarget::Emby(Box::new(target.clone()))];
    while home_cmd_rx.try_recv().is_ok() {}
    while peer_cmd_rx.try_recv().is_ok() {}
    (app, home_cmd_rx, peer_cmd_rx, target)
}

/// The fork's Enter answer for a Session that is another Player owner while a
/// non-Emby slot is active: the Emby Session output loads Emby items only, so
/// the hand-off copies the home Owner's queue to the peer's own Player owner,
/// which plays every Service kind it admits. The home Owner receives no
/// output selection.
#[test]
fn the_fork_enter_answer_copies_a_non_emby_queue_to_the_peer_owner() {
    let (mut app, home_cmd_rx, peer_cmd_rx, target) =
        peer_owner_hand_off_app(podcast_slot(), false);

    app.activate_session_target(&target);
    let modal = pending_confirm_modal(&app);
    let message = modal.message.clone();
    let action = modal.on_confirm.clone();
    assert!(
        message.contains("music.local"),
        "the fork names the target, got {message:?}"
    );

    app.apply_confirm_action(action, key(Key::Enter));

    let copy = peer_cmd_rx.try_recv().unwrap_or_else(|e| {
        panic!(
            "the peer receives the copy: {e}; toast {:?}",
            app.newest_toast_text()
        )
    });
    match copy {
        mbv_ctrl::CtrlCmd::UnifiedQueueReplace {
            slots,
            start_idx,
            start_position_secs,
            ..
        } => {
            assert_eq!(slots.len(), 1, "the queue moves whole");
            assert!(
                slots[0].item.as_audiobookshelf().is_some(),
                "the copied slot stays the Audiobookshelf episode"
            );
            assert_eq!(start_idx, Some(0), "the copy starts the active slot");
            assert_eq!(
                start_position_secs,
                Some(42.0),
                "the copy starts at the home position"
            );
        }
        other => panic!("the peer receives the queue copy, got {other:?}"),
    }
    assert!(
        app.pending_queue_transfer_for_test(),
        "the settlement waits for the peer to report the start slot"
    );
    assert!(
        home_cmd_rx.try_recv().is_err(),
        "the home Owner receives no output selection: its queue stays as it is"
    );
}

/// The fork's Enter answer for a Session that is another Player owner while an
/// Emby slot is active keeps today's Emby Session output hand-off: the owner
/// drives the peer through the Emby Sessions API, exactly as before.
#[test]
fn the_fork_enter_answer_keeps_the_emby_session_output_for_an_emby_slot() {
    let emby = mbv_queue::QueueItem::Emby(Box::new(mbv_emby_model::test_support::make_item(
        "Movie", "Movie",
    )));
    let (mut app, home_cmd_rx, peer_cmd_rx, target) = peer_owner_hand_off_app(emby, false);

    app.activate_session_target(&target);
    let action = pending_confirm_modal(&app).on_confirm.clone();
    app.apply_confirm_action(action, key(Key::Enter));

    assert!(
        matches!(
            home_cmd_rx.try_recv().unwrap(),
            mbv_ctrl::CtrlCmd::SelectPlaybackOutput(mbv_ctrl::OutputSelection::EmbySession {
                ref device_id,
                ..
            }) if device_id == "device-mbvd"
        ),
        "an Emby slot keeps the Emby Session output the owner drives"
    );
    assert!(
        peer_cmd_rx.try_recv().is_err(),
        "no queue copy reaches the peer for an Emby slot"
    );
}

/// A paused Hand off keeps the pause: the copy starts the peer, and the
/// settlement pauses it once the peer reports the start slot playing, so the
/// hand-off changes which Player owner plays, not whether it plays.
#[test]
fn a_paused_hand_off_pauses_the_peer_when_it_starts_the_slot() {
    let (mut app, _home_cmd_rx, peer_cmd_rx, target) =
        peer_owner_hand_off_app(podcast_slot(), true);

    app.activate_session_target(&target);
    let action = pending_confirm_modal(&app).on_confirm.clone();
    app.apply_confirm_action(action, key(Key::Enter));
    assert!(
        matches!(
            peer_cmd_rx.try_recv(),
            Ok(mbv_ctrl::CtrlCmd::UnifiedQueueReplace { .. })
        ),
        "a paused source hands off as well as a playing one"
    );

    // The peer starts the copied slot: active, playing, and not paused.
    app.adopt_playing_queue_items_with_active_for_test(vec![podcast_slot()], 0, 0);
    app.player
        .remote()
        .update_status(|status| status.active = true);
    assert!(
        app.settle_pending_queue_transfer_for_test(),
        "the settlement acts on the peer's report"
    );

    assert!(
        matches!(
            peer_cmd_rx.try_recv(),
            Ok(mbv_ctrl::CtrlCmd::PlaybackIntent(intent))
                if intent.action == mbv_ctrl::PlaybackIntentAction::SetPaused { paused: true }
        ),
        "the settlement pauses the peer the source left paused"
    );
}

/// A populated peer queue is replaced without a confirmation prompt: the
/// fork's Enter answer sends the handed-off queue copy immediately and
/// requests dismissal of the Sessions sidebar.
#[test]
fn populated_peer_queue_replaces_without_confirm_after_fork_enter() {
    let existing = mbv_emby_model::test_support::make_item("Existing", "Existing");
    let (mut app, _home_cmd_rx, peer_cmd_rx, target) =
        peer_owner_hand_off_app_with_peer_queue(podcast_slot(), false, vec![existing]);

    app.activate_session_target(&target);
    let fork_action = pending_confirm_modal(&app).on_confirm.clone();
    app.clear_pending_overlay_for_test();
    app.apply_confirm_action(fork_action, key(Key::Enter));

    assert!(
        matches!(
            app.pending_overlay_for_test(),
            Some(mbv_ui_model::overlay::OverlayRequest::DismissSidebar(
                mbv_ui_model::overlay::SidebarId::Sessions
            ))
        ),
        "no replace-queue confirmation is raised, got {:?}",
        app.pending_overlay_for_test()
    );
    assert!(
        matches!(
            peer_cmd_rx.try_recv(),
            Ok(mbv_ctrl::CtrlCmd::UnifiedQueueReplace { .. })
        ),
        "fork Enter sends the handed-off queue copy immediately over a populated peer queue"
    );
}

/// Take over a populated local queue replaces it immediately with no
/// confirmation prompt.
#[test]
fn take_replaces_a_populated_local_queue_without_confirm() {
    let existing = mbv_emby_model::test_support::make_item("PeerTrack", "Audio");
    let (mut app, home_cmd_rx, _peer_cmd_rx, target) =
        peer_owner_hand_off_app_with_peer_queue(podcast_slot(), false, vec![existing.clone()]);
    app.adopt_playing_queue_items_with_active_for_test(
        vec![mbv_queue::QueueItem::Emby(Box::new(existing))],
        0,
        0,
    );
    app.player.remote().update_status(|status| {
        status.active = true;
        status.paused = false;
        status.position_ticks = 15 * mbv_emby_model::TICKS_PER_SECOND;
    });
    assert!(app.local_view.total_queue_len() > 0);
    app.clear_pending_overlay_for_test();

    let key = mbv_ui_model::panel_targets::SessionTargetKey::Emby(target.id);
    assert!(app.begin_queue_transfer(
        crate::app::state::queue_transfer::QueueTransferDirection::Take,
        &key,
    ));
    assert!(
        app.pending_overlay_for_test().is_none(),
        "no replace-queue confirmation is raised, got {:?}",
        app.pending_overlay_for_test()
    );
    assert!(
        matches!(
            home_cmd_rx.try_recv(),
            Ok(mbv_ctrl::CtrlCmd::UnifiedQueueReplace { .. })
        ),
        "Take sends the copied queue immediately over a populated local queue"
    );
}
