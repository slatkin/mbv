//! Tests of the GUI Library's Home projection (add-gui-library-panel design
//! D12, row 6.2, the USER-APPROVED GUI Home design): the flat list's two
//! sections as heading rows with the TUI flat list's rules, the stable ids
//! the Home commands resolve (`App::home_stable_target`), and the selected
//! row's Hero with the first item row as the Hero default. The projection
//! reads the seeded snapshot and store alone, so no Service, worker, or
//! mock transport runs.

use super::*;
use mbv_client_core::config::TestStateDirGuard;
use mbv_config::FeedSubscription;
use mbv_emby_model::UpcomingPremiere;
use mbv_queue::{QueueItem, QueueItemContentId};
use mbv_ui_model::media_list::{ActiveProgress, MediaSemanticState};
use rstest::rstest;

/// One Continue Watching row's Emby item, `position_ticks` of resume.
fn continue_item(id: &str, name: &str, position_ticks: i64, runtime_ticks: i64) -> EmbyItem {
    let mut item = make_item(name, "Movie");
    item.id = id.to_string();
    item.playback_position_ticks = position_ticks;
    item.runtime_ticks = runtime_ticks;
    item
}

/// One `Recently added` row's Audiobookshelf podcast episode, one hour old.
fn recent_episode(episode_id: &str, pub_date_secs: u64) -> QueueItem {
    QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Episode(
        mbv_queue::AudiobookshelfQueueItem {
            library_item_id: "pod-lib".into(),
            episode_id: episode_id.into(),
            title: "Episode".into(),
            show_title: Some("The Show".into()),
            author: None,
            description: None,
            duration_ticks: None,
            position_ticks: 0,
            played: false,
            pub_date_secs: Some(pub_date_secs),
            is_finished: false,
            cover_path: None,
        },
    ))
}

/// One `Recently added` row's feed entry, one hour old, from the
/// subscription the entry's feed id names.
fn recent_feed_entry(guid: &str, pub_date_secs: u64) -> mbv_queue::FeedEntry {
    mbv_queue::FeedEntry {
        guid: guid.into(),
        title: "Entry".into(),
        enclosure_url: None,
        link: None,
        mime_type: None,
        duration_ticks: None,
        pub_date_secs: Some(pub_date_secs),
        feed_kind: None,
        feed_id: Some("https://feed.example/rss".into()),
        position_ticks: 0,
        played: false,
    }
}

/// The merged store the projection reads: the Audiobookshelf source's
/// episode and the Feeds subscription's entry, both inside the 14-day
/// cutoff at seeding time (`SystemTime::now`-relative, as the store
/// accepts at land time).
fn seed_recently_added(app: &mut App) {
    let now = mbv_ui_model::feed_age::current_time_secs();
    app.seed_home_recently_added_for_test(
        DestinationLatestSource::Audiobookshelf("pod-lib".to_string()),
        vec![recent_episode("recent-episode", now - 3600)],
    );
    app.push_feed_subscription_for_test(FeedSubscription {
        name: "Tone Feed".into(),
        url: "https://feed.example/rss".into(),
        kind: mbv_queue::FeedKind::Audio,
    });
    app.seed_feed_entries_for_test(vec![recent_feed_entry("feed-entry", now - 2 * 3600)]);
}

/// The stub `App` with `items` as the Continue Watching snapshot, Home the
/// active destination, and no store rows.
fn home_app(items: Vec<EmbyItem>) -> App {
    let mut app = make_app_stub();
    app.seed_home_content_for_test(items);
    app.seed_active_tab_for_test(TabSelection::Home);
    app
}

/// The item rows between the headings, in order.
fn item_rows(rows: &[GuiHomeRow]) -> usize {
    rows.iter()
        .filter(|row| matches!(row, GuiHomeRow::Item(_)))
        .count()
}

/// One item row of the projection's `row`, or a panic on the structural rows.
fn item_of(row: &GuiHomeRow) -> &crate::gui_core::gui_library::GuiHomeItemRow {
    match row {
        GuiHomeRow::Item(item) => item,
        _ => panic!("an item row"),
    }
}

/// One item row's state of the projection's `row`.
fn row_state(row: &GuiHomeRow) -> &MediaSemanticState {
    &item_of(row).state
}

