//! The Queue row projection's per-kind display facts (add-subsonic-service
//! task 6.2): a row paints the item's own title and the length its provider
//! reported, and a music track carries no progress.

use mbv_queue::{QueueItem, QueueSlot, QueueSlotId, SubsonicQueueItem};
use mbv_ui_model::media_list::{MediaKind, MediaListRow, MediaSemanticState};
use mbv_ui_model::playback::PlaybackState;
use mbv_ui_model::queue_rows::queue_media_row;

/// One Subsonic track slot with a known length.
fn subsonic_slot() -> QueueSlot {
    QueueSlot {
        slot_id: QueueSlotId::from_raw(1),
        item: QueueItem::Subsonic(Box::new(SubsonicQueueItem {
            library_id: "library-1".to_owned(),
            group_id: String::new(),
            album_id: "album-1".to_owned(),
            track_id: "track-1".to_owned(),
            title: "Conformance Track".to_owned(),
            artist: "Conformance Artist".to_owned(),
            album: "Conformance Album".to_owned(),
            duration_secs: 185,
            cover_id: Some("cover-1".to_owned()),
            suffix: Some("flac".to_owned()),
        })),
    }
}

/// A Subsonic track's row paints the track's title and its server-reported
/// length, as a music row a resting queue paints as ordinary.
#[test]
fn a_subsonic_track_row_paints_its_title_and_length() {
    let row = queue_media_row(&subsonic_slot(), 0, PlaybackState::default(), None);
    let MediaListRow::Item {
        primary,
        duration,
        kind,
        semantic_state,
        ..
    } = row
    else {
        panic!("a queue slot always projects to an item row");
    };
    assert_eq!(primary, "Conformance Track");
    assert_eq!(duration.as_deref(), Some("3:05"));
    assert_eq!(kind, MediaKind::Music);
    assert_eq!(semantic_state, MediaSemanticState::Ordinary);
}
