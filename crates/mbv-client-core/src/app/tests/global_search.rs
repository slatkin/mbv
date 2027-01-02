//! Global Search's per-Service answers (`expand-global-search-services` task
//! 3.3): the Feeds match the core computes in memory, and the layout rules the
//! Emby and Audiobookshelf answers are read by. The Subsonic folder rules live
//! in `subsonic.rs`.
//!
//! The Remote Services' mappers are pure, so these tests drive them with the
//! answers a server would send and assert the rows a user would see. No thread,
//! socket, or `App` stands behind them; the multi-library walk takes the request
//! itself as a closure, so a failing library is one the test decides to fail.

use super::*;
use crate::app::dispatch::library::search::global::{
    CachedPodcastLibrary, EMBY_SEARCH_REQUEST_HITS, MAX_HITS_PER_SERVICE,
    map_audiobookshelf_search_hits, map_emby_search_hits, search_audiobookshelf_libraries,
};
use mbv_audiobookshelf::{
    AudiobookshelfBook, AudiobookshelfDownloadedEpisode, AudiobookshelfError,
    AudiobookshelfFailureClass, AudiobookshelfSearchResults, AudiobookshelfShow,
};
use mbv_config::FeedSubscription;
use mbv_queue::FeedEntry;
use mbv_ui_model::context_menu::FindInLibraryRequest;
use mbv_ui_model::search_sidebar::SearchService;

mod subsonic;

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
        image_url: None,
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
    assert_eq!(hits[0].subtitle, "Feed");
    assert_eq!(
        hits[1].target,
        FindInLibraryRequest::Feed {
            feed_url: "https://example.test/news".into(),
            guid: "n1".into(),
        }
    );
    assert_eq!(hits[1].subtitle, "Entry · News");
    assert!(hits.iter().all(|hit| hit.service() == SearchService::Feeds));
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

    let hits = map_emby_search_hits(
        vec![
            episode,
            audio,
            album,
            artist,
            emby_item("box-1", "Box set", "BoxSet"),
        ],
        "pilot",
    );

    let subtitles: Vec<&str> = hits.iter().map(|hit| hit.subtitle.as_str()).collect();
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

/// Contract (PR 1165 review): a track hit names the album its track sits on
/// before its artist, so one track title by one artist on two albums is two rows
/// a reader can tell apart.
#[test]
fn emby_track_hits_name_the_album_so_same_titled_tracks_differ() {
    let mut kind_of_blue = emby_item("au-1", "So What", "Audio");
    kind_of_blue.artist = "Miles Davis".into();
    kind_of_blue.album = "Kind of Blue".into();
    let mut bitches_brew = emby_item("au-2", "So What", "Audio");
    bitches_brew.artist = "Miles Davis".into();
    bitches_brew.album = "Bitches Brew".into();

    let hits = map_emby_search_hits(vec![kind_of_blue, bitches_brew], "so what");

    let subtitles: Vec<&str> = hits.iter().map(|hit| hit.subtitle.as_str()).collect();
    assert_eq!(
        subtitles,
        [
            "Track · Kind of Blue · Miles Davis",
            "Track · Bitches Brew · Miles Davis"
        ]
    );
}

/// One Emby search's answer at the size the request asks for, led by a full cap
/// of a kind Find in Library cannot navigate to: what a server sends back when
/// its top matches are all box sets.
fn emby_search_answer_led_by_non_navigable_kinds() -> Vec<mbv_emby_model::EmbyItem> {
    (0..EMBY_SEARCH_REQUEST_HITS)
        .map(|index| {
            if index < MAX_HITS_PER_SERVICE {
                emby_item(&format!("box-{index}"), "Box set", "BoxSet")
            } else {
                emby_item(&format!("movie-{index}"), "Movie", "Movie")
            }
        })
        .collect()
}

