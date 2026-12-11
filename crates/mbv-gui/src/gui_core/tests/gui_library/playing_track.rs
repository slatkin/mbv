//! The playing Music track's identity: the Music hero's tracklist marks the row
//! whose id the playhead's queue item names, whichever Service the track
//! belongs to. A Subsonic track once named no row, so its tracklist painted no
//! playing mark.

use super::*;
use mbv_queue::{QueueItem, SubsonicQueueItem};
use rstest::rstest;

fn subsonic_track(track_id: &str) -> SubsonicQueueItem {
    SubsonicQueueItem {
        library_id: "lib-sub".into(),
        group_id: String::new(),
        album_id: "album-1".into(),
        track_id: track_id.into(),
        title: "Opener".into(),
        artist: "Artist".into(),
        album: "Album".into(),
        duration_secs: 200,
        cover_id: None,
        suffix: None,
    }
}

fn emby_track(track_id: &str) -> QueueItem {
    let mut item = make_item("Opener", "Audio");
    item.id = track_id.into();
    QueueItem::Emby(Box::new(item))
}

/// The playhead marks name the id of the Emby or Subsonic track at the active
/// slot, and none while idle.
#[rstest]
#[case::an_emby_track(true, emby_track("trk-1"), Some("trk-1"))]
#[case::a_subsonic_track(
    true,
    QueueItem::Subsonic(Box::new(subsonic_track("sub-1"))),
    Some("sub-1")
)]
#[case::an_idle_playhead(false, emby_track("trk-1"), None)]
fn the_playhead_marks_name_the_playing_music_track(
    #[case] active: bool,
    #[case] item: QueueItem,
    #[case] expected: Option<&str>,
) {
    let mut app = make_app_stub();
    app.adopt_playing_queue_items_with_active_for_test(vec![item], 0, 0);
    app.edit_player_status_for_test(|status| {
        status.active = active;
        status.current_idx = 0;
    });

    let marks = crate::gui_core::gui_library::marks::playhead_marks(&app);

    assert_eq!(marks.music_track.as_deref(), expected);
}
