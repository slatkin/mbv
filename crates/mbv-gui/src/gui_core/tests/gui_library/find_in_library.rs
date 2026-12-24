//! End-to-end invariant tests for "Find in Library" (Invariant 45):
//!
//! Every destination's settled `GuiListReveal.key` MUST exist in the real
//! `GuiLibrarySection.list.rows` painted by `GuiCore::gui_library_section`,
//! with the precise media item focused in both the list and Hero.

use super::*;
use crate::bridge::frame::hero::GuiHeroBodyFrame;
use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{GuiListReveal, GuiRowKey};
use crate::gui_core::gui_library::PodcastRowKey;
use crate::gui_core::gui_library::emby::GuiEmbyRootItems;
use mbv_audiobookshelf::AudiobookshelfBook;
use mbv_client_core::state::events::LibraryFindTarget;
use mbv_music_model::MusicArtistRef;
use mbv_ui_model::audiobookshelf_browse::AudiobookshelfBookBrowseState;
use rstest::rstest;
use std::collections::HashMap;

fn emby_item(id: &str, name: &str, item_type: &str) -> EmbyItem {
    let mut item = make_item(name, item_type);
    item.id = id.to_owned();
    item.sort_name = name.to_owned();
    item
}

fn push_emby_lib(app: &mut App, id: &str, name: &str, ctype: &str) {
    let mut folder = make_item(name, "CollectionFolder");
    folder.id = id.to_owned();
    folder.collection_type = ctype.to_owned();
    folder.is_folder = true;
    app.push_library_for_test(LibraryTab::new(folder));
}

fn assert_reveal_in_painted_rows(
    section: &GuiLibrarySection,
    expected_key: &str,
    expected_expand: bool,
) {
    assert!(
        section.reveal_panel > 0,
        "Find in Library must bump reveal_panel"
    );
    let reveal: &GuiListReveal = section
        .list
        .reveal
        .as_ref()
        .expect("settled Find in Library must emit GuiListReveal");
    assert_eq!(reveal.key, GuiRowKey::new(expected_key));
    assert_eq!(reveal.expand, expected_expand);
    let painted_keys: Vec<&str> = section
        .list
        .rows
        .iter()
        .map(|row| row.key.as_str())
        .collect();
    assert!(
        painted_keys.contains(&expected_key),
        "reveal.key '{expected_key}' must exist in painted rows, got {painted_keys:?}"
    );
    assert_eq!(
        section.list.selected.as_ref().map(GuiRowKey::as_str),
        Some(expected_key),
        "exact target row must be highlighted in the list"
    );
}

#[test]
fn movies_grouped_and_flat_reveal_the_exact_movie_row() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    push_emby_lib(&mut app, "lib-movies", "Movies", "movies");
    let movie = emby_item("mov-1", "Dune", "Movie");
    let mut core = GuiCore::new(app);
    core.gui
        .emby_roots
        .insert(0, GuiEmbyRootItems::Loaded(vec![movie]));

    // Grouped mode (default): row lives under its 3-letter band (`movies-letter:mov-1`).
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::EmbyItem {
            lib_idx: 0,
            item_id: "mov-1".into(),
        });
    let grouped = core
        .gui_library_section()
        .expect("Movies Grouped section paints");
    assert_reveal_in_painted_rows(&grouped, "movies-letter:mov-1", false);
    assert_eq!(
        grouped.hero.as_ref().map(|h| h.title.as_str()),
        Some("Dune")
    );

    // Flat mode: row lives at bare id `mov-1`.
    core.apply_gui_library_command(GuiLibraryCommand::MoviesSetViewMode {
        lib_idx: 0,
        mode: GuiMoviesViewMode::Flat,
    });
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::EmbyItem {
            lib_idx: 0,
            item_id: "mov-1".into(),
        });
    let flat = core
        .gui_library_section()
        .expect("Movies Flat section paints");
    assert_reveal_in_painted_rows(&flat, "mov-1", false);
}