/// One item row's label pair `(primary, secondary)` of the projection's
/// `row`.
fn row_labels(row: &GuiHomeRow) -> (&str, Option<&str>) {
    let item = item_of(row);
    (item.title.as_str(), item.subtitle.as_deref())
}

/// Seed both TV list sources, which now belong to Shows, so the Home
/// projection's two-section contract is checked against populated sources.
fn seed_relocated_tv_lists(app: &mut App) {
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.shows_new.insert(
            "lib-tv".into(),
            crate::gui_core::gui_library::GuiSectionRequest::Landed(vec![make_item(
                "An episode",
                "Episode",
            )]),
        );
    });
    app.seed_tv_upcoming_snapshot_for_test(
        "lib-tv",
        vec![UpcomingPremiere {
            series_id: mbv_ids::ItemId::new("series-a"),
            series_name: "Show A".into(),
            season: Some(1),
            episode: Some(2),
            title: "A premiere".into(),
            premiere_date: "2026-11-20T00:00:00.0000000Z".into(),
        }],
    );
}

#[test]
fn the_seeded_sections_project_as_heading_rows_in_order() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = home_app(vec![
        continue_item(
            "cw-first",
            "Movie One",
            600 * mbv_emby_model::TICKS_PER_SECOND,
            1200 * mbv_emby_model::TICKS_PER_SECOND,
        ),
        continue_item("cw-second", "Movie Two", 0, 0),
    ]);
    seed_recently_added(&mut app);
    seed_relocated_tv_lists(&mut app);
    select_home_row(GuiHomeRowId::Continue("cw-first".to_string()));

    let projection = gui_home_projection(&mut app);

    let headings: Vec<String> = projection
        .rows
        .iter()
        .filter_map(|row| match row {
            GuiHomeRow::Heading { text } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        headings,
        vec!["Continue watching", "Recently added"],
        "both sections paint as heading rows, Continue watching first"
    );
    let spacer = projection
        .rows
        .iter()
        .filter(|row| matches!(row, GuiHomeRow::Spacer))
        .count();
    assert_eq!(
        spacer, 1,
        "the spacer paints only between two non-empty sections"
    );
    assert_eq!(
        item_rows(&projection.rows),
        4,
        "two Continue rows, then the two Recently added rows"
    );

    // The stable ids the Home commands resolve, over the identity the form
    // `App::home_stable_target` maps: Continue rows in snapshot order; the
    // Audiobookshelf and Feeds rows over their content ids.
    let ids: Vec<&GuiHomeRowId> = projection
        .rows
        .iter()
        .filter_map(|row| match row {
            GuiHomeRow::Item(item) => Some(&item.id),
            _ => None,
        })
        .collect();
    assert_eq!(ids[0], &GuiHomeRowId::Continue("cw-first".to_string()));
    assert_eq!(ids[1], &GuiHomeRowId::Continue("cw-second".to_string()));
    assert_eq!(
        ids[2],
        &GuiHomeRowId::Recent(QueueItemContentId::Audiobookshelf {
            library_item_id: "pod-lib".into(),
            episode_id: "recent-episode".into(),
        })
    );
    assert_eq!(
        ids[3],
        &GuiHomeRowId::Recent(QueueItemContentId::Feed("feed-entry".into()))
    );

    // The split title parts and the resume progress, as the TUI's flat list
    // paints them: the show's name leads the episode row, and a resume
    // position carries the row's progress.
    assert_eq!(row_labels(&projection.rows[1]), ("Movie One", None));
    assert_eq!(
        row_labels(&projection.rows[5]),
        ("The Show", Some("Episode"))
    );
    assert_eq!(
        row_state(&projection.rows[1]),
        &MediaSemanticState::Active {
            progress: Some(ActiveProgress::new(50))
        },
        "the resume position carries the row's progress"
    );
    assert_eq!(
        row_state(&projection.rows[6]),
        &MediaSemanticState::Ordinary
    );

    // Home's Hero (row 6.2): the selected item row, with its shared hero
    // facts.
    assert_eq!(
        projection.selected,
        Some(GuiHomeRowId::Continue("cw-first".to_string())),
        "the selected item row is the Hero's"
    );
    let hero = projection.hero.expect("the Hero paints");
    assert_eq!(hero.title, "Movie One");
    assert_eq!(
        hero.parent, None,
        "a movie is its own largest unit, so it has no parent"
    );
    assert_eq!(
        pill_texts(&hero.facts),
        vec!["20:00"],
        "the runtime is the one pill"
    );
    assert!(
        hero.facts.rows.is_empty(),
        "the stub item carries no labelled row"
    );
    assert!(hero.overview.is_none(), "the stub item carries no overview");
}

