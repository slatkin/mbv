//! The followed-owner report (design D6): the local Owner publishes the Player
//! owner this Client follows, so the Client reports that endpoint on its local
//! link whenever the attachment changes.
//! Only a user's leave drops the link: a lost connection and the exit teardown
//! report nothing, so an owner that dropped keeps what it holds and retries it,
//! and the player outlives the window.

use super::*;
use crate::app::state::link_events::LinkEvents;
use mbv_ctrl::CtrlCmd;
use mbv_remote_player::{DaemonEndpoint, RemotePlayer};
use std::sync::mpsc;

const PEER: &str = "127.0.0.1:7877";

/// A Client attached to its local daemon Owner, holding the commands that Owner
/// receives. The Owner advertises `remote-follow`, as a shipped one does.
fn app_reporting_to_its_owner() -> (App, mpsc::Receiver<CtrlCmd>) {
    let mut compat = mbv_ctrl::CtrlCompatibility::current();
    compat.set(mbv_ctrl::CTRL_CAP_REMOTE_FOLLOW, true);
    let (mut app, home_cmd_rx) =
        make_local_daemon_app_stub_with_cmd_rx_and_compat(make_items(2), compat);
    app.set_client_capabilities(transport_client_capabilities());
    (app, home_cmd_rx)
}

/// Attach a stub peer at `endpoint` exactly as the Sessions panel's direct
/// connect does, so the home link is the suspended one the reports name.
fn follow_peer(app: &mut App, endpoint: &DaemonEndpoint) {
    let (peer, peer_rx, _peer_commands) = RemotePlayer::stub_with_command_rx(make_items(2), 0);
    app.attach_direct_remote_for_test("peer-host", peer, LinkEvents::new(peer_rx), endpoint);
}

/// The endpoints the local Owner was told this Client follows since the last
/// take, draining what it received: one `None` per report that it follows
/// nothing.
fn followed_reports(cmd_rx: &mut mpsc::Receiver<CtrlCmd>) -> Vec<Option<String>> {
    cmd_rx
        .try_iter()
        .filter_map(|command| match command {
            CtrlCmd::FollowRemoteOwner { endpoint } => Some(endpoint),
            _ => None,
        })
        .collect()
}

/// Contract: design D6. A connect to a peer reports that peer's endpoint on the
/// local link, so the local Owner publishes what this Client controls.
#[test]
fn a_connect_reports_the_endpoint_on_the_home_link() {
    let (mut app, mut home) = app_reporting_to_its_owner();
    while home.try_recv().is_ok() {}
    let endpoint = DaemonEndpoint::Tcp(PEER.parse().unwrap());

    follow_peer(&mut app, &endpoint);

    assert_eq!(
        followed_reports(&mut home),
        vec![Some(format!("tcp://{PEER}"))]
    );
}

/// Contract: design D6. A disconnect by the user reports `None`: the local
/// Owner stops following a device the user left.
#[test]
fn a_disconnect_by_the_user_reports_no_followed_owner() {
    let (mut app, mut home) = app_reporting_to_its_owner();
    follow_peer(&mut app, &DaemonEndpoint::Tcp(PEER.parse().unwrap()));
    while home.try_recv().is_ok() {}

    app.disconnect_remote_for_test();

    assert_eq!(followed_reports(&mut home), vec![None]);
}

/// Contract: design D6. A lost connection reports nothing: the local Owner
/// keeps the link it holds, so a peer that comes back is published again.
#[test]
fn a_lost_connection_reports_nothing() {
    let (mut app, mut home) = app_reporting_to_its_owner();
    follow_peer(&mut app, &DaemonEndpoint::Tcp(PEER.parse().unwrap()));
    while home.try_recv().is_ok() {}

    app.handle_player_event(PlayerEvent::RemoteDisconnected(
        "the peer went away".to_string(),
    ));

    assert_eq!(followed_reports(&mut home), Vec::<Option<String>>::new());
}

/// Contract: spec `local-owner-mpris`, design D6. A restore that is a no-op
/// because this Client is already local reports nothing: it held no remote
/// attachment to leave, so the Owner must not drop the owner another window
/// follows.
#[test]
fn a_no_op_restore_reports_nothing() {
    let (mut app, mut home) = app_reporting_to_its_owner();
    while home.try_recv().is_ok() {}
    assert!(
        app.is_local_daemon_for_test() && !app.home_link_is_suspended_for_test(),
        "the restore is a no-op: this Client is already local and holds no remote attachment"
    );

    app.restore_local_mode_for_test("Local playback restored");

    assert_eq!(followed_reports(&mut home), Vec::<Option<String>>::new());
}

/// Contract: spec `local-owner-mpris`, design D6. A confirmed local play on a
/// Client that is already local held no remote attachment to leave, so the
/// local link reports nothing and keeps the owner another window follows.
#[test]
fn a_confirmed_local_play_that_is_already_local_reports_nothing() {
    let (mut app, mut home) = app_reporting_to_its_owner();
    while home.try_recv().is_ok() {}
    app.queue_deferrals
        .hold_local_play(PendingQueueAction::ClearQueue);

    app.play_pending_local_play();

    assert_eq!(followed_reports(&mut home), Vec::<Option<String>>::new());
}

/// Contract: design D6. The exit teardown reports nothing, which is what keeps
/// the player of a window that closed.
#[test]
fn teardown_reports_nothing() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let (mut app, mut home) = app_reporting_to_its_owner();
    follow_peer(&mut app, &DaemonEndpoint::Tcp(PEER.parse().unwrap()));
    while home.try_recv().is_ok() {}

    app.teardown(std::time::Duration::ZERO);

    assert_eq!(followed_reports(&mut home), Vec::<Option<String>>::new());
}