#[test]
fn aggregate_lead_member_is_re_included_when_checked_to_another_member() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    push_emby_lib(&mut app, "lib-a", "Movies A", "movies");
    push_emby_lib(&mut app, "lib-b", "Movies B", "movies");
    let mut core = GuiCore::new(app);
    core.gui.emby_roots.insert(
        0,
        GuiEmbyRootItems::Loaded(vec![emby_item("mov-a", "Dune", "Movie")]),
    );
    core.gui.emby_roots.insert(
        1,
        GuiEmbyRootItems::Loaded(vec![emby_item("mov-b", "Heat", "Movie")]),
    );
    core.gui.emby_library_sets.insert(
        0,
        GuiCollectionSelection {
            set: GuiCollectionSet::Checked(vec!["lib-b".to_owned()]),
        },
    );

    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::EmbyItem {
            lib_idx: 0,
            item_id: "mov-a".into(),
        });
    let section = core.gui_library_section().expect("Movies aggregate paints");
    assert_reveal_in_painted_rows(&section, "movies-letter:mov-a", false);
}

fn shows_core_with_seasons(season_count: usize) -> GuiCore {
    let mut app = make_app_stub();
    push_emby_lib(&mut app, "lib-tv", "Shows", "tvshows");
    let series = emby_item("ser-1", "Andor", "Series");
    app.edit_library_for_test(0, |library| {
        library.tv_content_mode = Some(mbv_queue::TvContentMode::All);
        library.nav_stack.push(BrowseLevel {
            parent_id: "lib-tv".into(),
            title: "Shows".into(),
            items: vec![series],
            rows: ServerRows::loaded(1, 1),
            resting: BrowseResting::new(0, 0),
            item_types: None,
            unplayed_only: false,
            sort_by: "SortName".into(),
            sort_order: "Ascending".into(),
            loading: false,
            all_items: None,
            letter_filter: None,
            tv_content_mode: Some(mbv_queue::TvContentMode::All),
        });
    });

    let seasons: Vec<EmbyItem> = (1..=season_count)
        .map(|n| {
            let mut s = emby_item(&format!("sea-{n}"), &format!("Season {n}"), "Season");
            s.series_id = "ser-1".into();
            s
        })
        .collect();
    let mut ep = emby_item("ep-1", "Kassa", "Episode");
    ep.series_id = "ser-1".into();
    ep.parent_id = "sea-1".into();
    ep.index_number = 1;
    let mut episodes = HashMap::new();
    episodes.insert("sea-1".to_owned(), vec![ep]);
    app.seed_series_detail_for_test("ser-1", SeriesDetail { seasons, episodes });
    GuiCore::new(app)
}

#[rstest]
#[case::multi_season(2)]
#[case::single_season_flattened(1)]
fn shows_episode_focuses_exact_episode_in_tree_and_hero(#[case] season_count: usize) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = shows_core_with_seasons(season_count);
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::EmbyTv {
            lib_idx: 0,
            series_id: "ser-1".into(),
            season_id: Some("sea-1".into()),
            episode_id: Some("ep-1".into()),
        });
    let section = core.gui_library_section().expect("Shows section paints");
    assert_reveal_in_painted_rows(&section, "shows-episode:ep-1", false);
    let hero = section.hero.as_ref().expect("Series Hero paints");
    assert_eq!(hero.title, "Andor");
    let GuiHeroBodyFrame::Tracklist {
        list, section_seed, ..
    } = &hero.body
    else {
        panic!("Series Hero must carry season tracklist body");
    };
    assert_eq!(
        section_seed.as_ref().map(|seed| seed.key.as_str()),
        Some("shows-season:sea-1"),
        "Hero opens the owning season"
    );
    assert_eq!(
        list.selected,
        Some(GuiRowKey::new("ep-1")),
        "Hero highlights the exact episode"
    );
}

