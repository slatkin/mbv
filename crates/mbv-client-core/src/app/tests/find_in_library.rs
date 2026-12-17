//! Domain resolution tests for unified "Find in Library" (`find.rs` &
//! `FindInLibraryRequest::from_queue_item`).

use super::*;
use crate::app::dispatch::library::browse::{EmbyLibraryMeta, resolve_emby_find_target};
use crate::app::state::events::LibraryFindTarget;
use mbv_queue::{
    AudiobookshelfBookQueueItem, AudiobookshelfItem, AudiobookshelfQueueItem, FeedEntry, QueueItem,
    ServiceKind, SubsonicQueueItem, TwitchItem,
};
use mbv_ui_model::context_menu::FindInLibraryRequest;

fn libs() -> Vec<EmbyLibraryMeta> {
    vec![
        EmbyLibraryMeta {
            idx: 0,
            id: "lib-movies".into(),
            collection_type: "movies".into(),
            is_feed_home_video: false,
            implicit_music_group: false,
        },
        EmbyLibraryMeta {
            idx: 1,
            id: "lib-tv".into(),
            collection_type: "tvshows".into(),
            is_feed_home_video: false,
            implicit_music_group: false,
        },
        EmbyLibraryMeta {
            idx: 2,
            id: "lib-music".into(),
            collection_type: "music".into(),
            is_feed_home_video: false,
            implicit_music_group: false,
        },
        EmbyLibraryMeta {
            idx: 3,
            id: "lib-hv".into(),
            collection_type: "homevideos".into(),
            is_feed_home_video: true,
            implicit_music_group: false,
        },
    ]
}

fn ancestor(id: &str, item_type: &str) -> EmbyItem {
    let mut item = make_item(id, item_type);
    item.id = id.into();
    item
}

#[test]
fn emby_episode_resolves_series_season_and_episode() {
    let mut ep = make_item("Pilot", "Episode");
    ep.id = "ep-1".into();
    ep.series_id = "ser-1".into();
    ep.parent_id = "sea-1".into();
    let chain = [
        ancestor("sea-1", "Season"),
        ancestor("ser-1", "Series"),
        ancestor("lib-tv", "CollectionFolder"),
        ancestor("root", "AggregateFolder"),
    ];

    let target =
        resolve_emby_find_target(&ep, "Episode", Some(&chain), &libs()).expect("episode resolves");

    assert_eq!(
        target,
        LibraryFindTarget::EmbyTv {
            lib_idx: 1,
            series_id: "ser-1".into(),
            season_id: Some("sea-1".into()),
            episode_id: Some("ep-1".into()),
        }
    );
}

#[test]
fn emby_audio_resolves_group_album_and_track() {
    let mut track = make_item("Track 1", "Audio");
    track.id = "tr-1".into();
    track.album_id = "alb-1".into();
    let chain = [
        ancestor("alb-1", "MusicAlbum"),
        ancestor("grp-rock", "Folder"),
        ancestor("lib-music", "CollectionFolder"),
        ancestor("root", "AggregateFolder"),
    ];

    let target =
        resolve_emby_find_target(&track, "Audio", Some(&chain), &libs()).expect("track resolves");

    assert_eq!(
        target,
        LibraryFindTarget::Music {
            service: ServiceKind::Emby,
            lib_idx: 2,
            group_id: Some("grp-rock".into()),
            artist_id: None,
            artist_name: None,
            album_id: Some("alb-1".into()),
            track_id: Some("tr-1".into()),
        }
    );
}

#[test]
fn emby_music_artist_resolves_to_music_target_without_collection_ancestor() {
    let mut artist = make_item("Miles Davis", "MusicArtist");
    artist.id = "art-1".into();

    let target =
        resolve_emby_find_target(&artist, "MusicArtist", None, &libs()).expect("artist resolves");

    assert_eq!(
        target,
        LibraryFindTarget::Music {
            service: ServiceKind::Emby,
            lib_idx: 2,
            group_id: None,
            artist_id: Some("art-1".into()),
            artist_name: Some("Miles Davis".into()),
            album_id: None,
            track_id: None,
        }
    );
}

