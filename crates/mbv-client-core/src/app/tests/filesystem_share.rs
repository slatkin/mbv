//! The Filesystem share a Client gets before it sends tracks to another Player
//! owner (change `add-filesystem-service`, task 9.2, design D10). Both links are
//! stubs, so no test opens a socket or a listener: the stand-in link names the
//! loopback address, as a real Unix endpoint does.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::mpsc;

use super::*;
use crate::app::music::filesystem::this_machine;
use crate::app::tests::named_queues::inject_home_events;
use mbv_ctrl::{CtrlCmd, FilesystemShareRejection, FilesystemTrackRef, UnifiedQueueSlot};
use mbv_queue::{FilesystemQueueItem, FilesystemShare, QueueItem};

/// The folder the shared tracks sit in.
const FOLDER: &str = "/library/music";

/// The track path one album row names, relative to [`FOLDER`].
const TRACK_PATH: &str = "First Album/1-01 One.flac";

/// The share an earlier request minted, whose token the peer cannot fetch from
/// this Owner any more.
const EARLIER_SHARE: &str = "http://127.0.0.1:40000/fs/00000000000000000000000000000000";

/// The share the local Owner answers with.
const ANSWERED_SHARE: &str = "http://127.0.0.1:41000/fs/11111111111111111111111111111111";

/// The op id a fresh stub link mints for its first correlated request: its
/// counter starts at 1, which `op_answer` answers with too.
const FIRST_OP: u64 = 1;

/// A Filesystem track of this machine, at `path` in [`FOLDER`] and carrying
/// `share` when the item came back from elsewhere.
fn track(path: &str, share: Option<&str>) -> QueueItem {
    QueueItem::Filesystem(Box::new(FilesystemQueueItem {
        origin: this_machine().to_owned(),
        library: FOLDER.to_owned(),
        path: path.to_owned(),
        title: "One".to_owned(),
        artist: "Artist".to_owned(),
        album: "First Album".to_owned(),
        duration_secs: Some(120),
        extension: "flac".to_owned(),
        share: share.map(|url| FilesystemShare {
            url: url.to_owned(),
        }),
    }))
}

/// The one slot a replacement of `items` carries.
fn slots(items: Vec<QueueItem>) -> Vec<UnifiedQueueSlot> {
    items
        .into_iter()
        .enumerate()
        .map(|(index, item)| UnifiedQueueSlot {
            slot_id: index as u64 + 1,
            item,
        })
        .collect()
}

/// A local Owner that advertises `filesystem-share`, and the Client's commands
/// to it.
fn app_with_sharing_owner() -> (App, mpsc::Receiver<CtrlCmd>) {
    let mut home_compat = mbv_ctrl::CtrlCompatibility::current();
    home_compat.set(mbv_ctrl::CTRL_CAP_FILESYSTEM_SHARE, true);
    home_compat.set(mbv_ctrl::CTRL_CAP_FILESYSTEM_QUEUE, true);
    let (app, home_cmd_rx) =
        make_local_daemon_app_stub_with_cmd_rx_and_compat(Vec::new(), home_compat);
    while home_cmd_rx.try_recv().is_ok() {}
    (app, home_cmd_rx)
}

/// The same, attached to the peer Player owner `peer-host` through a Direct
/// remote connection, so the peer holds the active link.
fn app_with_peer() -> (App, mpsc::Receiver<CtrlCmd>, mpsc::Receiver<CtrlCmd>) {
    app_with_peer_admitting(true)
}

/// The same, with the peer's `filesystem-queue` negotiation set to `admits`.
fn app_with_peer_admitting(
    admits: bool,
) -> (App, mpsc::Receiver<CtrlCmd>, mpsc::Receiver<CtrlCmd>) {
    let (mut app, home_cmd_rx) = app_with_sharing_owner();
    let (mut peer, _peer_events, peer_cmd_rx) =
        mbv_remote_player::RemotePlayer::stub_with_command_rx(Vec::new(), 0);
    let mut compat = mbv_ctrl::CtrlCompatibility::current();
    compat.set(mbv_ctrl::CTRL_CAP_FILESYSTEM_QUEUE, admits);
    peer.set_ctrl_compatibility_for_test(compat);
    let (attach_rx, _dropped_tx) = app.new_link_for_test();
    app.switch_to_direct_remote(
        &make_session("peer-host", "mbv"),
        peer,
        attach_rx,
        &mbv_remote_player::DaemonEndpoint::Tcp("192.168.1.20:47788".parse().unwrap()),
    );
    while peer_cmd_rx.try_recv().is_ok() {}
    (app, home_cmd_rx, peer_cmd_rx)
}

/// The one share request among `commands`.
fn share_request(commands: &[CtrlCmd]) -> (u64, IpAddr, Vec<FilesystemTrackRef>) {
    commands
        .iter()
        .find_map(|command| match command {
            CtrlCmd::ShareFilesystemTracks { op, addr, tracks } => {
                Some((*op, *addr, tracks.clone()))
            }
            _ => None,
        })
        .expect("the Client asks the local Owner to share the track")
}

