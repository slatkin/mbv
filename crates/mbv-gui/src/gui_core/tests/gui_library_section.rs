//! Tests of the Library's cut-over contract (`gui-component-architecture`
//! task 13.10, design D6): switching to a presented destination makes the core
//! mint that destination's section, so the outgoing section frame carries its
//! list and, where the destination paints one, its Hero, and — change
//! `library-summary-panel` design D1 — its summary panel. The fixtures seed a
//! stub `App` alone, so no Service, worker, or mock transport runs.

use super::*;
use crate::bridge::frame::library::{GuiLibraryPinFrame, GuiLibrarySection, GuiLibraryTabFrame};
use crate::gui_core::gui_library::{GuiEmbyRootItems, GuiGroupAlbums};
use mbv_config::{GuiRailPin, TabIdentity};
use mbv_queue::ServiceKind;
use rstest::rstest;

const MUSIC_LIB: &str = "lib-music";
const SHOWS_LIB: &str = "lib-tv";
const GROUP: &str = "grp-hiphop";

/// One browse level over `items`, hanging off `parent_id`.
fn level(parent_id: &str, title: &str, items: Vec<mbv_emby_model::EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        parent_id: parent_id.to_string(),
        title: title.to_string(),
        items,
        rows: mbv_ui_model::browse::ServerRows::new(0),
        resting: mbv_ui_model::browse::BrowseResting::new(0, 0),
        item_types: None,
        unplayed_only: false,
        sort_by: "SortName".to_string(),
        sort_order: "Ascending".to_string(),
        loading: false,
        all_items: None,
        letter_filter: None,
        tv_content_mode: None,
    }
}

/// An Emby item of one type, named `name`.
fn item(id: &str, name: &str, item_type: &str) -> mbv_emby_model::EmbyItem {
    let mut item = make_item(name, item_type);
    item.id = id.to_string();
    item.sort_name = name.to_string();
    item
}

/// A library tab of `id` and `name` with `collection_type`, holding `levels`.
fn library_tab(
    id: &str,
    name: &str,
    collection_type: &str,
    levels: Vec<BrowseLevel>,
) -> mbv_ui_model::library_tab::LibraryTab {
    let mut library = item(id, name, "CollectionFolder");
    library.collection_type = collection_type.to_string();
    library.is_folder = true;
    let mut tab = mbv_ui_model::library_tab::LibraryTab::new(library);
    tab.nav_stack.extend(levels);
    tab
}

/// A stub `App` holding every presented destination with one row, so each
/// destination's projection mints a Hero for that row.
fn destinations_app() -> App {
    let mut app = make_app_stub();
    app.seed_home_content_for_test(vec![item("home-movie", "Home Movie", "Movie")]);

    // Emby library 0: Grouped Music, one group holding one album.
    app.push_library_for_test(library_tab(
        MUSIC_LIB,
        "Music",
        "music",
        vec![
            level(
                MUSIC_LIB,
                "Music",
                vec![item(GROUP, "Hip-Hop", "MusicArtist")],
            ),
            level(GROUP, "Hip-Hop", Vec::new()),
        ],
    ));
    // Emby library 1: Shows, one series, its open level already on All.
    app.push_library_for_test(library_tab(
        SHOWS_LIB,
        "Shows",
        "tvshows",
        vec![level(
            SHOWS_LIB,
            "Shows",
            vec![item("series-a", "Series A", "Series")],
        )],
    ));
    app.edit_library_for_test(1, |tab| {
        tab.tv_content_mode = Some(mbv_queue::TvContentMode::All);
    });
    // Emby library 2: a plain mixed library, one movie.
    app.push_library_for_test(library_tab("lib-mixed", "Library", "mixed", Vec::new()));

    let mut album = item("alb-ill", "Licensed to Ill", "MusicAlbum");
    album.artist = "Beastie Boys".to_string();
    app.seed_music_levels_for_test(&["group", "album"]);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.music_albums
            .entry(MusicDestination::emby(0))
            .or_default()
            .insert(
                GROUP.to_string(),
                GuiGroupAlbums::Loaded(vec![mbv_emby::music_album(&album)]),
            );
        gui.emby_roots.insert(
            2,
            GuiEmbyRootItems::Loaded(vec![item("movie-a", "A Movie", "Movie")]),
        );
    });

    // Audiobookshelf library 0: one book; library 1: one show with one episode.
    app.seed_gui_abs_libraries_for_test();
    let book: SeededAbsBook<'_> = (
        "book-a",
        "A Book",
        Some("An Author"),
        "author",
        3600.0,
        None,
    );
    app.seed_gui_abs_books_for_test(0, &[book]);
    app.seed_gui_podcast_shows_for_test(1, &[("show-a", "Show A")]);
    app.seed_gui_podcast_episodes_for_test(
        1,
        "show-a",
        None,
        &[("ep-a", "An Episode", None, Some(1_700_000_000), Some(600.0))],
    );

    // The Feeds destination: one subscription whose fetch landed one entry.
    app.seed_gui_feeds_for_test(&[("Feed A", "https://example.test/a")]);
    app.send_gui_feed_fetch_result_for_test(0, &[("An Entry", Some(300))]);
    assert!(
        app.drain_feed_tab_results_for_test(),
        "the feed fetch landed"
    );

    app
}

