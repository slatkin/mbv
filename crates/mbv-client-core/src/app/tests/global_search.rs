//! Global Search's per-Service answers (`expand-global-search-services` task
//! 3.3): the Feeds match the core computes in memory, and the layout rules each
//! Remote Service's answer is read by.
//!
//! The Remote Services' mappers are pure, so these tests drive them with the
//! answers a server would send and assert the rows a user would see. No thread,
//! socket, or `App` stands behind them; the multi-folder and multi-library walks
//! take the request itself as a closure, so a failing folder or library is one
//! the test decides to fail.

use super::*;
use crate::app::dispatch::library::search::global::{
    CachedPodcastEpisode, MAX_HITS_PER_SERVICE, map_audiobookshelf_search_hits,
    map_emby_search_hits, map_subsonic_search2_hits, search_audiobookshelf_libraries,
    search_subsonic_folders,
};
use mbv_audiobookshelf::{
    AudiobookshelfBook, AudiobookshelfDownloadedEpisode, AudiobookshelfError,
    AudiobookshelfFailureClass, AudiobookshelfSearchResults, AudiobookshelfShow,
};
use mbv_config::FeedSubscription;
use mbv_queue::FeedEntry;
use mbv_subsonic::{Search2Album, Search2Artist, Search2Song, SearchResult2, SubsonicError};
use mbv_ui_model::context_menu::FindInLibraryRequest;
use mbv_ui_model::search_sidebar::SearchService;

// ── Feeds ────────────────────────────────────────────────────────────────

fn feed_subscription(name: &str, url: &str) -> FeedSubscription {
    FeedSubscription {
        name: name.into(),
        url: url.into(),
        kind: mbv_queue::FeedKind::Audio,
    }
}

fn feed_entry(guid: &str, title: &str, pub_date_secs: Option<u64>) -> FeedEntry {
    FeedEntry {
        guid: guid.into(),
        title: title.into(),
        enclosure_url: None,
        link: None,
        mime_type: None,
        duration_ticks: None,
        pub_date_secs,
        feed_kind: None,
        feed_id: None,
        position_ticks: 0,
        played: false,
    }
}

/// An App whose Feeds tab holds `subscriptions` with one entry list each.
fn app_with_feeds(subscriptions: Vec<FeedSubscription>, entries: Vec<Vec<FeedEntry>>) -> App {
    let mut app = make_app_stub();
    app.feed_tab.subscriptions = subscriptions;
    app.feed_tab.entries = entries;
    app
}

fn feed_titles(hits: &[mbv_ui_model::search_sidebar::GlobalSearchHit]) -> Vec<&str> {
    hits.iter().map(|hit| hit.title.as_str()).collect()
}

/// Contract (design D3): a matching subscription answers before any entry does,
/// because the Feed itself is what a user looking for it means.
#[test]
fn feed_search_lists_matching_subscriptions_first() {
    let app = app_with_feeds(
        vec![
            feed_subscription("News", "https://example.test/news"),
            feed_subscription("Tech Talk", "https://example.test/tech"),
        ],
        vec![
            vec![
                feed_entry("n1", "Rust weekly", Some(100)),
                feed_entry("n2", "Old news", Some(50)),
            ],
            vec![feed_entry("t1", "Rust release", Some(300))],
        ],
    );

    let hits = app.search_feeds_in_memory("news");

    assert_eq!(feed_titles(&hits), ["News", "Rust weekly", "Old news"]);
    assert_eq!(
        hits[0].target,
        FindInLibraryRequest::FeedSubscription {
            feed_url: "https://example.test/news".into(),
        }
    );
    assert_eq!(hits[0].subtitle.as_deref(), Some("Feed"));
    assert_eq!(
        hits[1].target,
        FindInLibraryRequest::Feed {
            feed_url: "https://example.test/news".into(),
            guid: "n1".into(),
        }
    );
    assert_eq!(hits[1].subtitle.as_deref(), Some("Entry · News"));
    assert!(hits.iter().all(|hit| hit.service == SearchService::Feeds));
}

