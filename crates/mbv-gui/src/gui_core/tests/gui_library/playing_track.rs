//! The playing Music track's identity: the Music hero's tracklist marks the row
//! whose id the playhead's queue item names, whichever Service the track
//! belongs to. A Subsonic track once named no row, so its tracklist painted no
//! playing mark.

use super::*;
use mbv_queue::{
    AudiobookshelfItem, AudiobookshelfQueueItem, QueueItem, QueueItemContentId, SubsonicQueueItem,
};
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

fn podcast_episode(show_id: &str, episode_id: &str) -> QueueItem {
    QueueItem::Audiobookshelf(AudiobookshelfItem::Episode(AudiobookshelfQueueItem {
        library_item_id: show_id.into(),
        episode_id: episode_id.into(),
        title: "Episode 1".into(),
        show_title: Some("Show".into()),
        author: None,
        description: None,
        duration_ticks: Some(600 * mbv_emby_model::TICKS_PER_SECOND as u64),
        pub_date_secs: None,
        position_ticks: 0,
        played: false,
        is_finished: false,
        cover_path: None,
    }))
}

/// The playhead marks name the content identity of the item at the active slot
/// across Emby, Subsonic, and Audiobookshelf, and none while idle.
#[rstest]
#[case::an_emby_track(true, emby_track("trk-1"), Some(QueueItemContentId::Emby("trk-1".into())))]
#[case::a_subsonic_track(
    true,
    QueueItem::Subsonic(Box::new(subsonic_track("sub-1"))),
    Some(QueueItemContentId::Subsonic {
        library_id: "lib-sub".into(),
        track_id: "sub-1".into(),
    })
)]
#[case::a_podcast_episode(
    true,
    podcast_episode("show-1", "ep-1"),
    Some(QueueItemContentId::Audiobookshelf {
        library_item_id: "show-1".into(),
        episode_id: "ep-1".into(),
    })
)]
#[case::an_idle_playhead(false, emby_track("trk-1"), None)]
fn the_playhead_marks_name_the_playing_item(
    #[case] active: bool,
    #[case] item: QueueItem,
    #[case] expected: Option<QueueItemContentId>,
) {
    let mut app = make_app_stub();
    app.adopt_playing_queue_items_with_active_for_test(vec![item], 0, 0);
    app.edit_player_status_for_test(|status| {
        status.active = active;
        status.current_idx = 0;
    });

    let marks = crate::gui_core::gui_library::marks::playhead_marks(&app);

    assert_eq!(marks.playing_item, expected);
}
