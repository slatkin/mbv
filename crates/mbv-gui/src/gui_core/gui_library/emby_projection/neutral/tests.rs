//! Tests of the plain Emby library's and the Favourites view's neutral frames
//! (design D5, D6): the shared Emby play state reaches the row in both lists
//! alike, and the Emby Hero's heart addresses the selected item. The
//! projections read the seeded stores alone, so no Service, worker, or mock
//! transport runs.

use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_ui_model::browse::{BrowseLevel, BrowseResting, ServerRows};
use mbv_ui_model::library_tab::LibraryTab;
use mbv_ui_model::tab_selection::TabSelection;

use super::*;
use crate::gui_core::ALL_KEY;

const LIB_ID: &str = "lib-mixed";

/// One movie of `year`, named `name`.
fn movie(id: &str, name: &str, year: u32) -> EmbyItem {
    let mut item = make_item(name, "Movie");
    item.id = id.to_string();
    item.production_year = year;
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

/// One root folder of a home-video library: a category the selector offers.
fn folder(id: &str, name: &str) -> EmbyItem {
    let mut item = make_item(name, "Folder");
    item.id = id.to_string();
    item.is_folder = true;
    item
}

/// A stub `App` whose `YouTube` home-video library is active in the feed-group
/// mode, with its root listing holding one folder per `(id, name)` pair: the
/// state a landed root listing leaves, read with no Service behind it.
fn home_video_app(folders: &[(&str, &str)]) -> App {
    let mut app = make_app_stub();
    let mut library = make_item("YouTube", "CollectionFolder");
    library.id = LIB_ID.into();
    library.collection_type = "homevideos".into();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::EmbyLibrary(0));
    app.config_for_test(|config| config.feed_view_libraries.push("youtube".into()));
    let items = folders.iter().map(|(id, name)| folder(id, name)).collect();
    app.edit_library_for_test(0, |library| {
        library.nav_stack.push(BrowseLevel {
            parent_id: LIB_ID.to_owned(),
            title: "YouTube".to_owned(),
            items,
            rows: ServerRows::new(0),
            resting: BrowseResting::new(0, 0),
            item_types: None,
            unplayed_only: false,
            sort_by: "SortName".to_owned(),
            sort_order: "Ascending".to_owned(),
            loading: false,
            all_items: None,
            letter_filter: None,
            tv_content_mode: None,
            music_grouping: None,
        });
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

/// Contract (user requirement, one view dropdown): the home-video library's
/// header carries one dropdown — the collection selector's own frame — whose
/// entries are All, every category the library lists, and Favourites.
#[test]
fn the_home_video_header_carries_one_dropdown_over_categories_and_favourites() {
    let _guard = TestStateDirGuard::new();
    let mut app = home_video_app(&[("f-1", "Channel 1"), ("f-2", "Channel 2")]);

    let frame = section_of(&mut app);
    let choices = &frame.list.header.choices;

    assert_eq!(choices.len(), 1, "the header mints one dropdown");
    assert_eq!(
        choices[0].id.as_str(),
        COLLECTIONS_CHOICE_ID,
        "the one dropdown is the frame the core resolves"
    );
    let keys: Vec<&str> = choices[0]
        .entries
        .iter()
        .map(|entry| entry.key.as_str())
        .collect();
    assert_eq!(
        keys,
        [ALL_KEY, "f-1", "f-2", "favourites"],
        "the dropdown offers All, every category, and Favourites"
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

/// Contract (design D6, D11): the list frame carries the core's pick, so the
/// row the window fills is the row the Hero shows — on entry, with no stored
/// pick, the first row.
#[test]
fn the_list_frame_carries_the_row_the_hero_shows() {
    let _guard = TestStateDirGuard::new();
    let mut app = library_app(vec![
        movie("m-1", "A Movie", 1999),
        movie("m-2", "B Movie", 2000),
    ]);

    let frame = section_of(&mut app);

    assert_eq!(
        frame.list.selected.as_ref().map(GuiRowKey::as_str),
        Some("m-1"),
        "the frame names the first row while no pick is stored"
    );
    assert_eq!(
        frame
            .hero
            .expect("the picked row's Hero paints")
            .header
            .title,
        "A Movie",
        "the Hero shows the row the frame names"
    );
}