/// Contract (design D3): entries answer newest-first across every subscription,
/// and an entry with no publish date sorts last.
#[test]
fn feed_entries_answer_newest_first_with_undated_last() {
    let app = app_with_feeds(
        vec![
            feed_subscription("News", "https://example.test/news"),
            feed_subscription("Tech Talk", "https://example.test/tech"),
        ],
        vec![
            vec![
                feed_entry("old", "Old news", Some(50)),
                feed_entry("undated", "Undated news", None),
            ],
            vec![feed_entry("new", "Newest news", Some(300))],
        ],
    );

    let hits = app.search_feeds_in_memory("news");

    // The one subscription match leads; the entries follow newest-first.
    assert_eq!(
        hits.iter()
            .skip(1)
            .map(|hit| hit.title.as_str())
            .collect::<Vec<_>>(),
        ["Newest news", "Old news", "Undated news"]
    );
}

/// Contract (design D3): the match is a case-insensitive substring match on the
/// trimmed query, and it covers the subscription URL as well as its name.
#[test]
fn feed_search_matches_trimmed_case_insensitively_including_urls() {
    let app = app_with_feeds(
        vec![
            feed_subscription("News", "https://example.test/news"),
            feed_subscription("Tech Talk", "https://example.test/tech"),
        ],
        Vec::new(),
    );

    assert_eq!(
        feed_titles(&app.search_feeds_in_memory("  TECH  ")),
        ["Tech Talk"]
    );
    assert_eq!(
        feed_titles(&app.search_feeds_in_memory("example.test/tech")),
        ["Tech Talk"]
    );
}

/// Contract (design D3): an empty query searches nothing, so a cleared search
/// box paints no row.
#[test]
fn feed_search_with_a_blank_query_answers_nothing() {
    let app = app_with_feeds(
        vec![feed_subscription("News", "https://example.test/news")],
        vec![vec![feed_entry("n1", "Rust weekly", Some(100))]],
    );

    assert_eq!(app.search_feeds_in_memory(""), Vec::new());
    assert_eq!(app.search_feeds_in_memory("   "), Vec::new());
}

/// Contract (design D3): one long subscription list answers at most a Service's
/// cap, so Feeds never crowds the other Services out of the dropdown.
#[test]
fn feed_search_is_capped_at_the_service_limit() {
    let subscriptions: Vec<FeedSubscription> = (0..MAX_HITS_PER_SERVICE + 5)
        .map(|index| {
            feed_subscription(
                &format!("News {index}"),
                &format!("https://example.test/{index}"),
            )
        })
        .collect();
    let app = app_with_feeds(subscriptions, Vec::new());

    let hits = app.search_feeds_in_memory("news");

    assert_eq!(hits.len(), MAX_HITS_PER_SERVICE);
    assert_eq!(hits[0].title, "News 0");
    assert_eq!(
        hits[MAX_HITS_PER_SERVICE - 1].title,
        format!("News {}", MAX_HITS_PER_SERVICE - 1)
    );
}

// ── Emby ─────────────────────────────────────────────────────────────────

fn emby_item(id: &str, name: &str, item_type: &str) -> mbv_emby_model::EmbyItem {
    let mut item = make_item(name, item_type);
    item.id = id.into();
    item
}

/// Contract (design D3): each navigable kind names itself and its context on the
/// second line, and a kind Find in Library cannot navigate to never answers.
#[test]
fn emby_search_hits_name_their_kind_and_context() {
    let mut episode = emby_item("ep-1", "Pilot", "Episode");
    episode.series_name = "Series A".into();
    let mut audio = emby_item("au-1", "So What", "Audio");
    audio.artist = "Miles Davis".into();
    let album = emby_item("al-1", "Kind of Blue", "MusicAlbum");
    let artist = emby_item("ar-1", "Miles Davis", "MusicArtist");

    let hits = map_emby_search_hits(vec![
        episode,
        audio,
        album,
        artist,
        emby_item("box-1", "Box set", "BoxSet"),
    ]);

    let subtitles: Vec<&str> = hits
        .iter()
        .filter_map(|hit| hit.subtitle.as_deref())
        .collect();
    assert_eq!(
        subtitles,
        ["Episode · Pilot", "Track · Miles Davis", "Album", "Artist"]
    );
    assert_eq!(hits[0].title, "Series A");
    assert_eq!(hits[0].key, "emby:ep-1");
    assert_eq!(
        hits[0].target,
        FindInLibraryRequest::Emby {
            item_id: "ep-1".into(),
            item_type: "Episode".into(),
        }
    );
}

