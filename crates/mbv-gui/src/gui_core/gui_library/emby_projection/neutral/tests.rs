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
use mbv_queue::ServiceKind;
use mbv_ui_model::browse::{BrowseLevel, BrowseResting, ServerRows};
use mbv_ui_model::feed::{FeedHomeVideoSelection, FeedHomeVideoState};
use mbv_ui_model::library_tab::LibraryTab;
use mbv_ui_model::tab_selection::TabSelection;

use super::*;
use crate::gui_core::ALL_KEY;
use crate::gui_core::test_support::gui_emby_select;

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
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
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
/// mode, with its root listing holding one folder per `(id, name)` pair and the
/// All group holding `items`: the state a landed root listing and feed fetch
/// leave, read with no Service behind it.
fn home_video_app(folders: &[(&str, &str)], clips: Vec<EmbyItem>) -> App {
    let mut app = make_app_stub();
    let mut library = make_item("YouTube", "CollectionFolder");
    library.id = LIB_ID.into();
    library.collection_type = "homevideos".into();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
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
        });
        library.feed_home_video = Some(FeedHomeVideoState {
            items: [(FeedHomeVideoSelection::All, clips)].into_iter().collect(),
            ..FeedHomeVideoState::default()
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
    let mut app = home_video_app(&[("f-1", "Channel 1"), ("f-2", "Channel 2")], Vec::new());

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

/// The text of each Fact cell of `row`, in column order: `None` for an empty
/// cell.
fn column_texts(row: &GuiListRowFrame) -> Vec<Option<&str>> {
    row.columns
        .iter()
        .map(|cell| cell.as_ref().map(|cell| cell.text.as_str()))
        .collect()
}

/// Contract (gui-library-first-layout design D8): a plain Emby list names the
/// Year, Runtime, and Genre columns and fills each from the item, an item that
/// holds no fact leaves its cell empty without shifting the others, no fact
/// rides the subtitle or the trailing text, and the item's cleaned overview is
/// the row's description.
#[test]
fn the_plain_rows_fill_the_year_runtime_and_genre_columns() {
    let _guard = TestStateDirGuard::new();
    let mut dated = movie("m-1", "A Movie", 1999);
    dated.runtime_ticks = 5400 * mbv_emby_model::TICKS_PER_SECOND;
    dated.genres = vec!["Drama".into(), String::new(), "Comedy".into()];
    dated.overview = "  A quiet http://example.com story.  ".into();
    let mut app = library_app(vec![dated, movie("m-2", "B Movie", 0)]);

    let frame = section_of(&mut app);

    assert_eq!(
        frame.list.header.columns,
        [
            GuiFactColumn::Year,
            GuiFactColumn::Runtime,
            GuiFactColumn::Genre
        ],
        "the plain list names the year, runtime, and genre columns"
    );
    let filled = row(&frame.list, "m-1");
    assert_eq!(
        column_texts(filled),
        [Some("1999"), Some("1:30:00"), Some("Drama/Comedy")],
        "the item's year, runtime, and non-empty genres fill the columns"
    );
    assert_eq!(
        filled.description.as_deref(),
        Some("A quiet story."),
        "the item's cleaned overview is the row's description"
    );
    assert!(
        filled.cells.subtitle.is_none() && filled.cells.trailing.is_none(),
        "no fact rides the subtitle or the trailing text"
    );
    let sparse = row(&frame.list, "m-2");
    assert_eq!(
        column_texts(sparse),
        [None, None, None],
        "an item that holds no fact keeps its cell empty"
    );
    assert!(
        sparse.description.is_none(),
        "an item with no overview fills no description"
    );
}

/// Contract (gui-library-first-layout design D8): the feed-group mode names the
/// Date and Runtime columns, fills the date from the item's `date_added`
/// (Emby `DateCreated`, the same field the list sorts by) rather than
/// `production_year`, and keeps the programme (root folder) as the row's
/// subtitle.
#[test]
fn the_feed_group_rows_fill_the_date_and_runtime_columns() {
    let _guard = TestStateDirGuard::new();
    let mut clip = movie("v-1", "A Clip", 2020);
    clip.item_type = "Video".into();
    clip.date_added = "2026-09-21T19:39:41.0000000Z".into();
    clip.runtime_ticks = 900 * mbv_emby_model::TICKS_PER_SECOND;
    clip.parent_id = "f-1".into();
    let mut app = home_video_app(&[("f-1", "Channel 1")], vec![clip]);

    let frame = section_of(&mut app);

    assert_eq!(
        frame.list.header.columns,
        [GuiFactColumn::Date, GuiFactColumn::Runtime],
        "the feed-group list names the date and runtime columns"
    );
    let painted = row(&frame.list, "v-1");
    assert_eq!(
        column_texts(painted),
        [Some("21 Sep"), Some("15:00")],
        "date_added fills the date column and the runtime the next"
    );
    assert_eq!(
        painted.cells.subtitle.as_deref(),
        Some("Channel 1"),
        "the programme stays under the title"
    );
    assert!(
        painted.cells.trailing.is_none(),
        "the date no longer rides the trailing text"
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
    gui_emby_select(&mut app, 0, "m-1");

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
/// row the window fills is the row the Hero shows. On entry, with no stored
/// pick, the frame names no row and carries no Hero (user direction
/// 2026-12-11).
#[test]
fn the_list_frame_carries_the_row_the_hero_shows() {
    let _guard = TestStateDirGuard::new();
    let mut app = library_app(vec![
        movie("m-1", "A Movie", 1999),
        movie("m-2", "B Movie", 2000),
    ]);

    let entered = section_of(&mut app);

    assert_eq!(
        entered.list.selected, None,
        "the frame names a row while no pick is stored"
    );
    assert!(
        entered.hero.is_none(),
        "the Hero paints while no pick is stored"
    );

    gui_emby_select(&mut app, 0, "m-2");
    let picked = section_of(&mut app);

    assert_eq!(
        picked.list.selected.as_ref().map(GuiRowKey::as_str),
        Some("m-2"),
        "the frame names the picked row"
    );
    assert_eq!(
        picked.hero.expect("the picked row's Hero paints").title,
        "B Movie",
        "the Hero shows the row the frame names"
    );
}