#[test]
fn shows_season_and_series_expand_and_focus_their_row() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = shows_core_with_seasons(2);

    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::EmbyTv {
            lib_idx: 0,
            series_id: "ser-1".into(),
            season_id: Some("sea-2".into()),
            episode_id: None,
        });
    let season_section = core.gui_library_section().expect("Shows section paints");
    assert_reveal_in_painted_rows(&season_section, "shows-season:ser-1:sea-2", true);

    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::EmbyTv {
            lib_idx: 0,
            series_id: "ser-1".into(),
            season_id: None,
            episode_id: None,
        });
    let series_section = core.gui_library_section().expect("Shows section paints");
    assert_reveal_in_painted_rows(&series_section, "shows-series:ser-1", true);
}

fn miles_album(id: &str, name: &str, year: u32) -> MusicAlbum {
    MusicAlbum {
        id: id.into(),
        name: name.into(),
        artist: "Miles Davis".into(),
        artist_refs: vec![MusicArtistRef {
            id: "art-miles".into(),
            name: "Miles Davis".into(),
        }],
        year,
        child_count: Some(1),
        cover_id: None,
    }
}

/// The grouped Music core of one Jazz collection: `albums` is the collection's
/// stored listing, in its own order, and one album carries a landed tracklist.
fn grouped_music_core(albums: Vec<MusicAlbum>) -> GuiCore {
    let mut app = make_app_stub();
    push_emby_lib(&mut app, "lib-music", "Music", "music");
    app.seed_grouped_music_levels_for_test();
    let grp = group_item("grp-jazz", "Jazz");
    app.push_library_level_for_test(
        0,
        BrowseLevel {
            parent_id: "lib-music".into(),
            title: "Music".into(),
            items: vec![grp],
            rows: ServerRows::loaded(1, 1),
            resting: BrowseResting::new(0, 0),
            item_types: None,
            unplayed_only: false,
            sort_by: "SortName".into(),
            sort_order: "Ascending".into(),
            loading: false,
            all_items: None,
            letter_filter: None,
            tv_content_mode: None,
        },
    );
    app.seed_album_tracks_for_test(&[("alb-1", &[("tr-1", "So What", 1, 560)])]);

    let mut core = GuiCore::new(app);
    core.gui
        .music_albums
        .entry(MusicDestination::emby(0))
        .or_default()
        .insert("grp-jazz".into(), GuiGroupAlbums::Loaded(albums));
    core
}

#[test]
fn emby_music_finds_track_album_and_artist_in_grouped_tree() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = grouped_music_core(vec![
        miles_album("alb-1", "Kind of Blue", 1959),
        miles_album("alb-2", "Bitches Brew", 1970),
    ]);

    // 1. Track: highlights exact track row in tree AND in Hero tracklist.
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::Music {
            service: ServiceKind::Emby,
            lib_idx: 0,
            group_id: Some("grp-jazz".into()),
            artist_id: None,
            artist_name: None,
            album_id: Some("alb-1".into()),
            track_id: Some("tr-1".into()),
        });
    let track_sec = core.gui_library_section().expect("Music section paints");
    assert_reveal_in_painted_rows(&track_sec, "collection:grp-jazz/track:tr-1", false);
    assert_eq!(
        track_sec.hero.as_ref().map(|h| h.title.as_str()),
        Some("Kind of Blue")
    );

    // 2. Artist (Global Search): opens Artist page and expands artist row.
    // The grouped plan keys every artist by its display name, so the row the
    // tree paints is the fallback key even though the album carries an
    // `ArtistItems` ref: the settle must name that painted row, not the ref id.
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::Music {
            service: ServiceKind::Emby,
            lib_idx: 0,
            group_id: None,
            artist_id: Some("art-miles".into()),
            artist_name: Some("Miles Davis".into()),
            album_id: None,
            track_id: None,
        });
    let artist_sec = core.gui_library_section().expect("Music section paints");
    assert_reveal_in_painted_rows(
        &artist_sec,
        "collection:grp-jazz/artist:fallback:Miles Davis",
        true,
    );
    assert_eq!(
        artist_sec.hero.as_ref().map(|h| h.title.as_str()),
        Some("Miles Davis")
    );

    // 3. Clicking a Music track leaf selects that exact track row in tree and Hero.
    let track_key = GuiRowKey::new("collection:grp-jazz/track:tr-1");
    let cmd = core
        .resolve_library_list(&crate::bridge::intent::GuiListAct::Press(track_key.clone()))
        .expect("pressing a track leaf resolves a ShowTrack command");
    core.apply_gui_library_command(cmd);
    let picked_sec = core.gui_library_section().expect("Music section paints");
    assert_eq!(picked_sec.list.selected, Some(track_key));
    assert_eq!(
        picked_sec.hero.as_ref().map(|h| h.title.as_str()),
        Some("Kind of Blue")
    );
}