// ── Subsonic ─────────────────────────────────────────────────────────────

fn search2_artist(id: &str, name: &str) -> Search2Artist {
    Search2Artist {
        id: id.into(),
        name: Some(name.into()),
    }
}

fn search2_album(
    id: &str,
    parent: Option<&str>,
    title: &str,
    artist: Option<&str>,
) -> Search2Album {
    Search2Album {
        id: id.into(),
        parent: parent.map(str::to_owned),
        title: Some(title.into()),
        album: None,
        artist: artist.map(str::to_owned),
    }
}

fn search2_song(id: &str, parent: Option<&str>, title: &str, artist: Option<&str>) -> Search2Song {
    Search2Song {
        id: id.into(),
        parent: parent.map(str::to_owned),
        title: Some(title.into()),
        album: None,
        artist: artist.map(str::to_owned),
    }
}

/// Contract (design D3): a root folder a `search2` matched is an album in the
/// album-only shape and never an artist, because the artist rows Find in
/// Library addresses are tag-voted display names.
#[test]
fn subsonic_root_folders_read_as_artists_only_where_the_shape_says_so() {
    let result = SearchResult2 {
        artist: vec![search2_artist("root-1", "Blue Train")],
        album: Vec::new(),
        song: Vec::new(),
    };

    let group_hits = map_subsonic_search2_hits("folder-a", false, "blue", &[], &result);
    assert!(
        group_hits.is_empty(),
        "a root folder is not an artist row: {group_hits:?}"
    );

    let album_only_hits = map_subsonic_search2_hits("folder-a", true, "blue", &[], &result);
    assert_eq!(album_only_hits.len(), 1);
    assert_eq!(album_only_hits[0].key, "sub:album:folder-a:root-1");
    assert_eq!(album_only_hits[0].title, "Blue Train");
    assert_eq!(album_only_hits[0].subtitle.as_deref(), Some("Album"));
    assert_eq!(
        album_only_hits[0].target,
        FindInLibraryRequest::Subsonic {
            library_id: "folder-a".into(),
            group_id: None,
            artist_name: None,
            album_id: Some("root-1".into()),
            track_id: None,
        }
    );
}

/// Contract (design D3): in the `["group", "album"]` shape an album is a folder
/// inside the group folder its `parent` names, and the album-only shape's disc
/// folders are never rows of their own.
#[test]
fn subsonic_album_rows_follow_the_folder_shape() {
    let result = SearchResult2 {
        artist: Vec::new(),
        album: vec![search2_album(
            "album-1",
            Some("group-1"),
            "Kind of Blue",
            Some("Miles Davis"),
        )],
        song: Vec::new(),
    };

    let group_hits = map_subsonic_search2_hits("folder-a", false, "kind", &[], &result);
    assert_eq!(group_hits.len(), 1);
    assert_eq!(group_hits[0].key, "sub:album:folder-a:album-1");
    assert_eq!(group_hits[0].title, "Kind of Blue");
    assert_eq!(
        group_hits[0].subtitle.as_deref(),
        Some("Album · Miles Davis")
    );
    assert_eq!(
        group_hits[0].target,
        FindInLibraryRequest::Subsonic {
            library_id: "folder-a".into(),
            group_id: Some("group-1".into()),
            artist_name: None,
            album_id: Some("album-1".into()),
            track_id: None,
        }
    );

    // The same answer is a disc folder in the album-only shape: no row.
    let album_only_hits = map_subsonic_search2_hits("folder-a", true, "kind", &[], &result);
    assert!(album_only_hits.is_empty(), "a disc folder is not an album");
}