/// Contract (design D3, PR 1165 review): the navigable-type filter runs before
/// the Service's cap, so the request asks for more rows than the cap. Without
/// that, a query whose first `MAX_HITS_PER_SERVICE` matches are all a kind Find
/// in Library cannot navigate to paints an empty Emby group.
#[test]
fn emby_search_answers_navigable_hits_past_a_full_cap_of_other_kinds() {
    let hits = map_emby_search_hits(emby_search_answer_led_by_non_navigable_kinds(), "movie");

    assert_eq!(hits.len(), MAX_HITS_PER_SERVICE);
    assert_eq!(hits[0].key, format!("emby:movie-{MAX_HITS_PER_SERVICE}"));
}

/// Contract (bug: a show matched by name listed every episode of it): an episode
/// that is in the answer only because its series' name matched is no hit — the
/// show's own row is the answer — while an episode the query names itself keeps
/// its row.
#[test]
fn emby_search_drops_an_episode_its_series_name_alone_matched() {
    let show = emby_item("series-1", "The Expanse", "Series");
    let mut by_series = emby_item("ep-1", "Dulcinea", "Episode");
    by_series.series_name = "The Expanse".into();
    let mut by_own_name = emby_item("ep-2", "Expanse Rising", "Episode");
    by_own_name.series_name = "Another Show".into();

    let hits = map_emby_search_hits(vec![show, by_series, by_own_name], "expanse");

    let keys: Vec<&str> = hits.iter().map(|hit| hit.key.as_str()).collect();
    assert_eq!(keys, ["emby:series-1", "emby:ep-2"]);
}

/// Contract (design D3, PR 1165 review): an item the answer lists twice lands
/// once, so two rows never carry one `GuiRowKey`.
#[test]
fn emby_search_keeps_one_row_per_item() {
    let movie = emby_item("movie-1", "Blue Train", "Movie");

    let hits = map_emby_search_hits(vec![movie.clone(), movie], "blue");

    let keys: Vec<&str> = hits.iter().map(|hit| hit.key.as_str()).collect();
    assert_eq!(keys, ["emby:movie-1"]);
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

fn cached_library(
    library_id: &str,
    shows: &[(&str, &str)],
    episodes: Vec<AudiobookshelfDownloadedEpisode>,
) -> CachedPodcastLibrary {
    CachedPodcastLibrary {
        library_id: library_id.into(),
        shows: shows
            .iter()
            .map(|(id, title)| ((*id).into(), (*title).into()))
            .collect(),
        episodes,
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

    let hits = map_audiobookshelf_search_hits("lib-a", &results, &[]);

    let titles: Vec<&str> = hits.iter().map(|hit| hit.title.as_str()).collect();
    assert_eq!(titles, ["The Hobbit", "Live", "Unknown"]);
    assert_eq!(hits[0].key, "abs:book:lib-a:book-1");
    assert_eq!(hits[0].subtitle, "Book · Tolkien");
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
        cached_library(
            "lib-a",
            &[("show-1", "Show")],
            vec![
                abs_episode("show-1", "ep-1", "Pilot"),
                abs_episode("show-1", "ep-2", "Second"),
            ],
        ),
        cached_library(
            "lib-b",
            &[("show-9", "Elsewhere")],
            vec![abs_episode("show-9", "ep-9", "Other")],
        ),
    ];

    let hits = map_audiobookshelf_search_hits("lib-a", &results, &cached);

    let episodes: Vec<&mbv_ui_model::search_sidebar::GlobalSearchHit> = hits
        .iter()
        .filter(|hit| hit.key.starts_with("abs:ep:"))
        .collect();
    assert_eq!(episodes.len(), 2, "one hit per episode: {episodes:?}");
    assert_eq!(episodes[0].key, "abs:ep:lib-a:show-1:ep-1");
    assert_eq!(episodes[1].key, "abs:ep:lib-a:show-1:ep-2");
    assert_eq!(episodes[1].subtitle, "Episode · Show");
    assert_eq!(
        episodes[1].target,
        FindInLibraryRequest::AudiobookshelfPodcast {
            library_id: Some("lib-a".into()),
            library_item_id: "show-1".into(),
            episode_id: Some("ep-2".into()),
        }
    );
}

/// Contract (design D3, PR 1165 review): a server episode names its show by id
/// alone, so its subtitle reads the title the catalog holds for that show even
/// when the answer's own podcast list skipped the show — the episode's title
/// matched the query and the show's did not.
#[test]
fn audiobookshelf_server_episode_names_the_cached_show_title() {
    let results = AudiobookshelfSearchResults {
        books: Vec::new(),
        podcasts: Vec::new(),
        episodes: vec![abs_episode("show-1", "ep-1", "Pilot")],
    };
    let cached = vec![cached_library(
        "lib-a",
        &[("show-1", "The Show")],
        Vec::new(),
    )];

    let hits = map_audiobookshelf_search_hits("lib-a", &results, &cached);

    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].subtitle, "Episode · The Show");
}