#[test]
fn emby_homevideo_resolves_its_top_folder() {
    let mut video = make_item("Clip", "Video");
    video.id = "vid-1".into();
    video.parent_id = "sub-2026".into();
    let chain = [
        ancestor("sub-2026", "Folder"),
        ancestor("chan-a", "Folder"),
        ancestor("lib-hv", "CollectionFolder"),
        ancestor("root", "AggregateFolder"),
    ];

    let target = resolve_emby_find_target(&video, "Video", Some(&chain), &libs())
        .expect("homevideo resolves");

    assert_eq!(
        target,
        LibraryFindTarget::EmbyHomevideo {
            lib_idx: 3,
            folder_id: Some("chan-a".into()),
            item_id: "vid-1".into(),
        }
    );
}

#[test]
fn from_queue_item_covers_every_library_backed_service_and_omits_twitch() {
    let mut audio = make_item("Song", "Audio");
    audio.id = "tr-1".into();
    assert_eq!(
        FindInLibraryRequest::from_queue_item(&QueueItem::Emby(Box::new(audio))),
        Some(FindInLibraryRequest::Emby {
            item_id: "tr-1".into(),
            item_type: "Audio".into(),
        })
    );
    let sub = SubsonicQueueItem {
        library_id: "f-1".into(),
        group_id: "g-1".into(),
        album_id: "al-1".into(),
        track_id: "t-1".into(),
        title: "Song".into(),
        artist: String::new(),
        album: String::new(),
        cover_id: None,
        suffix: Some("flac".into()),
        duration_secs: 0,
    };
    assert_eq!(
        FindInLibraryRequest::from_queue_item(&QueueItem::Subsonic(Box::new(sub))),
        Some(FindInLibraryRequest::Subsonic {
            library_id: "f-1".into(),
            group_id: "g-1".into(),
            album_id: "al-1".into(),
            track_id: "t-1".into(),
        })
    );
    let book = AudiobookshelfBookQueueItem {
        library_item_id: "bk-1".into(),
        title: "Book".into(),
        author: None,
        duration_ticks: None,
        position_ticks: 0,
        played: false,
        is_finished: false,
        cover_path: None,
    };
    assert_eq!(
        FindInLibraryRequest::from_queue_item(&QueueItem::Audiobookshelf(
            AudiobookshelfItem::Book(book)
        )),
        Some(FindInLibraryRequest::AudiobookshelfBook {
            library_item_id: "bk-1".into(),
        })
    );
    let pod = AudiobookshelfQueueItem {
        library_item_id: "sh-1".into(),
        episode_id: "ep-1".into(),
        title: "Ep".into(),
        show_title: None,
        author: None,
        description: None,
        duration_ticks: None,
        position_ticks: 0,
        played: false,
        pub_date_secs: None,
        is_finished: false,
        cover_path: None,
    };
    assert_eq!(
        FindInLibraryRequest::from_queue_item(&QueueItem::Audiobookshelf(
            AudiobookshelfItem::Episode(pod)
        )),
        Some(FindInLibraryRequest::AudiobookshelfPodcast {
            library_item_id: "sh-1".into(),
            episode_id: "ep-1".into(),
        })
    );
    let feed = FeedEntry {
        guid: "g-1".into(),
        title: "Entry".into(),
        enclosure_url: None,
        link: None,
        mime_type: None,
        duration_ticks: None,
        pub_date_secs: None,
        feed_kind: None,
        feed_id: Some("https://example.com/feed.xml".into()),
        position_ticks: 0,
        played: false,
    };
    assert_eq!(
        FindInLibraryRequest::from_queue_item(&QueueItem::Feed(feed)),
        Some(FindInLibraryRequest::Feed {
            feed_url: "https://example.com/feed.xml".into(),
            guid: "g-1".into(),
        })
    );
    let twitch = TwitchItem {
        url: "https://twitch.tv/demo".into(),
        title: "demo".into(),
    };
    assert_eq!(
        FindInLibraryRequest::from_queue_item(&QueueItem::Twitch(twitch)),
        None
    );
}