/// The section the core mints for the active destination over the stub `App`.
fn section_of(app: &mut App) -> GuiLibrarySection {
    crate::gui_core::test_support::with_stub_gui(app, GuiCore::gui_library_section)
        .expect("the presented destination paints its section")
}

/// The section the core mints for the active destination with `pins` in the
/// rail store, in that order.
fn section_with_pins(app: &mut App, pins: &[GuiRailPin]) -> GuiLibrarySection {
    stub_gui_state(|gui| gui.rail_pins.seed(pins));
    section_of(app)
}

/// The pin of the Grouped Music destination the fixtures seed at Emby library
/// index 0: its stable library identity.
fn music_pin() -> GuiRailPin {
    GuiRailPin::Destination {
        destination: TabIdentity::ServiceLibrary {
            kind: ServiceKind::Emby,
            library_id: MUSIC_LIB.to_string(),
        },
    }
}

/// A pin of an Emby library the stub `App` does not present.
fn absent_pin() -> GuiRailPin {
    GuiRailPin::Destination {
        destination: TabIdentity::ServiceLibrary {
            kind: ServiceKind::Emby,
            library_id: "lib-gone".to_string(),
        },
    }
}

/// Contract (task 13.10, design D6): switching to a presented destination
/// sends its list frame and no Hero frame, because nothing is picked on open
/// (user direction 2026-12-11). The list identity names the destination's own
/// projection, so a section minted for another destination fails the case.
#[rstest]
#[case::home(TabSelection::Home, "library:home")]
#[case::music(TabSelection::library(ServiceKind::Emby, 0), "music:emby:0")]
#[case::shows(TabSelection::library(ServiceKind::Emby, 1), "shows:1")]
#[case::emby(TabSelection::library(ServiceKind::Emby, 2), "emby:2")]
#[case::audiobooks(TabSelection::library(ServiceKind::Audiobookshelf, 0), "audiobooks:0")]
#[case::podcasts(
    TabSelection::library(ServiceKind::Audiobookshelf, 1),
    "podcasts:1:tree"
)]
#[case::feeds(TabSelection::Feeds, "library:feeds")]
fn switching_to_a_destination_sends_its_list_and_hero_frames(
    #[case] tab: TabSelection,
    #[case] list_id: &str,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = destinations_app();
    app.seed_active_tab_for_test(tab);

    let section = section_of(&mut app);

    assert!(
        section.list.id.to_string().starts_with(list_id),
        "the section carries the destination's list: {}",
        section.list.id
    );
    assert!(
        section.hero.is_none(),
        "the destination sends a Hero frame while nothing is picked"
    );
}

/// Contract of change `library-summary-panel` (row 3.1): the painted Library
/// section carries the Shows projection's summary frame, so the panel a
/// destination mints survives the section assembly. Guards the dropped-summary
/// defect at `gui_core/gui_library/section.rs`, where the section is rebuilt
/// from the destination's frames.
#[test]
fn the_shows_section_carries_its_summary_frame() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = destinations_app();
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 1));

    let section = section_of(&mut app);

    let summary = section
        .summary
        .expect("the Shows section carries its summary panel");
    assert_eq!(
        summary.id.to_string(),
        "summary:shows:1",
        "the section paints the Shows summary list, not another destination's"
    );
}

/// Contract (design D5 of `add-miniview-navigation-rail`): the painted Library
/// section carries the rail's pins in pin order, and a destination pin carries
/// the presented tab the rail paints for it, so a pin the catalog presents
/// shows its section.
#[test]
fn the_section_carries_the_pins_in_pin_order() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = destinations_app();
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));

    let section = section_with_pins(
        &mut app,
        &[GuiRailPin::Queue, music_pin(), GuiRailPin::Playlists],
    );

    let pinned: Vec<GuiRailPin> = section
        .rail_pins
        .iter()
        .map(|entry| entry.pin.clone())
        .collect();
    assert_eq!(
        pinned,
        vec![GuiRailPin::Queue, music_pin(), GuiRailPin::Playlists],
        "the rail paints the pins in the order the user made them"
    );
    assert_eq!(
        section.rail_pins[1].tab,
        Some(GuiLibraryTabFrame {
            position: 1,
            label: "Music".to_string(),
            icon: GuiLibraryIcon::Music,
            identity: TabIdentity::ServiceLibrary {
                kind: ServiceKind::Emby,
                library_id: MUSIC_LIB.to_string(),
            },
        }),
        "the Music pin carries the tab the top bar paints"
    );
}

/// Contract (design D5 of `add-miniview-navigation-rail`): a pin that resolves
/// to no presented destination is left out of the section, and the pins after
/// it keep their order.
#[test]
fn a_pin_whose_library_is_not_presented_is_left_out() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = destinations_app();
    app.seed_active_tab_for_test(TabSelection::Home);

    let section = section_with_pins(&mut app, &[absent_pin(), GuiRailPin::Queue]);

    assert_eq!(
        section.rail_pins,
        vec![GuiLibraryPinFrame {
            pin: GuiRailPin::Queue,
            tab: None,
        }],
        "the absent library's pin paints nothing, and the Queue pin follows"
    );
}