/// Contract (Invariant 45: *a Music Album focuses and expands its album (or
/// flattened single-album artist) row*): a one-album artist is flattened into
/// that album, so the album find reveals and expands the artist row, which is
/// the only row the tree paints for that album.
#[test]
fn emby_music_album_under_a_one_album_artist_reveals_the_flattened_artist_row() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = grouped_music_core(vec![miles_album("alb-1", "Kind of Blue", 1959)]);

    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::Music {
            service: ServiceKind::Emby,
            lib_idx: 0,
            group_id: Some("grp-jazz".into()),
            artist_id: None,
            artist_name: None,
            album_id: Some("alb-1".into()),
            track_id: None,
        });
    let section = core.gui_library_section().expect("Music section paints");
    assert_reveal_in_painted_rows(
        &section,
        "collection:grp-jazz/artist:fallback:Miles Davis",
        true,
    );
    assert!(
        !section
            .list
            .rows
            .iter()
            .any(|row| row.key.as_str().ends_with("/album:alb-1")),
        "a one-album artist paints no album row to reveal"
    );
    assert_eq!(
        section.hero.as_ref().map(|h| h.title.as_str()),
        Some("Kind of Blue")
    );
}

/// Contract (Invariant 45): a collection whose album fetch failed never lands
/// — the ensure pass starts one collection's fetch per pass and never re-issues
/// a failed one — so the find settles with that failure instead of holding
/// `pending_find` for the life of the session.
#[test]
fn a_failed_music_collection_settles_the_find_instead_of_waiting() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = grouped_music_core(Vec::new());
    core.gui
        .music_albums
        .entry(MusicDestination::emby(0))
        .or_default()
        .insert("grp-jazz".into(), GuiGroupAlbums::Failed);

    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::Music {
            service: ServiceKind::Emby,
            lib_idx: 0,
            group_id: Some("grp-jazz".into()),
            artist_id: None,
            artist_name: None,
            album_id: Some("alb-1".into()),
            track_id: Some("tr-1".into()),
        });
    let section = core.gui_library_section().expect("Music section paints");

    assert!(
        core.gui.pending_find.is_none(),
        "the find settles instead of waiting for a collection that never loads"
    );
    assert!(
        section.list.reveal.is_none(),
        "no reveal names a row the failed collection cannot paint"
    );
    assert_eq!(
        core.app.newest_toast_text(),
        "Error: Could not load this music collection",
        "the settle reports the collection's failure"
    );
    assert_eq!(core.app.newest_toast_severity(), ToastSeverity::Error);
}

/// Contract (Invariant 45): a Shows episode leaf's press selects that exact
/// episode in the tree and in the Hero's season workspace. The tree paints one
/// branch since change `library-summary-panel` trimmed the Favourites band into
/// the summary panel, so the letter branch names every episode leaf.
#[test]
fn pressing_a_shows_episode_leaf_selects_the_episode_in_tree_and_hero() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = shows_core_with_seasons(2);
    core.app
        .seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    let ep_key = GuiRowKey::new("shows-episode:ep-1");
    let cmd = core
        .resolve_library_list(&crate::bridge::intent::GuiListAct::Press(ep_key.clone()))
        .expect("pressing a Shows episode leaf resolves a Select command");
    core.apply_gui_library_command(cmd);
    let section = core.gui_library_section().expect("Shows section paints");
    assert_eq!(section.list.selected, Some(ep_key));
    let hero = section.hero.as_ref().expect("Series Hero paints");
    let GuiHeroBodyFrame::Tracklist {
        list, section_seed, ..
    } = &hero.body
    else {
        panic!("Series Hero must carry season tracklist body");
    };
    assert_eq!(
        section_seed.as_ref().map(|seed| seed.key.as_str()),
        Some("shows-season:sea-1")
    );
    assert_eq!(list.selected, Some(GuiRowKey::new("ep-1")));
}

