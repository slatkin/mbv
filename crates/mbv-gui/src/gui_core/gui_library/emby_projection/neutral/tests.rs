//! Tests of the plain Emby library's and the Favourites view's neutral frames
//! (design D5, D6): each projected row becomes the neutral row of its role,
//! the shared Emby play state reaches the row in both lists alike, and the
//! Emby Hero titles its header and its detail with the item itself. The
//! projections read the seeded stores alone, so no Service, worker, or mock
//! transport runs.

use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_ui_model::library_tab::LibraryTab;
use mbv_ui_model::tab_selection::TabSelection;

use super::*;

const LIB_ID: &str = "lib-mixed";

/// One movie of `year`, named `name`.
fn movie(id: &str, name: &str, year: u32) -> EmbyItem {
    let mut item = make_item(name, "Movie");
    item.id = id.to_string();
    item.production_year = year;
    item
}

/// One audio track, whose stored played fact the shared derivation ignores.
fn played_song(id: &str) -> EmbyItem {
    let mut item = make_item("Song", "Audio");
    item.id = id.to_string();
    item.media_type = "Audio".into();
    item.played = true;
    item
}

/// A stub `App` whose plain mixed library is active, with the root-list store
/// holding `items`: the state a landed fetch leaves, read with no Service
/// behind it.
fn library_app(items: Vec<EmbyItem>) -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Library", "CollectionFolder");
    library.id = LIB_ID.into();
    library.collection_type = "mixed".into();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::EmbyLibrary(0));
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.emby_roots.insert(
            0,
            crate::gui_core::gui_library::GuiEmbyRootItems::Loaded(items),
        );
    });
    app
}

/// The active destination's section frames over `app`.
fn section_of(app: &mut App) -> GuiLibrarySection {
    crate::gui_core::test_support::with_stub_gui(app, |core| section(core, 0, Some("Library")))
        .expect("the library paints its section")
}

/// The row `key` names in `frame`.
fn row<'a>(frame: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    frame
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .expect("the list carries the row")
}

/// Contract (design D6): the plain library's rows become flat leaves at depth
/// zero, keyed by the item's stable Service id, under one `Heading` row per
/// run of one sort letter.
#[test]
fn each_plain_row_becomes_a_leaf_under_one_heading_per_letter_run() {
    let _guard = TestStateDirGuard::new();
    let mut app = library_app(vec![
        movie("m-1", "Movie One", 1999),
        movie("m-2", "Movie Two", 2000),
        movie("m-3", "9th Street", 2001),
    ]);

    let frame = section_of(&mut app);

    let roles: Vec<GuiRowRole> = frame.list.rows.iter().map(|row| row.role).collect();
    assert_eq!(
        roles,
        [
            GuiRowRole::Heading,
            GuiRowRole::Leaf,
            GuiRowRole::Leaf,
            GuiRowRole::Heading,
            GuiRowRole::Leaf,
        ],
        "one heading per letter run, and one leaf per item"
    );
    let keys: Vec<&str> = frame.list.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        ["emby-letter:M", "m-1", "m-2", "emby-letter:#", "m-3"],
        "the heading is keyed by its letter and the leaf by the item id"
    );
}

/// Contract ("An Emby library row carries the shared play state"): the same
/// played item carries the same mark in the plain library and in the
/// Favourites list, because both lists read the one shared play state.
#[test]
fn the_same_item_carries_the_same_play_mark_in_the_plain_and_favourites_lists() {
    let _guard = TestStateDirGuard::new();
    let mut played = movie("m-1", "A Movie", 1999);
    played.played = true;
    let mut app = library_app(vec![played.clone()]);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.favourites.insert(
            LIB_ID.to_owned(),
            crate::gui_core::gui_library::GuiSectionRequest::landed(vec![played]),
        );
    });

    let plain = section_of(&mut app);
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.library_views.insert(0, GuiLibraryView::Favourites);
    });
    let favourites = section_of(&mut app);

    assert_eq!(
        row(&plain.list, "m-1").play,
        Some(GuiHomeRowStateFrame::Played),
        "a played item's row carries the played mark"
    );
    assert_eq!(
        row(&favourites.list, "m-1").play,
        row(&plain.list, "m-1").play,
        "both lists carry the one shared play state, so the mark is the same"
    );
}

/// Contract ("An Emby library row carries the shared play state", the music
/// exception): a played music row carries no played mark, so the window paints
/// the ordinary row.
#[test]
fn a_played_music_row_carries_no_played_mark() {
    let _guard = TestStateDirGuard::new();
    let mut app = library_app(vec![played_song("a-1")]);

    let frame = section_of(&mut app);

    assert_eq!(
        row(&frame.list, "a-1").play,
        Some(GuiHomeRowStateFrame::Ordinary),
        "the music exception leaves the played fact unmarked"
    );
}

/// Contract (design D5): the item is its own largest unit, so it titles the
/// Hero's header and the detail's label, no name line paints, and a plain
/// library's Hero carries no list band.
#[test]
fn the_hero_titles_the_header_and_the_detail_with_the_item_name() {
    let _guard = TestStateDirGuard::new();
    let mut app = library_app(vec![movie("m-1", "A Movie", 1999)]);

    let frame = section_of(&mut app);

    let hero = frame.hero.expect("the selected row's Hero paints");
    assert_eq!(hero.header.title, "A Movie", "the item titles the header");
    assert_eq!(hero.detail.label, "A Movie", "the item labels the detail");
    assert_eq!(
        hero.detail.name, None,
        "the item is its own largest unit, so no name line paints"
    );
    assert!(
        !hero.detail.name_episode,
        "a detail without a parent names no episode"
    );
    assert_eq!(
        hero.body,
        GuiHeroBodyFrame::None,
        "a plain library's Hero carries no list band"
    );
}

/// Contract (design D5): the heart addresses the selected item by its stable
/// key and carries its favourite state.
#[test]
fn the_hero_heart_addresses_the_item_with_its_favourite_state() {
    let _guard = TestStateDirGuard::new();
    let mut favourite = movie("m-1", "A Movie", 1999);
    favourite.is_favorite = true;
    let mut app = library_app(vec![favourite]);

    let frame = section_of(&mut app);

    let hero = frame.hero.expect("the selected row's Hero paints");
    assert_eq!(
        hero.favourite,
        Some(GuiHeroFavouriteFrame {
            item: GuiRowKey::new("m-1"),
            favourite: true,
        }),
        "the heart names the item and shows its state"
    );
}