#[test]
fn an_empty_home_projects_no_rows_and_no_hero() {
    let _guard = TestStateDirGuard::new();
    let mut app = home_app(Vec::new());

    let projection = gui_home_projection(&mut app);

    assert!(projection.rows.is_empty(), "no rows without sections");
    assert_eq!(projection.selected, None);
    assert_eq!(projection.hero, None);
}

/// Store `row` as Home's selection, as a press on it does.
fn select_home_row(row: GuiHomeRowId) {
    crate::gui_core::test_support::stub_gui_state(|gui| gui.home_selection.set(row));
}

#[test]
fn a_stale_selection_leaves_no_hero() {
    let _guard = TestStateDirGuard::new();
    let mut app = home_app(vec![
        continue_item("cw-first", "Movie One", 0, 0),
        continue_item("cw-second", "Movie Two", 0, 0),
    ]);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.home_selection
            .set(GuiHomeRowId::Recent(QueueItemContentId::Feed(
                "gone".into(),
            )));
    });

    let projection = gui_home_projection(&mut app);

    assert_eq!(
        projection.selected, None,
        "no row is selected once the selection's row has left the list"
    );
    assert_eq!(projection.hero, None, "the Hero is hidden with it");
}

/// One `Recently added` row's Audiobookshelf podcast episode whose show
/// declares a cover: the row art's Service-scoped source.
fn covered_episode(episode_id: &str, pub_date_secs: u64) -> QueueItem {
    QueueItem::Audiobookshelf(mbv_queue::AudiobookshelfItem::Episode(
        mbv_queue::AudiobookshelfQueueItem {
            library_item_id: "pod-lib".into(),
            episode_id: episode_id.into(),
            title: "Episode".into(),
            show_title: Some("The Show".into()),
            author: None,
            description: None,
            duration_ticks: None,
            position_ticks: 0,
            played: false,
            pub_date_secs: Some(pub_date_secs),
            is_finished: false,
            cover_path: Some("cover.jpg".into()),
        },
    ))
}

/// A landscape image for a row's cache entry: the Emby row's size.
fn landscape_row_image() -> image::DynamicImage {
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        128,
        72,
        image::Rgba([10, 20, 30, 255]),
    ))
}

/// A square image for a row's cache entry: a podcast cover.
fn square_row_image() -> image::DynamicImage {
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
        72,
        72,
        image::Rgba([30, 20, 10, 255]),
    ))
}

/// Home rows paint the art their own destination paints, from the cache read
/// alone (gui-delineated-rows design D4, D5, D7): an Emby row shows its item's
/// row image, an Audiobookshelf row shows its destination's cover under the
/// same row key, a feed entry has no source, and no row fetch starts before
/// `RowsInView` names the row.
#[test]
fn home_rows_paint_their_row_art_and_fetch_nothing_before_rows_in_view() {
    let _guard = TestStateDirGuard::new();
    let server = "http://127.0.0.1:1";
    let now = mbv_ui_model::feed_age::current_time_secs();
    let mut movie = continue_item(
        "cw-first",
        "Movie One",
        0,
        1200 * mbv_emby_model::TICKS_PER_SECOND,
    );
    movie.image_tags.thumb = "t1".into();
    let movie_key =
        mbv_images::row::emby_row_request(&movie, false, mbv_images::RowSize::Compact).cache_key;
    let mut app = home_app(vec![movie]);
    app.config_for_test(|config| {
        config.audiobookshelf_setup = Some(mbv_config::AudiobookshelfSetup::new(server));
    });
    app.seed_home_recently_added_for_test(
        DestinationLatestSource::Audiobookshelf("pod-lib".to_string()),
        vec![covered_episode("recent-episode", now - 3600)],
    );
    app.push_feed_subscription_for_test(FeedSubscription {
        name: "Tone Feed".into(),
        url: "https://feed.example/rss".into(),
        kind: mbv_queue::FeedKind::Audio,
    });
    app.seed_feed_entries_for_test(vec![recent_feed_entry("feed-entry", now - 2 * 3600)]);
    app.seed_card_image_for_test(movie_key.clone(), landscape_row_image());
    let episode_key =
        mbv_images::abs_row_cache_key(server, "pod-lib", 0, mbv_images::RowSize::Compact);
    app.seed_card_image_for_test(episode_key.clone(), square_row_image());

    let projection = gui_home_projection(&mut app);

    let items: Vec<&GuiHomeItemRow> = projection
        .rows
        .iter()
        .filter_map(|row| match row {
            GuiHomeRow::Item(item) => Some(item),
            _ => None,
        })
        .collect();
    assert_eq!(
        items[0].art,
        GuiRowArt::Image {
            key: movie_key.clone(),
            square: false
        },
        "a Continue row shows its item's row image"
    );
    assert_eq!(items[0].media, GuiRowMediaKind::Video);
    assert_eq!(
        items[1].art,
        GuiRowArt::Image {
            key: episode_key.clone(),
            square: true
        },
        "an Audiobookshelf Home row shows its own destination's cover"
    );
    assert_eq!(items[1].media, GuiRowMediaKind::Audio);
    assert_eq!(
        items[2].art,
        GuiRowArt::NoSource,
        "a feed entry declares no art source"
    );
    assert_eq!(items[2].media, GuiRowMediaKind::Video);
    assert!(
        !app.card_image_loading_for_test(&movie_key)
            && !app.card_image_loading_for_test(&episode_key),
        "the projection queues no row fetch before RowsInView names the row"
    );
}

