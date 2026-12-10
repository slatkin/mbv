use super::*;

use mbv_ctrl::{CtrlCmd, CtrlCompatibility};
use mbv_queue::{AudiobookshelfItem, AudiobookshelfQueueItem};
use mbv_remote_player::RemotePlayer;

fn proxy_audiobookshelf_item() -> QueueItem {
    QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(AudiobookshelfQueueItem {
        library_item_id: "show-1".into(),
        episode_id: "episode-1".into(),
        title: "Episode 1".into(),
        show_title: None,
        author: None,
        description: None,
        duration_ticks: Some(100),
        position_ticks: 0,
        played: false,
        pub_date_secs: None,
        is_finished: false,
        cover_path: None,
    }))
}

fn capability_abs_disabled() -> CtrlCompatibility {
    let mut compat = CtrlCompatibility::current();
    compat.set(mbv_ctrl::CTRL_CAP_ABS_QUEUE, false);
    compat.set(mbv_ctrl::CTRL_CAP_ABS_BOOK_QUEUE, false);
    compat
}

#[test]
fn capable_ctrl_owner_admits_audiobookshelf_and_forwards_commands() {
    let (remote, _event_rx, cmd_rx) = RemotePlayer::stub_with_command_rx(vec![], 0);
    let proxy = PlayerProxy::from_remote(remote, false);

    let paired = |item: QueueItem| ExecSlot {
        slot_id: QueueSlotId::from_raw(900),
        item,
    };
    assert!(proxy.can_admit_audiobookshelf());
    assert!(proxy.submit_queue_slots(
        vec![paired(proxy_audiobookshelf_item())],
        0,
        mbv_queue::QueueSource::Unknown,
        Vec::new(),
    ));
    assert!(matches!(
        cmd_rx.recv().unwrap(),
        CtrlCmd::UnifiedQueueReplace { .. }
    ));
}

#[test]
fn owner_audio_only_reflects_remote_capability() {
    let (mut remote, _event_rx, _cmd_rx) = RemotePlayer::stub_with_command_rx(vec![], 0);
    assert!(!PlayerProxy::from_remote(remote.clone(), false).owner_is_audio_only());
    let mut compatibility = mbv_ctrl::CtrlCompatibility::current();
    compatibility.set(mbv_ctrl::CTRL_CAP_AUDIO_ONLY, true);
    remote.set_ctrl_compatibility_for_test(compatibility);
    assert!(PlayerProxy::from_remote(remote, false).owner_is_audio_only());
}

#[test]
fn incapable_peer_rejects_audiobookshelf_without_command_or_queue_mutation() {
    let (mut remote, _event_rx, cmd_rx) = RemotePlayer::stub_with_command_rx(vec![], 0);
    remote.set_ctrl_compatibility_for_test(capability_abs_disabled());
    let proxy = PlayerProxy::from_remote(remote, false);

    let paired = |item: QueueItem| ExecSlot {
        slot_id: QueueSlotId::from_raw(900),
        item,
    };
    assert!(!proxy.can_admit_audiobookshelf());
    assert!(!proxy.submit_queue_slots(
        vec![paired(proxy_audiobookshelf_item())],
        0,
        mbv_queue::QueueSource::Unknown,
        Vec::new(),
    ));
    cmd_rx.try_recv().unwrap_err();
}

#[test]
fn shuffle_queue_sends_the_shuffle_command_only_to_a_capable_owner() {
    // An owner without the `queue-shuffle` capability gets nothing (design
    // D4): the menu hides the entry instead of sending an unknown command.
    let (mut remote, _event_rx, cmd_rx) = RemotePlayer::stub_with_command_rx(vec![], 0);
    let proxy = PlayerProxy::from_remote(remote.clone(), false);
    assert!(!proxy.supports_queue_shuffle());
    proxy.shuffle_queue(None);
    cmd_rx.try_recv().unwrap_err();

    let mut compatibility = CtrlCompatibility::current();
    compatibility.set(mbv_ctrl::CTRL_CAP_QUEUE_SHUFFLE, true);
    remote.set_ctrl_compatibility_for_test(compatibility);
    let proxy = PlayerProxy::from_remote(remote, false);
    assert!(proxy.supports_queue_shuffle());
    proxy.shuffle_queue(None);
    assert!(matches!(
        cmd_rx.recv().unwrap(),
        CtrlCmd::UnifiedQueueShuffle {
            op: None,
            queue: None
        }
    ));
}
