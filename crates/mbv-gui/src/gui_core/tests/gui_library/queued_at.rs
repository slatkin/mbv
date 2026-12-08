//! The drop's re-anchor (`gui-native-drag-and-drop` design D11): a Library
//! List drop resolves the row's own Enqueue and then names the slot the drop
//! painted, through `GuiLibraryCommand::queued_at`. Only the commands that
//! enqueue carry an anchor, so a drop can never do what the row's Enqueue
//! control would not do.

use super::*;
use mbv_ui_msg::QueueInsertAt;

/// The anchor a Queue drop's `Before` resolves to. `queued_at` re-points the
/// command and resolves nothing, so the slot need not be in any queue.
fn anchor() -> QueueInsertAt {
    QueueInsertAt::Before(mbv_queue::QueueSlotId::from_raw(7))
}

/// `queued_at` keeps the anchor for the five commands that enqueue and answers
/// `None` for the rest (design D11): a resolved play or list edit re-anchors to
/// nothing.
#[test]
fn queued_at_re_points_only_the_commands_that_enqueue() {
    let at = anchor();

    assert_eq!(
        GuiLibraryCommand::AddToQueue {
            item_id: "item-a".into(),
            at: QueueInsertAt::Tail,
        }
        .queued_at(at),
        Some(GuiLibraryCommand::AddToQueue {
            item_id: "item-a".into(),
            at,
        })
    );
    assert_eq!(
        GuiLibraryCommand::AddArtistToQueue {
            dest: MusicDestination::emby(0),
            album_ids: vec!["alb-a".into()],
            at: QueueInsertAt::Tail,
        }
        .queued_at(at),
        Some(GuiLibraryCommand::AddArtistToQueue {
            dest: MusicDestination::emby(0),
            album_ids: vec!["alb-a".into()],
            at,
        })
    );
    assert_eq!(
        GuiLibraryCommand::EnqueueMusic {
            dest: MusicDestination::emby(0),
            target: MusicRowTarget::Album("alb-a".into()),
            at: QueueInsertAt::Tail,
        }
        .queued_at(at),
        Some(GuiLibraryCommand::EnqueueMusic {
            dest: MusicDestination::emby(0),
            target: MusicRowTarget::Album("alb-a".into()),
            at,
        })
    );
    assert_eq!(
        GuiLibraryCommand::HomeRow {
            verb: GuiRowVerb::Queue(QueueInsertAt::Tail),
            row: GuiHomeRowId::Continue("item-a".into()),
        }
        .queued_at(at),
        Some(GuiLibraryCommand::HomeRow {
            verb: GuiRowVerb::Queue(at),
            row: GuiHomeRowId::Continue("item-a".into()),
        })
    );
    assert_eq!(
        GuiLibraryCommand::Row {
            dest: GuiRowDestination::Emby { lib_idx: 0 },
            verb: GuiRowVerb::Queue(QueueInsertAt::Tail),
            id: "item-a".into(),
        }
        .queued_at(at),
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Emby { lib_idx: 0 },
            verb: GuiRowVerb::Queue(at),
            id: "item-a".into(),
        })
    );
    assert_eq!(
        GuiLibraryCommand::Play {
            item_id: "item-a".into(),
        }
        .queued_at(at),
        None,
        "a command that replaces the queue names no insertion point"
    );
}