/// One `Continue watching` row's trailing text is the time left in its item
/// (gui-delineated-rows design D9): the runtime less the saved position, as
/// whole minutes rounded up, `"{m}m left"` under one hour and `"{h}h {m}m
/// left"` from one hour.
#[rstest]
#[case(3600, 2700, "15m left", "under one hour")]
#[case(7200, 3600, "1h 0m left", "exactly one hour")]
#[case(3600, 3481, "2m left", "a rounded-up minute")]
fn a_continue_row_shows_the_time_left(
    #[case] runtime_secs: i64,
    #[case] position_secs: i64,
    #[case] expected: &str,
    #[case] why: &str,
) {
    let _guard = TestStateDirGuard::new();
    let mut app = home_app(vec![continue_item(
        "cw-first",
        "Movie One",
        position_secs * mbv_emby_model::TICKS_PER_SECOND,
        runtime_secs * mbv_emby_model::TICKS_PER_SECOND,
    )]);

    let projection = gui_home_projection(&mut app);

    assert_eq!(
        item_of(&projection.rows[1]).trailing.as_deref(),
        Some(expected),
        "{why}"
    );
}

/// A `Recently added` row keeps its gutter date as its trailing text (design
/// D9): only a Continue watching row shows the time left.
#[test]
fn a_recently_added_row_keeps_its_date() {
    let _guard = TestStateDirGuard::new();
    let now = mbv_ui_model::feed_age::current_time_secs();
    let mut app = home_app(Vec::new());
    app.seed_home_recently_added_for_test(
        DestinationLatestSource::Audiobookshelf("pod-lib".to_string()),
        vec![recent_episode("recent-episode", now - 3600)],
    );

    let projection = gui_home_projection(&mut app);

    let date = mbv_ui_model::ui_util::row_date(Some(now - 3600)).expect("the instant formats");
    assert_eq!(
        item_of(&projection.rows[1]).trailing.as_deref(),
        Some(date.as_str()),
        "the row keeps the projection's gutter date"
    );
}

/// One pill's text of `facts`, in paint order.
fn pill_texts(facts: &GuiHeroFacts) -> Vec<String> {
    facts
        .pills
        .iter()
        .map(|pill| pill.segments.iter().map(|s| s.text.as_str()).collect())
        .collect()
}

/// The parent-rule case the table runs: which Home item the Hero shows.
#[derive(Clone, Copy, Debug)]
enum ParentCase {
    /// A `Continue watching` episode with a series name.
    Episode,
    /// A `Recently added` feed entry under its subscription.
    FeedEntry,
}