/// Contract (design D3, PR 1165 review): the cached episodes merge newest first
/// with an undated episode last and the episode id breaking a tie, so the cache's
/// own `HashMap` order never reaches the rows.
#[test]
fn audiobookshelf_cached_episodes_merge_newest_first() {
    let mut newer = abs_episode("show-1", "ep-b", "Newer");
    newer.published_at = Some(2_000);
    let mut same_day = abs_episode("show-1", "ep-a", "Same day");
    same_day.published_at = Some(2_000);
    let mut older = abs_episode("show-1", "ep-old", "Older");
    older.published_at = Some(1_000);
    let undated = abs_episode("show-1", "ep-undated", "Undated");
    let cached = vec![cached_library(
        "lib-a",
        &[("show-1", "Show")],
        vec![undated, newer, older, same_day],
    )];
    let results = AudiobookshelfSearchResults {
        books: Vec::new(),
        podcasts: Vec::new(),
        episodes: Vec::new(),
    };

    let hits = map_audiobookshelf_search_hits("lib-a", &results, &cached);

    let keys: Vec<&str> = hits.iter().map(|hit| hit.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "abs:ep:lib-a:show-1:ep-a",
            "abs:ep:lib-a:show-1:ep-b",
            "abs:ep:lib-a:show-1:ep-old",
            "abs:ep:lib-a:show-1:ep-undated",
        ]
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

    let hits = map_audiobookshelf_search_hits("lib-a", &results, &[]);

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

/// Contract (design D3, PR 1165 review): a full cap in one library never ends
/// the walk, so a Books library answering the whole cap no longer hides the
/// Podcasts library's show. The merge shares the cap over both.
#[test]
fn audiobookshelf_a_full_first_library_does_not_hide_the_next() {
    let libraries = vec![
        ("lib-books".to_owned(), "book".to_owned()),
        ("lib-podcasts".to_owned(), "podcast".to_owned()),
    ];
    let mut asked = Vec::new();

    let hits = search_audiobookshelf_libraries(&libraries, &[], |library_id| {
        asked.push(library_id.to_owned());
        if library_id == "lib-podcasts" {
            return Ok(AudiobookshelfSearchResults {
                books: Vec::new(),
                podcasts: vec![abs_show("show-1", "Show", Some(3))],
                episodes: Vec::new(),
            });
        }
        Ok(AudiobookshelfSearchResults {
            books: (0..MAX_HITS_PER_SERVICE)
                .map(|index| abs_book(&format!("book-{index}"), "Book", None))
                .collect(),
            podcasts: Vec::new(),
            episodes: Vec::new(),
        })
    })
    .expect("both libraries answered");

    assert_eq!(asked, ["lib-books", "lib-podcasts"]);
    assert_eq!(hits.len(), MAX_HITS_PER_SERVICE);
    assert_eq!(hits[1].key, "abs:show:lib-podcasts:show-1");
}