/// The Filesystem items of the one replacement among `commands`.
fn replaced_items(commands: &[CtrlCmd]) -> Vec<FilesystemQueueItem> {
    commands
        .iter()
        .find_map(|command| match command {
            CtrlCmd::UnifiedQueueReplace { slots, .. } => Some(
                slots
                    .iter()
                    .filter_map(|slot| match &slot.item {
                        QueueItem::Filesystem(item) => Some((**item).clone()),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .expect("the replacement reaches the target owner")
}

/// Contract (spec `filesystem-playback` *A Client shares Filesystem tracks
/// before it sends them elsewhere*, scenario *Play to a connected peer*; design
/// D10): a replacement that leaves for a peer first gets a share from the local
/// Owner for each track this machine holds, naming the local address of the
/// link to that peer, and the peer receives the shared form.
#[test]
fn a_replacement_to_a_peer_carries_the_local_owners_shares() {
    let (mut app, home_cmd_rx, peer_cmd_rx) = app_with_peer();
    let tx = inject_home_events(&mut app);
    tx.send(PlayerEvent::FilesystemTracksShared {
        op: FIRST_OP,
        shares: vec![FilesystemShare {
            url: ANSWERED_SHARE.to_owned(),
        }],
    })
    .unwrap();

    app.replace_queue_on_owner(
        QueueTarget::current(QueueLink::Peer),
        vec![track(TRACK_PATH, None)],
        0,
        mbv_queue::QueueSource::Album,
    );

    let (_, addr, tracks) = share_request(&home_cmd_rx.try_iter().collect::<Vec<_>>());
    assert_eq!(
        tracks,
        vec![FilesystemTrackRef {
            library: FOLDER.to_owned(),
            path: TRACK_PATH.to_owned(),
        }],
        "the request names the track the peer cannot read itself"
    );
    assert_eq!(
        addr,
        IpAddr::V4(Ipv4Addr::LOCALHOST),
        "the address is the peer link's own, as every stand-in link reports it"
    );
    let items = replaced_items(&peer_cmd_rx.try_iter().collect::<Vec<_>>());
    assert_eq!(
        items.first().and_then(|item| item.share.clone()),
        Some(FilesystemShare {
            url: ANSWERED_SHARE.to_owned(),
        }),
        "the peer receives the shared form"
    );
}

/// Contract (spec `filesystem-playback` *A Client replaces an earlier share of
/// its own tracks*, scenario *A taken queue is handed off again*; design D10): a
/// track of this machine that already carries a share — the shape a taken queue
/// comes back in — gets a new one, because the earlier token can be dead and its
/// address wrong for this peer.
#[test]
fn a_hand_off_replaces_the_earlier_share_of_this_machines_track() {
    let (mut app, _home_cmd_rx, peer_cmd_rx) = app_with_peer();
    let tx = inject_home_events(&mut app);
    tx.send(PlayerEvent::FilesystemTracksShared {
        op: FIRST_OP,
        shares: vec![FilesystemShare {
            url: ANSWERED_SHARE.to_owned(),
        }],
    })
    .unwrap();

    app.queue_op(
        QueueTarget::current(QueueLink::Peer),
        mbv_remote_player::QueueOp::Replace {
            items: slots(vec![track(TRACK_PATH, Some(EARLIER_SHARE))]),
            start_idx: Some(0),
            source: mbv_queue::QueueSource::Unknown,
            start_position_secs: None,
            credentials: Vec::new(),
        },
    );

    let items = replaced_items(&peer_cmd_rx.try_iter().collect::<Vec<_>>());
    assert_eq!(
        items.first().and_then(|item| item.share.clone()),
        Some(FilesystemShare {
            url: ANSWERED_SHARE.to_owned(),
        }),
        "the new share replaces the earlier one"
    );
}

/// Contract (design D10): the cold start of a queue play builds its own
/// replacement, so it runs the share step on the same terms as an edit.
#[test]
fn a_cold_start_to_a_peer_carries_the_local_owners_shares() {
    let (mut app, home_cmd_rx, peer_cmd_rx) = app_with_peer();
    app.queue_for_link_mut(QueueLink::Peer)
        .adopt_queue_items(vec![track(TRACK_PATH, None)], 0);
    app.queue_owner_player(QueueLink::Peer)
        .remote()
        .update_status(|status| {
            status.active = false;
            status.queue_len = 1;
        });
    let tx = inject_home_events(&mut app);
    tx.send(PlayerEvent::FilesystemTracksShared {
        op: FIRST_OP,
        shares: vec![FilesystemShare {
            url: ANSWERED_SHARE.to_owned(),
        }],
    })
    .unwrap();

    app.dispatch_queue_play_cursor(0);

    assert_eq!(
        share_request(&home_cmd_rx.try_iter().collect::<Vec<_>>()).2,
        vec![FilesystemTrackRef {
            library: FOLDER.to_owned(),
            path: TRACK_PATH.to_owned(),
        }],
        "the cold start shares before it submits"
    );
    let items = replaced_items(&peer_cmd_rx.try_iter().collect::<Vec<_>>());
    assert_eq!(
        items.first().and_then(|item| item.share.clone()),
        Some(FilesystemShare {
            url: ANSWERED_SHARE.to_owned(),
        }),
        "the peer receives the shared form"
    );
}

/// Contract (spec `filesystem-playback` *A Client shares Filesystem tracks
/// before it sends them elsewhere*, scenario *The local Owner cannot share*;
/// design D10): a refusal from the local Owner sends nothing to the peer and
/// reports the track by name.
#[test]
fn a_refused_share_sends_nothing_to_the_peer() {
    let (mut app, home_cmd_rx, peer_cmd_rx) = app_with_peer();
    let tx = inject_home_events(&mut app);
    tx.send(PlayerEvent::FilesystemShareRejected {
        op: FIRST_OP,
        library: FOLDER.to_owned(),
        path: TRACK_PATH.to_owned(),
        reason: FilesystemShareRejection::Unreadable,
    })
    .unwrap();

    app.replace_queue_on_owner(
        QueueTarget::current(QueueLink::Peer),
        vec![track(TRACK_PATH, None)],
        0,
        mbv_queue::QueueSource::Album,
    );

    assert_eq!(
        share_request(&home_cmd_rx.try_iter().collect::<Vec<_>>())
            .2
            .len(),
        1,
        "the Client asked for the share it was refused"
    );
    assert_eq!(
        peer_cmd_rx.try_iter().count(),
        0,
        "the peer receives no queue edit"
    );
    assert_eq!(
        app.newest_toast_text(),
        "Couldn't share \"One\" with the peer"
    );
}

/// Contract (design D10): an Owner that never answers leaves the submission
/// unshared, reported by track name. The bound is zero, so the wait cannot
/// sleep.
#[test]
fn an_unanswered_share_sends_nothing_to_the_peer() {
    let (mut app, _home_cmd_rx, peer_cmd_rx) = app_with_peer();
    let _empty_home_events = inject_home_events(&mut app);
    let mut operation = mbv_remote_player::QueueOp::Replace {
        items: slots(vec![track(TRACK_PATH, None)]),
        start_idx: Some(0),
        source: mbv_queue::QueueSource::Unknown,
        start_position_secs: None,
        credentials: Vec::new(),
    };

    let shared = app.share_filesystem_items_with_bound(
        &mut operation,
        QueueLink::Peer,
        std::time::Duration::ZERO,
    );

    assert!(shared.is_err(), "an unanswered request shares nothing");
    assert_eq!(
        peer_cmd_rx.try_iter().count(),
        0,
        "the peer receives nothing"
    );
    assert_eq!(
        app.newest_toast_text(),
        "Couldn't share \"One\": the local Owner did not answer"
    );
}

/// Contract (PR 1174 review; spec `ctrl-protocol`, scenario *Client sends to an
/// owner without the capability*): a Filesystem item sent to a Player owner
/// that did not negotiate `filesystem-queue` is refused with the toast, and
/// nothing is sent: no share request to the local Owner and no edit to the peer.
#[test]
fn a_filesystem_replacement_to_an_owner_without_filesystem_queue_sends_nothing() {
    let (mut app, home_cmd_rx, peer_cmd_rx) = app_with_peer_admitting(false);
    let _empty_home_events = inject_home_events(&mut app);

    app.replace_queue_on_owner(
        QueueTarget::current(QueueLink::Peer),
        vec![track(TRACK_PATH, None)],
        0,
        mbv_queue::QueueSource::Album,
    );

    assert_eq!(
        home_cmd_rx.try_iter().count(),
        0,
        "the local Owner receives no share request"
    );
    assert_eq!(
        peer_cmd_rx.try_iter().count(),
        0,
        "the peer receives no queue edit"
    );
    assert_eq!(
        app.newest_toast_text(),
        "This Player owner cannot play Filesystem tracks"
    );
}

/// Contract (design D10): an edit to the local Owner needs no share, because
/// that Owner reads the file from its own disk.
#[test]
fn an_edit_to_the_local_owner_sends_no_share_request() {
    let (mut app, home_cmd_rx) = app_with_sharing_owner();

    app.replace_queue_on_owner(
        QueueTarget::current(QueueLink::Local),
        vec![track(TRACK_PATH, None)],
        0,
        mbv_queue::QueueSource::Album,
    );

    let commands: Vec<CtrlCmd> = home_cmd_rx.try_iter().collect();
    assert_eq!(
        commands
            .iter()
            .filter(|command| matches!(command, CtrlCmd::ShareFilesystemTracks { .. }))
            .count(),
        0,
        "the local Owner shares nothing for itself"
    );
    assert!(
        commands
            .iter()
            .any(|command| matches!(command, CtrlCmd::UnifiedQueueReplace { .. })),
        "the replacement still reaches the local Owner"
    );
}
