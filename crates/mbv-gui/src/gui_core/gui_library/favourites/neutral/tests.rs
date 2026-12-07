//! Tests of the Favourites view's neutral frames (design D6): the list's rows
//! are keyed by the item's stable Service id, so a row act names the item. The
//! projection reads the seeded store alone, so no Service, worker, or mock
//! transport runs.

use mbv_client_core::App;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_emby_model::EmbyItem;
use mbv_emby_model::test_support::make_item;
use mbv_ui_model::library_tab::LibraryTab;
use mbv_ui_model::tab_selection::TabSelection;

use super::*;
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
    library.collection_type = "movies".into();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::EmbyLibrary(0));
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