/// The stub `App` and the row id whose Hero the case reads.
fn parent_case(case: ParentCase) -> (App, GuiHomeRowId) {
    match case {
        ParentCase::Episode => {
            let mut episode = make_item("An episode", "Episode");
            episode.id = "cw-ep".into();
            episode.series_name = "The Show".into();
            episode.series_id = "show-1".into();
            let app = home_app(vec![episode]);
            (app, GuiHomeRowId::Continue("cw-ep".to_string()))
        }
        ParentCase::FeedEntry => {
            let now = mbv_ui_model::feed_age::current_time_secs();
            let mut app = home_app(Vec::new());
            app.push_feed_subscription_for_test(FeedSubscription {
                name: "Tone Feed".into(),
                url: "https://feed.example/rss".into(),
                kind: mbv_queue::FeedKind::Audio,
            });
            app.seed_feed_entries_for_test(vec![recent_feed_entry("feed-entry", now - 2 * 3600)]);
            (
                app,
                GuiHomeRowId::Recent(QueueItemContentId::Feed("feed-entry".into())),
            )
        }
    }
}

/// Contract (user request 2026-11-29): the Home Hero's link goes to a library
/// place. An episode's series name goes to the series, not to the episode; a
/// feed entry has no library place.
#[rstest]
#[case::an_emby_episode(ParentCase::Episode, Some(("show-1", "Series")))]
#[case::a_feed_entry(ParentCase::FeedEntry, None)]
fn the_home_heros_link_targets_the_series_of_an_episode(
    #[case] case: ParentCase,
    #[case] expected: Option<(&str, &str)>,
) {
    let _guard = TestStateDirGuard::new();
    let (mut app, selection) = parent_case(case);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.home_selection.set(selection);
    });

    let projection = gui_home_projection(&mut app);

    let target = projection.hero.expect("the Hero paints").library_target;
    assert_eq!(
        target
            .as_ref()
            .map(|target| (target.item_id.as_str(), target.item_type.as_str())),
        expected,
    );
}

/// The Home Hero's parent is the split title's context (gui-hero-design-
/// polish design D1; spec scenarios "A flat episode uses its series or show
/// as the Hero title" and "A Home feed entry uses its feed as the Hero
/// title"): an episode's parent is its series or show and a feed entry's
/// parent is its feed. A movie — its own largest unit — is covered by the
/// seeded-sections test; an Audiobookshelf book never reaches a Home Hero,
/// because a book carries no provider timestamp and belongs to no Latest
/// window.
#[rstest]
#[case::an_episode_uses_its_series(ParentCase::Episode, Some("The Show"))]
#[case::a_feed_entry_uses_its_feed(ParentCase::FeedEntry, Some("Tone Feed"))]
fn the_home_heros_parent_is_the_split_titles_context(
    #[case] case: ParentCase,
    #[case] expected: Option<&str>,
) {
    let _guard = TestStateDirGuard::new();
    let (mut app, selection) = parent_case(case);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.home_selection.set(selection);
    });

    let projection = gui_home_projection(&mut app);

    assert_eq!(
        projection.hero.expect("the Hero paints").parent.as_deref(),
        expected,
    );
}

/// Contract: a Home row key names one row. Two `Recently added` rows whose
/// provider fields differ but whose joined text agrees (`1` + `23` against
/// `12` + `3`) must not take the same key, or a select and a menu command
/// land on the other row.
#[test]
fn two_recent_rows_with_swapped_field_boundaries_keep_distinct_keys() {
    let left = GuiHomeRowId::Recent(QueueItemContentId::Subsonic {
        library_id: "1".into(),
        track_id: "23".into(),
    });
    let right = GuiHomeRowId::Recent(QueueItemContentId::Subsonic {
        library_id: "12".into(),
        track_id: "3".into(),
    });

    assert_ne!(left.row_key(), right.row_key());
}

/// Contract: a Home row key hands back the row it names. A `Recently added`
/// Filesystem row carries three free-text fields (the origin machine, the
/// library folder, and the track's path) whose text contains the key's own
/// separators, so the key's encoding must name that row and no other
/// (`add-filesystem-service` D5).
#[test]
fn a_filesystem_row_key_round_trips_through_its_fields() {
    let row = GuiHomeRowId::Recent(QueueItemContentId::Filesystem {
        origin: "origin:a".into(),
        library: "/music:1".into(),
        path: "Album/Track.flac".into(),
    });
    let key = row.row_key();

    assert_eq!(GuiHomeRowId::from_row_key(&key), Some(row));
}
