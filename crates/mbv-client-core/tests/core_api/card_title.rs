//! The queue card's now-playing title parts per item kind
//! (add-subsonic-service task 6.2): a Subsonic track paints its own title with
//! its artist as the context part.

use mbv_client_core::make_app_stub;
use mbv_queue::{QueueItem, SubsonicQueueItem};

/// One queued Subsonic track with a title, an artist, and a length.
fn subsonic_item() -> QueueItem {
    QueueItem::Subsonic(Box::new(SubsonicQueueItem {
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
    }))
}

/// A Subsonic track's card paints the track's title, with its artist as the
/// context part.
#[test]
fn a_subsonic_track_card_paints_its_title_and_artist() {
    let app = make_app_stub();
    let parts = app.playback_title_parts(&subsonic_item());
    assert_eq!(parts.title.text, "Conformance Track");
    assert_eq!(
        parts.context.map(|context| context.text).as_deref(),
        Some("Conformance Artist")
    );
}
