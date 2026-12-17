//! Tests of the Favourites view's neutral frames (design D6): the list's rows
//! are keyed by the item's stable Service id, so a row act names the item. The
//! projection reads the seeded store alone, so no Service, worker, or mock
//! transport runs.

use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_queue::ServiceKind;
use mbv_ui_model::library_tab::LibraryTab;
use mbv_ui_model::tab_selection::TabSelection;

use super::*;
use crate::bridge::frame::list::GuiFactColumn;
use crate::gui_core::gui_library::{GuiLayoutList, list_layout};

const LIB_ID: &str = "lib-movies";

/// One favourite movie, named `name`.
fn movie(id: &str, name: &str) -> EmbyItem {
    let mut item = make_item(name, "Movie");
    item.id = id.to_string();
    item.is_favorite = true;
    item
}

/// A stub `App` whose plain Movies library is the active destination, whose
/// Favourites store holds `items`, and whose view is Favourites: the shape a
/// press on the view dropdown leaves.
fn favourites_app(items: Vec<EmbyItem>) -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Movies", "CollectionFolder");
    library.id = LIB_ID.into();
    library.collection_type = "musicvideos".into();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.favourites.insert(
            LIB_ID.to_owned(),
            crate::gui_core::gui_library::GuiSectionRequest::landed(items),
        );
        gui.library_views.insert(0, GuiLibraryView::Favourites);
    });
    app
}

/// The Favourites section frames over `app`, with the List layout its
/// library's store holds.
fn section_of(app: &mut App) -> GuiLibrarySection {
    let (projection, layout) = crate::gui_core::test_support::with_stub_gui(app, |core| {
        let projection = core.gui_favourites_projection(0);
        let layout = list_layout(&core.app, &core.gui, GuiLayoutList::Library(0));
        (projection, layout)
    });
    section(
        Some(&projection),
        0,
        GuiDestinationKind::Library { lib_idx: 0 },
        layout,
        Some("Movies"),
    )
    .expect("the library carries its Favourites list")
}

/// Contract (gui-library-first-layout design D8): the Favourites list names the
/// Year, Runtime, and Genre columns, the order the plain library names, and
/// fills them from the same row mapping, an empty fact leaving its cell empty.
#[test]
fn the_favourites_list_fills_the_year_runtime_and_genre_columns() {
    let _guard = TestStateDirGuard::new();
    let mut dated = movie("movie-a", "Alpha Movie");
    dated.production_year = 1999;
    dated.runtime_ticks = 900 * mbv_emby_model::TICKS_PER_SECOND;
    dated.genres = vec!["Drama".to_string()];
    let mut app = favourites_app(vec![dated, movie("movie-b", "Bravo Movie")]);

    let frame = section_of(&mut app);

    assert_eq!(
        frame.list.header.columns,
        [
            GuiFactColumn::Year,
            GuiFactColumn::Runtime,
            GuiFactColumn::Genre
        ],
        "the Favourites list names the year, runtime, and genre columns"
    );
    let cells = |key: &str| -> Vec<Option<String>> {
        frame
            .list
            .rows
            .iter()
            .find(|row| row.key.as_str() == key)
            .expect("the list paints the favourite")
            .columns
            .iter()
            .map(|cell| cell.as_ref().map(|cell| cell.text.clone()))
            .collect()
    };
    assert_eq!(
        cells("movie-a"),
        [
            Some("1999".into()),
            Some("15:00".into()),
            Some("Drama".into())
        ],
        "the item's year, runtime, and genre fill the columns"
    );
    assert_eq!(
        cells("movie-b"),
        [None, None, None],
        "an item that holds no fact keeps its cell empty"
    );
}

/// Contract (design D6): every favourite row is keyed by the item's stable
/// Service id, so a row act names the item itself.
#[test]
fn each_favourite_row_is_keyed_by_the_item_id() {
    let _guard = TestStateDirGuard::new();
    let mut app = favourites_app(vec![
        movie("movie-a", "Alpha Movie"),
        movie("movie-b", "Bravo Movie"),
    ]);

    let frame = section_of(&mut app);

    let keys: Vec<&str> = frame.list.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        ["movie-a", "movie-b"],
        "the row is keyed by the item's Service id"
    );
}