/// Contract (design D3): artist rows are the tag-voted names the cache holds and
/// the `artist` tags the answer carries, once each case-insensitively.
#[test]
fn subsonic_artist_rows_come_from_tag_votes_and_tags() {
    let result = SearchResult2 {
        artist: Vec::new(),
        album: vec![search2_album(
            "album-1",
            Some("group-1"),
            "Kind of Blue",
            Some("Miles Davis"),
        )],
        song: vec![search2_song(
            "song-1",
            Some("album-1"),
            "So What",
            Some("Miles Davis Quintet"),
        )],
    };
    let cached = ["Miles Davis".to_owned(), "miles davis".to_owned()];

    let hits = map_subsonic_search2_hits("folder-a", false, "miles", &cached, &result);

    let artists: Vec<&mbv_ui_model::search_sidebar::GlobalSearchHit> = hits
        .iter()
        .filter(|hit| hit.subtitle.as_deref() == Some("Artist"))
        .collect();
    assert_eq!(artists.len(), 2, "artists: {artists:?}");
    assert_eq!(artists[0].title, "Miles Davis");
    assert_eq!(artists[0].key, "sub:artist:folder-a:miles davis");
    assert_eq!(
        artists[0].target,
        FindInLibraryRequest::Subsonic {
            library_id: "folder-a".into(),
            group_id: None,
            artist_name: Some("Miles Davis".into()),
            album_id: None,
            track_id: None,
        }
    );
    assert_eq!(artists[1].title, "Miles Davis Quintet");
}

/// Contract (design D3): a track's album is the folder it sits in, never the ID3
/// album id the folder view does not list.
#[test]
fn subsonic_track_rows_carry_the_folder_parent() {
    let result = SearchResult2 {
        artist: Vec::new(),
        album: Vec::new(),
        song: vec![search2_song(
            "song-1",
            Some("disc-2"),
            "So What",
            Some("Miles Davis"),
        )],
    };

    let hits = map_subsonic_search2_hits("folder-a", false, "so what", &[], &result);

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].key, "sub:track:folder-a:song-1");
    assert_eq!(hits[0].subtitle.as_deref(), Some("Track · Miles Davis"));
    assert_eq!(
        hits[0].target,
        FindInLibraryRequest::Subsonic {
            library_id: "folder-a".into(),
            group_id: None,
            artist_name: None,
            album_id: Some("disc-2".into()),
            track_id: Some("song-1".into()),
        }
    );
}

/// Contract (design D3): one folder's answer is capped at a Service's limit and
/// holds each row key once.
#[test]
fn subsonic_hits_are_capped_and_deduplicated() {
    let mut songs: Vec<Search2Song> = (0..MAX_HITS_PER_SERVICE + 5)
        .map(|index| search2_song(&format!("song-{index}"), None, "Track", None))
        .collect();
    songs.push(search2_song("song-0", None, "Track", None));
    let result = SearchResult2 {
        artist: Vec::new(),
        album: Vec::new(),
        song: songs,
    };

    let hits = map_subsonic_search2_hits("folder-a", false, "track", &[], &result);

    assert_eq!(hits.len(), MAX_HITS_PER_SERVICE);
    let keys: std::collections::HashSet<&str> = hits.iter().map(|hit| hit.key.as_str()).collect();
    assert_eq!(keys.len(), hits.len(), "every row key is unique");
}

/// Contract (design D3): one folder failing leaves the folders that answered in
/// the answer, so a single broken folder never empties the Service.
#[test]
fn subsonic_partial_failure_keeps_the_folders_that_answered() {
    let folders = vec![("broken".to_owned(), false), ("working".to_owned(), false)];
    let mut asked = Vec::new();

    let hits = search_subsonic_folders("so what", &folders, &[], |folder_id| {
        asked.push(folder_id.to_owned());
        if folder_id == "working" {
            return Ok(SearchResult2 {
                artist: Vec::new(),
                album: Vec::new(),
                song: vec![search2_song("song-1", Some("album-1"), "So What", None)],
            });
        }
        Err(SubsonicError::Malformed {
            detail: "boom".into(),
        })
    })
    .expect("one folder answered");

    assert_eq!(asked, ["broken", "working"]);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].key, "sub:track:working:song-1");
}

/// Contract (design D3): an unreachable server ends the walk at once, so the
/// remaining folders never stack one request bound each behind it.
#[test]
fn subsonic_unreachable_aborts_the_remaining_folders() {
    let folders = vec![("first".to_owned(), false), ("second".to_owned(), false)];
    let mut asked = Vec::new();

    let result = search_subsonic_folders("so what", &folders, &[], |folder_id| {
        asked.push(folder_id.to_owned());
        Err(SubsonicError::Unreachable)
    });

    assert_eq!(
        result,
        Err(SubsonicError::Unreachable.to_string()),
        "the first failure is the answer"
    );
    assert_eq!(asked, ["first"]);
}