/// Contract (Invariant 45, change `library-summary-panel` design D4): the tree
/// paints a video under its folder band alone, so a target that names its folder
/// and one that does not both land on that band — the rolling `Incoming` window
/// is the summary panel's `Recent` tab and carries no tree row to reveal.
#[rstest]
#[case::named_folder(Some("chan-a"))]
#[case::folder_resolved_from_the_tree(None)]
fn homevideos_feed_tree_reveals_video_under_its_folder_band(#[case] folder_id: Option<&str>) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    push_emby_lib(&mut app, "lib-hv", "Videos", "homevideos");
    app.config_for_test(|config| config.feed_view_libraries.push("videos".into()));
    let mut folder = emby_item("chan-a", "Channel A", "Folder");
    folder.is_folder = true;
    let video = emby_item("vid-1", "Episode 1", "Video");
    let mut state = FeedHomeVideoState::default();
    state.folder_counts.insert("chan-a".into(), 1);
    state
        .items
        .insert(FeedHomeVideoSelection::Folder("chan-a".into()), vec![video]);
    app.edit_library_for_test(0, |library| {
        library
            .nav_stack
            .push(super::level("lib-hv", "Videos", vec![folder]));
        library.feed_home_video = Some(state);
    });

    let mut core = GuiCore::new(app);
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::EmbyHomevideo {
            lib_idx: 0,
            folder_id: folder_id.map(str::to_owned),
            item_id: "vid-1".into(),
        });
    let section = core.gui_library_section().expect("FeedTree paints");
    assert_reveal_in_painted_rows(&section, "emby-feed-folder:chan-a:vid-1", false);
    assert_eq!(
        section.hero.as_ref().map(|h| h.title.as_str()),
        Some("Episode 1")
    );
}

fn stub_book(id: &str, title: &str) -> AudiobookshelfBook {
    AudiobookshelfBook {
        library_item_id: id.into(),
        updated_at_ms: 0,
        added_at_ms: None,
        title: title.into(),
        author_display: Some("Andy Weir".into()),
        author_sort_key: "Weir, Andy".into(),
        cover_path: None,
        duration_seconds: 3600.0,
        narrator: None,
        published_year: None,
        genres: Vec::new(),
        description: None,
        series_name: None,
        chapters: Vec::new(),
        audio_files: Vec::new(),
    }
}

