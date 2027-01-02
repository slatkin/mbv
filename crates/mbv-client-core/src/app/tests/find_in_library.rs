//! Domain resolution tests for unified "Find in Library" (`find.rs` &
//! `FindInLibraryRequest::from_queue_item`).

use super::*;
use crate::app::dispatch::library::browse::{EmbyLibraryMeta, resolve_emby_find_target};
use crate::app::state::events::LibraryFindTarget;
use mbv_music_model::MusicService;
use mbv_queue::{
    AudiobookshelfBookQueueItem, AudiobookshelfItem, AudiobookshelfQueueItem, FeedEntry, QueueItem,
    SubsonicQueueItem, TwitchItem,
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
            service: MusicService::Emby,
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
            service: MusicService::Emby,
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
fn from_queue_item_names_the_emby_and_subsonic_items() {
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
            group_id: Some("g-1".into()),
            artist_name: None,
            album_id: Some("al-1".into()),
            track_id: Some("t-1".into()),
        })
    );
}

#[test]
fn from_queue_item_names_the_audiobookshelf_and_feed_items_and_omits_twitch() {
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
            library_id: None,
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
            library_id: None,
            library_item_id: "sh-1".into(),
            episode_id: Some("ep-1".into()),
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
        image_url: None,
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

/// One Audiobookshelf library the serving catalog lists.
fn abs_library(
    id: &str,
    name: &str,
    media_type: &str,
) -> mbv_audiobookshelf::AudiobookshelfLibrary {
    mbv_audiobookshelf::AudiobookshelfLibrary {
        id: id.into(),
        name: name.into(),
        media_type: media_type.into(),
    }
}

/// One configured Feed subscription.
fn feed_subscription(url: &str) -> mbv_config::FeedSubscription {
    mbv_config::FeedSubscription {
        name: "News".into(),
        url: url.into(),
        kind: mbv_queue::FeedKind::Audio,
    }
}

/// Contract (spec `item-library-navigation`, *Audiobooks, Podcasts, Homevideos,
/// and Feeds items find their rows*; design D4): a Global Search hit names its
/// library, so the match picks that library even when the book is loaded in
/// another one.
#[test]
fn an_audiobookshelf_book_find_prefers_the_library_the_request_names() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.push_audiobookshelf_book_library_for_test(abs_library("lib-books-a", "Books", "book"));
    app.push_audiobookshelf_book_library_for_test(abs_library("lib-books-b", "Books 2", "book"));
    app.seed_gui_abs_books_for_test(1, &[("bk-1", "Book", None, "book", 0.0, None)]);

    app.find_in_library(FindInLibraryRequest::AudiobookshelfBook {
        library_id: Some("lib-books-a".into()),
        library_item_id: "bk-1".into(),
    });

    assert_eq!(
        app.take_pending_library_find(),
        Some(LibraryFindTarget::AudiobookshelfBook {
            lib_idx: 0,
            library_item_id: "bk-1".into(),
        }),
        "the request's own library wins over the one that has the book loaded"
    );
    assert!(app.try_recv_lib_event().is_none());
}

/// Contract (spec `item-library-navigation`, *Audiobooks, Podcasts, Homevideos,
/// and Feeds items find their rows*): a Queue item's request names no library,
/// so the loaded catalog picks it.
#[test]
fn an_audiobookshelf_book_find_without_a_library_matches_the_loaded_catalog() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.push_audiobookshelf_book_library_for_test(abs_library("lib-books-a", "Books", "book"));
    app.push_audiobookshelf_book_library_for_test(abs_library("lib-books-b", "Books 2", "book"));
    app.seed_gui_abs_books_for_test(1, &[("bk-1", "Book", None, "book", 0.0, None)]);

    app.find_in_library(FindInLibraryRequest::AudiobookshelfBook {
        library_id: None,
        library_item_id: "bk-1".into(),
    });

    assert_eq!(
        app.take_pending_library_find(),
        Some(LibraryFindTarget::AudiobookshelfBook {
            lib_idx: 1,
            library_item_id: "bk-1".into(),
        }),
        "the library holding the book in its loaded catalog is the match"
    );
}

/// Design D4: a named library the catalog no longer lists is the
/// library-error path, not a landing in a different Audiobooks library.
#[test]
fn an_audiobookshelf_book_find_reports_a_library_that_is_gone() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.push_audiobookshelf_book_library_for_test(abs_library("lib-books-a", "Books", "book"));

    app.find_in_library(FindInLibraryRequest::AudiobookshelfBook {
        library_id: Some("lib-books-gone".into()),
        library_item_id: "bk-1".into(),
    });

    assert!(
        matches!(app.try_recv_lib_event(), Some(LibEvent::Error(_))),
        "a library the catalog no longer lists is the library-error path"
    );
    assert_eq!(
        app.take_pending_library_find(),
        None,
        "no target is held for a library that is gone"
    );
}

/// Contract (spec `item-library-navigation`, *Podcast show from Global Search
/// expands its show band*): a show-level hit names its library and carries no
/// episode.
#[test]
fn an_audiobookshelf_show_find_carries_no_episode() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.push_audiobookshelf_podcast_library_for_test(abs_library(
        "lib-pods-a",
        "Podcasts",
        "podcast",
    ));
    app.push_audiobookshelf_podcast_library_for_test(abs_library(
        "lib-pods-b",
        "Podcasts 2",
        "podcast",
    ));

    app.find_in_library(FindInLibraryRequest::AudiobookshelfPodcast {
        library_id: Some("lib-pods-b".into()),
        library_item_id: "show-1".into(),
        episode_id: None,
    });

    assert_eq!(
        app.take_pending_library_find(),
        Some(LibraryFindTarget::AudiobookshelfPodcast {
            lib_idx: 1,
            show_id: "show-1".into(),
            episode_id: None,
        }),
        "a show-level hit resolves the named library and no episode"
    );
    assert!(app.try_recv_lib_event().is_none());
}

/// Contract (spec `item-library-navigation`, *Feed subscription from Global
/// Search filters Feeds to that subscription*): the configured subscription
/// resolves on its own, with no entry to focus.
#[test]
fn a_feed_subscription_find_holds_the_subscription() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.push_feed_subscription_for_test(feed_subscription("https://example.test/feed"));

    app.find_in_library(FindInLibraryRequest::FeedSubscription {
        feed_url: "https://example.test/feed".into(),
    });

    assert_eq!(
        app.take_pending_library_find(),
        Some(LibraryFindTarget::FeedSubscription {
            feed_url: "https://example.test/feed".into(),
        })
    );
    assert!(app.try_recv_lib_event().is_none());
}

/// Contract (spec `item-library-navigation`, *Unresolvable items or missing
/// libraries raise the library error*): an unsubscribed feed is that path.
#[test]
fn an_unconfigured_feed_subscription_find_reports_the_library_error() {
    let _guard = crate::app::config::TestStateDirGuard::new();
    let mut app = make_app_stub();

    app.find_in_library(FindInLibraryRequest::FeedSubscription {
        feed_url: "https://example.test/gone".into(),
    });

    assert!(matches!(app.try_recv_lib_event(), Some(LibEvent::Error(_))));
    assert_eq!(app.take_pending_library_find(), None);
}