/// Contract (design D3): a rejected credential ends the walk at once too.
#[test]
fn subsonic_credential_rejection_aborts_the_remaining_folders() {
    let folders = vec![("first".to_owned(), false), ("second".to_owned(), false)];
    let mut asked = 0_usize;

    let result = search_subsonic_folders("so what", &folders, &[], |_folder_id| {
        asked += 1;
        Err(SubsonicError::CredentialRejected)
    });

    assert_eq!(
        result,
        Err(SubsonicError::CredentialRejected.to_string()),
        "a rejected credential is the answer"
    );
    assert_eq!(asked, 1);
}

// ── Audiobookshelf ───────────────────────────────────────────────────────

fn abs_book(id: &str, title: &str, author: Option<&str>) -> AudiobookshelfBook {
    AudiobookshelfBook {
        library_item_id: id.into(),
        updated_at_ms: 0,
        added_at_ms: None,
        title: title.into(),
        author_display: author.map(str::to_owned),
        author_sort_key: "author".into(),
        cover_path: None,
        duration_seconds: 0.0,
        narrator: None,
        published_year: None,
        genres: Vec::new(),
        description: None,
        series_name: None,
        chapters: Vec::new(),
        audio_files: Vec::new(),
    }
}

fn abs_show(id: &str, title: &str, num_episodes: Option<usize>) -> AudiobookshelfShow {
    AudiobookshelfShow {
        library_item_id: id.into(),
        title: title.into(),
        author: None,
        description: None,
        cover_path: None,
        updated_at_ms: 0,
        num_episodes,
    }
}

fn abs_episode(show_id: &str, episode_id: &str, title: &str) -> AudiobookshelfDownloadedEpisode {
    AudiobookshelfDownloadedEpisode {
        library_item_id: show_id.into(),
        episode_id: episode_id.into(),
        title: title.into(),
        description: None,
        published_at: None,
        duration_seconds: None,
    }
}

fn cached_episode(
    library_id: &str,
    show_title: &str,
    episode: AudiobookshelfDownloadedEpisode,
) -> CachedPodcastEpisode {
    CachedPodcastEpisode {
        library_id: library_id.into(),
        show_title: show_title.into(),
        episode,
    }
}

/// Contract (design D3): a podcast the server reports with no episode paints no
/// band in the Podcasts tree, so Global Search leaves it out; the books that
/// answered carry their own library.
#[test]
fn audiobookshelf_search_skips_podcasts_with_no_episode() {
    let results = AudiobookshelfSearchResults {
        books: vec![abs_book("book-1", "The Hobbit", Some("Tolkien"))],
        podcasts: vec![
            abs_show("show-empty", "Empty", Some(0)),
            abs_show("show-live", "Live", Some(4)),
            abs_show("show-unknown", "Unknown", None),
        ],
        episodes: Vec::new(),
    };

    let hits = map_audiobookshelf_search_hits("lib-a", &results, &[], MAX_HITS_PER_SERVICE);

    let titles: Vec<&str> = hits.iter().map(|hit| hit.title.as_str()).collect();
    assert_eq!(titles, ["The Hobbit", "Live", "Unknown"]);
    assert_eq!(hits[0].key, "abs:book:lib-a:book-1");
    assert_eq!(hits[0].subtitle.as_deref(), Some("Book · Tolkien"));
    assert_eq!(
        hits[0].target,
        FindInLibraryRequest::AudiobookshelfBook {
            library_id: Some("lib-a".into()),
            library_item_id: "book-1".into(),
        }
    );
    assert_eq!(
        hits[1].target,
        FindInLibraryRequest::AudiobookshelfPodcast {
            library_id: Some("lib-a".into()),
            library_item_id: "show-live".into(),
            episode_id: None,
        }
    );
}

