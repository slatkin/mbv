//! Tests of the Favourites view's neutral frames (design D5, D6, D10): the
//! list's rows become flat leaves keyed by the item's stable Service id, the
//! picked row's Hero paints the plain Emby Hero's bands, and the Status bar's
//! location line names the destination, the view, and the picked row. The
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
use crate::bridge::frame::list::GuiRowRole;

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

/// The Favourites section frames over `app`.
fn section_of(app: &mut App) -> GuiLibrarySection {
    let projection =
        crate::gui_core::test_support::with_stub_gui(app, |core| core.gui_favourites_projection(0));
    section(
        Some(&projection),
        0,
        GuiDestinationKind::Library { lib_idx: 0 },
        Some("Movies"),
    )
    .expect("the library carries its Favourites list")
}

/// Contract (design D6): every favourite row becomes a flat leaf at depth
/// zero, keyed by the item's stable Service id, and the list paints no rail.
#[test]
fn each_favourite_row_becomes_a_flat_leaf_keyed_by_the_item_id() {
    let _guard = TestStateDirGuard::new();
    let mut app = favourites_app(vec![
        movie("movie-a", "Alpha Movie"),
        movie("movie-b", "Bravo Movie"),
    ]);

    let frame = section_of(&mut app);

    assert_eq!(frame.list.id, GuiListId::new("favourites:0"));
    assert_eq!(frame.list.shape, GuiListShape::Flat);
    let roles: Vec<GuiRowRole> = frame.list.rows.iter().map(|row| row.role).collect();
    assert_eq!(roles, [GuiRowRole::Leaf, GuiRowRole::Leaf]);
    let keys: Vec<&str> = frame.list.rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        ["movie-a", "movie-b"],
        "the row is keyed by the item's Service id"
    );
    assert_eq!(
        frame.list.letters, None,
        "the Favourites view paints no letter rail"
    );
}

/// Contract (design D5): the picked row's Hero paints the plain Emby Hero's
/// bands, so the item titles the header and the detail's label and no name
/// line paints.
#[test]
fn the_favourites_hero_paints_the_plain_heros_bands_for_the_picked_item() {
    let _guard = TestStateDirGuard::new();
    let mut app = favourites_app(vec![movie("movie-a", "A Movie")]);

    let frame = section_of(&mut app);

    let hero = frame.hero.expect("the picked row's Hero paints");
    assert_eq!(hero.header.title, "A Movie", "the item titles the header");
    assert_eq!(hero.detail.label, "A Movie", "the item labels the detail");
    assert_eq!(
        hero.detail.name, None,
        "the item is its own largest unit, so no name line paints"
    );
}

/// Contract (design D10): the location line is the destination's tab label,
/// the view's own label, and the picked row's title.
#[test]
fn the_location_line_names_the_destination_the_view_and_the_picked_row() {
    let _guard = TestStateDirGuard::new();
    let mut app = favourites_app(vec![movie("movie-a", "A Movie")]);

    let frame = section_of(&mut app);

    assert_eq!(frame.location, ["Movies", "Favourites", "A Movie"]);
}