#[test]
fn audiobooks_podcasts_and_feeds_reveal_their_exact_rows_and_close_covering_screens() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    let abs_libs = app.audiobookshelf_libraries().to_vec();
    let mut book_state = AudiobookshelfBookBrowseState::new(abs_libs[0].clone());
    book_state.books = vec![stub_book("bk-1", "Project Hail Mary")];
    book_state.total = 1;
    book_state.next_page = 1;
    app.seed_audiobookshelf_book_browse_for_test(vec![
        book_state,
        AudiobookshelfBookBrowseState::new(abs_libs[1].clone()),
    ]);
    app.seed_gui_podcast_shows_for_test(1, &[("sh-1", "Rustacean Station")]);
    app.seed_gui_podcast_episodes_for_test(
        1,
        "sh-1",
        None,
        &[("ep-9", "Deep Dive", None, Some(1_700_000_000), Some(1200.0))],
    );
    app.seed_gui_feeds_for_test(&[
        ("Feed A", "https://a.example/rss"),
        ("Feed B", "https://b.example/rss"),
    ]);
    app.send_gui_feed_fetch_result_for_test(1, &[("g-42", Some(1_700_000_000))]);
    assert!(app.drain_feed_tab_results_for_test());

    let mut core = GuiCore::new(app);
    // Open covering screens and filter Feeds down to Feed A only.
    core.gui.playlists_screen_open = true;
    core.gui.snapcast_screen_open = true;
    core.gui.feeds_selection.selection.set =
        GuiCollectionSet::Checked(vec!["https://a.example/rss".into()]);

    // 1. Audiobook closes covering screens and reveals bk-1.
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::AudiobookshelfBook {
            lib_idx: 0,
            library_item_id: "bk-1".into(),
        });
    let book_sec = core.gui_library_section().expect("Audiobooks paints");
    assert!(!core.gui.playlists_screen_open);
    assert!(!core.gui.snapcast_screen_open);
    assert_reveal_in_painted_rows(&book_sec, "bk-1", false);

    // 2. Podcast reveals episode inside its show band.
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::AudiobookshelfPodcast {
            lib_idx: 1,
            show_id: "sh-1".into(),
            episode_id: Some("ep-9".into()),
        });
    let pod_sec = core.gui_library_section().expect("Podcasts paints");
    let episode =
        PodcastRowKey::Show(GuiPodcastEpisodeId::new("sh-1".into(), "ep-9".into())).to_string();
    assert_reveal_in_painted_rows(&pod_sec, &episode, false);

    // 3. Feed re-includes filtered-out Feed B and reveals its entry.
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::FeedEntry {
            feed_url: "https://b.example/rss".into(),
            guid: "g-42".into(),
        });
    let feed_sec = core.gui_library_section().expect("Feeds paints");
    let feed_key = GuiFeedEntryId::new("https://b.example/rss".into(), "g-42".into()).encode();
    assert_reveal_in_painted_rows(&feed_sec, &feed_key, false);
}

/// Contract (Invariant 45, change `expand-global-search-services` row 4.1): a
/// Podcast show target lands on the show's band — the one row the tree paints
/// for the show — and expands it so its episodes show. The band carries no
/// episode, so the find leaves the tree's pick alone.
#[test]
fn podcast_show_target_reveals_and_expands_its_band() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    app.seed_gui_podcast_shows_for_test(1, &[("sh-1", "Rustacean Station")]);
    app.seed_gui_podcast_episodes_for_test(
        1,
        "sh-1",
        None,
        &[("ep-9", "Deep Dive", None, Some(1_700_000_000), Some(1200.0))],
    );
    let mut core = GuiCore::new(app);
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::AudiobookshelfPodcast {
            lib_idx: 1,
            show_id: "sh-1".into(),
            episode_id: None,
        });

    let section = core.gui_library_section().expect("Podcasts section paints");
    let band = crate::gui_core::gui_library::PodcastGroupKey::row_of("sh-1");
    let reveal = section
        .list
        .reveal
        .as_ref()
        .expect("the settled find emits its reveal");
    assert_eq!(reveal.key, GuiRowKey::new(band.clone()));
    assert!(reveal.expand, "the show's band opens so its episodes show");
    let painted: Vec<&str> = section
        .list
        .rows
        .iter()
        .map(|row| row.key.as_str())
        .collect();
    assert!(
        painted.contains(&band.as_str()),
        "the band the reveal names is painted, got {painted:?}"
    );
}