/// Contract (design D3): a cached episode the server also answered lands once,
/// and a cached episode the server never indexed still answers -- both under the
/// identity the Podcasts tree and the progress map share.
#[test]
fn audiobookshelf_cached_episodes_merge_into_the_server_answer_once() {
    let results = AudiobookshelfSearchResults {
        books: Vec::new(),
        podcasts: vec![abs_show("show-1", "Show", Some(3))],
        episodes: vec![abs_episode("show-1", "ep-1", "Pilot")],
    };
    let cached = vec![
        cached_episode("lib-a", "Show", abs_episode("show-1", "ep-1", "Pilot")),
        cached_episode("lib-a", "Show", abs_episode("show-1", "ep-2", "Second")),
        cached_episode("lib-b", "Elsewhere", abs_episode("show-9", "ep-9", "Other")),
    ];

    let hits = map_audiobookshelf_search_hits("lib-a", &results, &cached, MAX_HITS_PER_SERVICE);

    let episodes: Vec<&mbv_ui_model::search_sidebar::GlobalSearchHit> = hits
        .iter()
        .filter(|hit| hit.key.starts_with("abs:ep:"))
        .collect();
    assert_eq!(episodes.len(), 2, "one hit per episode: {episodes:?}");
    assert_eq!(episodes[0].key, "abs:ep:lib-a:show-1:ep-1");
    assert_eq!(episodes[1].key, "abs:ep:lib-a:show-1:ep-2");
    assert_eq!(episodes[1].subtitle.as_deref(), Some("Episode · Show"));
    assert_eq!(
        episodes[1].target,
        FindInLibraryRequest::AudiobookshelfPodcast {
            library_id: Some("lib-a".into()),
            library_item_id: "show-1".into(),
            episode_id: Some("ep-2".into()),
        }
    );
}

/// Contract (design D3): one library's answer is capped at the Service's limit.
#[test]
fn audiobookshelf_hits_are_capped() {
    let results = AudiobookshelfSearchResults {
        books: (0..MAX_HITS_PER_SERVICE + 5)
            .map(|index| abs_book(&format!("book-{index}"), "Book", None))
            .collect(),
        podcasts: Vec::new(),
        episodes: Vec::new(),
    };

    let hits = map_audiobookshelf_search_hits("lib-a", &results, &[], MAX_HITS_PER_SERVICE);

    assert_eq!(hits.len(), MAX_HITS_PER_SERVICE);
    assert_eq!(hits[0].key, "abs:book:lib-a:book-0");
}

/// Contract (design D3): one library failing leaves the libraries that answered
/// in the answer, so a single broken library never empties the Service.
#[test]
fn audiobookshelf_partial_failure_keeps_the_libraries_that_answered() {
    let libraries = vec![
        ("lib-broken".to_owned(), "podcast".to_owned()),
        ("lib-working".to_owned(), "book".to_owned()),
    ];
    let mut asked = Vec::new();

    let hits = search_audiobookshelf_libraries(&libraries, &[], |library_id| {
        asked.push(library_id.to_owned());
        if library_id == "lib-working" {
            return Ok(AudiobookshelfSearchResults {
                books: vec![abs_book("book-1", "The Hobbit", None)],
                podcasts: Vec::new(),
                episodes: Vec::new(),
            });
        }
        Err(AudiobookshelfError::from_class(
            AudiobookshelfFailureClass::Server,
        ))
    })
    .expect("one library answered");

    assert_eq!(asked, ["lib-broken", "lib-working"]);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].key, "abs:book:lib-working:book-1");
}

/// Contract (design D3): an unavailable Service ends the walk at once, so the
/// remaining libraries never stack one request bound each behind it.
#[test]
fn audiobookshelf_unavailable_aborts_the_remaining_libraries() {
    let libraries = vec![
        ("lib-first".to_owned(), "book".to_owned()),
        ("lib-second".to_owned(), "book".to_owned()),
    ];
    let mut asked = 0_usize;

    let result = search_audiobookshelf_libraries(&libraries, &[], |_library_id| {
        asked += 1;
        Err(AudiobookshelfError::from_class(
            AudiobookshelfFailureClass::Unavailable,
        ))
    });

    assert_eq!(
        result,
        Err(AudiobookshelfError::from_class(AudiobookshelfFailureClass::Unavailable).to_string()),
        "an unavailable Service is the answer"
    );
    assert_eq!(asked, 1);
}
