//! Tests of the GUI Library's List layout placement (gui-library-first-layout
//! design D7): the lists that offer a List layout carry one, Compact until
//! their destination's store holds another, and the lists the
//! `gui-library-layouts` requirement excludes carry none. The read runs over a
//! stub `App`, so no Service, worker, or mock transport runs.

use super::*;
use crate::gui_core::GuiListLayout;
use crate::gui_core::gui_library::{GuiLayoutList, list_layout};
use mbv_config::TabIdentity;
use rstest::rstest;

/// A stub `App` whose plain Movies library is the presented Emby library at
/// index 0, so the plain library case resolves the destination identity the
/// layout store keys.
fn movies_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("Movies", "CollectionFolder");
    library.id = "lib-movies".into();
    library.collection_type = "movies".into();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app
}

/// Contract (design D7; the `gui-library-layouts` requirement): a plain Emby
/// library's flat list offers a List layout, Compact until its destination's
/// store holds another, and the Music tree, the Shows Upcoming list, and the
/// Search results offer none.
#[rstest]
#[case(GuiLayoutList::Library(0), Some(GuiListLayout::Compact))]
#[case(GuiLayoutList::MusicTree, None)]
#[case(GuiLayoutList::ShowsUpcoming, None)]
#[case(GuiLayoutList::Search, None)]
fn the_layout_placement_follows_the_named_lists(
    #[case] list: GuiLayoutList,
    #[case] expected: Option<GuiListLayout>,
) {
    let mut app = movies_app();
    with_stub_gui(&mut app, |core| {
        assert_eq!(list_layout(&core.app, &core.gui, list), expected);
    });
    // The read is the destination's own store, not a Compact constant: a
    // layout the store holds is the one the list paints.
    with_stub_gui(&mut app, |core| {
        core.gui
            .list_layouts
            .push((TabIdentity::Home, GuiListLayout::Large));
        assert_eq!(
            list_layout(&core.app, &core.gui, GuiLayoutList::Home),
            Some(GuiListLayout::Large)
        );
    });
}