/// Contract (Invariant 45, change `expand-global-search-services` row 4.1): a
/// show whose landed cache holds no episode paints no band
/// (design D3 of `podcasts-grouped-tree-view`), so the find reports that
/// instead of revealing a row the tree cannot paint.
#[test]
fn podcast_show_with_no_episode_settles_as_a_failure() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = make_app_stub();
    app.seed_gui_abs_libraries_for_test();
    app.seed_gui_podcast_shows_for_test(1, &[("sh-1", "Rustacean Station")]);
    app.seed_gui_podcast_episodes_for_test(1, "sh-1", None, &[]);
    let mut core = GuiCore::new(app);
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::AudiobookshelfPodcast {
            lib_idx: 1,
            show_id: "sh-1".into(),
            episode_id: None,
        });

    let section = core.gui_library_section().expect("Podcasts section paints");
    assert!(
        core.gui.pending_find.is_none(),
        "the find settles instead of waiting for an episode the show has none of"
    );
    assert!(
        section.list.reveal.is_none(),
        "no reveal names a band the tree filters out"
    );
    assert_eq!(
        core.app.newest_toast_text(),
        "Error: This podcast has no downloaded episodes"
    );
    assert_eq!(core.app.newest_toast_severity(), ToastSeverity::Error);
}

/// A stub `App` whose Feeds tab holds `subscriptions`, with `entries` landed
/// for the first one in the order the fetch reports them: `(guid, publish
/// instant in unix seconds)` rows, oldest first.
fn feeds_core(subscriptions: &[(&str, &str)], entries: &[(&str, Option<u64>)]) -> GuiCore {
    let mut app = make_app_stub();
    app.seed_gui_feeds_for_test(subscriptions);
    if !entries.is_empty() {
        app.send_gui_feed_fetch_result_for_test(0, entries);
        assert!(app.drain_feed_tab_results_for_test());
    }
    GuiCore::new(app)
}

/// Contract (Invariant 45, change `expand-global-search-services` row 4.1): a
/// whole Feed subscription narrows the selection to itself and lands on the
/// entry its list paints first — the active sort's first entry, never the
/// fetch's own order — and focuses it in the list.
#[rstest]
#[case::newest(GuiListSort::Newest, "g-new")]
#[case::oldest(GuiListSort::Oldest, "g-old")]
fn feed_subscription_lands_on_the_first_entry_of_the_active_sort(
    #[case] sort: GuiListSort,
    #[case] expected: &str,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let feed = "https://a.example/rss";
    // The fetch reports the older entry first, so a landing that read its list
    // order would name `g-old` under both sorts.
    let mut core = feeds_core(
        &[("Feed A", feed), ("Feed B", "https://b.example/rss")],
        &[
            ("g-old", Some(1_600_000_000)),
            ("g-new", Some(1_700_000_000)),
        ],
    );
    core.set_gui_list_sort(GuiSortTarget::Feeds, sort);
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::FeedSubscription {
            feed_url: feed.into(),
        });

    let section = core.gui_library_section().expect("Feeds section paints");
    assert_reveal_in_painted_rows(
        &section,
        &GuiFeedEntryId::new(feed.into(), expected.into()).encode(),
        false,
    );
    assert_eq!(
        core.gui.feeds_selection.selection.set,
        GuiCollectionSet::Checked(vec![feed.into()]),
        "the selection narrows to the subscription the find names"
    );
}

/// Contract (Invariant 45, change `expand-global-search-services` row 4.1): a
/// subscription the destination holds no entry of settles the find with no
/// reveal, because no row names what the selection shows. The selection still
/// narrows to it, and no error rides the settle.
#[test]
fn feed_subscription_with_no_entry_settles_without_a_reveal() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let feed = "https://a.example/rss";
    let mut core = feeds_core(&[("Feed A", feed)], &[]);
    core.app
        .seed_pending_library_find_for_test(LibraryFindTarget::FeedSubscription {
            feed_url: feed.into(),
        });

    let section = core.gui_library_section().expect("Feeds section paints");
    assert!(
        core.gui.pending_find.is_none(),
        "the find settles instead of waiting for an entry the subscription has none of"
    );
    assert!(
        section.list.reveal.is_none(),
        "no reveal names a row the empty selection cannot paint"
    );
    assert_eq!(
        core.gui.feeds_selection.selection.set,
        GuiCollectionSet::Checked(vec![feed.into()]),
        "the selection still narrows to the subscription the find names"
    );
    assert!(
        core.gui.feeds_selection.picked_entry.saved().is_none(),
        "no entry stays picked for a list that holds none"
    );
}
