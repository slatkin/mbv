//! Tests of the GUI Library's List layout placement (gui-library-first-layout
//! design D7): the lists that offer a List layout carry one, Compact until
//! their destination's store holds another, a press on the layout switch writes
//! one destination's layout and nothing else, and the lists the
//! `gui-library-layouts` requirement excludes carry none. The read runs over a
//! stub `App`, so no Service, worker, or mock transport runs.

use super::*;
use crate::bridge::intent::GuiListAct;
use crate::gui_core::GuiListLayout;
use crate::gui_core::gui_library::{GuiLayoutList, list_layout};
use mbv_config::TabIdentity;
use mbv_queue::ServiceKind;
use mbv_ui_model::browse::{BrowseResting, ServerRows};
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
/// store holds another, and the Music tree and the Search results offer none.
#[rstest]
#[case(GuiLayoutList::Library(0), Some(GuiListLayout::Compact))]
#[case(GuiLayoutList::MusicTree, None)]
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

/// The stub's feed-group (home-video) library id, which the config names as a
/// feed-view library.
const FEED: &str = "lib-youtube";

/// The library's one root folder, which the list's collection selector offers
/// and the destination checks below.
const CHANNEL: &str = "f-1";

/// The row the destination has picked, the second row under the Oldest sort, so
/// a write that fell back to the first row would show.
const PICKED: &str = "clip-newer";

/// One clip of the feed-group list, dated the way the list's date sort reads it.
fn clip(id: &str, name: &str, date_added: &str) -> EmbyItem {
    let mut item = make_item(name, "Video");
    item.id = id.into();
    item.date_added = date_added.into();
    item
}

/// The two clips the list paints, the newer one second under the Oldest sort.
fn clips() -> Vec<EmbyItem> {
    vec![
        clip("clip-older", "Older", "2020-01-01T10:00:00.0000000Z"),
        clip("clip-newer", "Newer", "2026-01-01T10:00:00.0000000Z"),
    ]
}

/// A browse level over `items`, hanging off `parent_id`.
fn level(parent_id: &str, title: &str, items: Vec<EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        parent_id: parent_id.to_string(),
        title: title.to_string(),
        items,
        rows: ServerRows::new(0),
        resting: BrowseResting::new(0, 0),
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

/// A stub `App` whose feed-group library is the active destination: its root
/// listing holds one folder, and both the All group and that folder's group
/// carry the two clips, as a landed feed fetch leaves them. Both groups carry
/// the clips, so checking the folder keeps the list's rows and its pick.
fn feed_group_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("YouTube", "CollectionFolder");
    library.id = FEED.into();
    library.collection_type = "homevideos".into();
    library.is_folder = true;
    let mut tab = LibraryTab::new(library);
    tab.nav_stack
        .push(level(FEED, "YouTube", vec![channel(CHANNEL)]));
    tab.feed_home_video = Some(FeedHomeVideoState {
        items: [
            (FeedHomeVideoSelection::All, clips()),
            (FeedHomeVideoSelection::Folder(CHANNEL.into()), clips()),
        ]
        .into_iter()
        .collect(),
        ..FeedHomeVideoState::default()
    });
    app.push_library_for_test(tab);
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app.config_for_test(|config| config.feed_view_libraries.push("youtube".into()));
    app
}

/// A root folder row of the library's listing.
fn channel(id: &str) -> EmbyItem {
    let mut item = make_item("Channel 1", "Folder");
    item.id = id.into();
    item.is_folder = true;
    item
}

/// The destination facts a layout press must leave alone: its sort control, its
/// collection selector, its row pick, and its rows.
#[derive(Debug, PartialEq, Eq)]
struct ListFacts {
    sort: Option<GuiListSortFrame>,
    collections: Option<GuiCollections>,
    selected: Option<String>,
    rows: Vec<String>,
}

/// The facts of the active Emby destination's list, as the section's projection
/// reads them.
fn list_facts(core: &mut GuiCore) -> ListFacts {
    let projection = core.gui_emby_projection(0);
    ListFacts {
        sort: projection.sort,
        collections: projection.collections,
        selected: projection.selected,
        rows: projection.rows.iter().map(|row| row.id.clone()).collect(),
    }
}

/// The destination's list layout, as the header's own read returns it.
fn layout_of_presented_list(core: &mut GuiCore) -> Option<GuiListLayout> {
    list_layout(&core.app, &core.gui, GuiLayoutList::Library(0))
}

/// Contract (gui-library-first-layout design D7, the `gui-library-layouts`
/// requirement "A layout change keeps the pick and shows it"): a layout write
/// changes only the destination's List layout. The filter field's text is the
/// window's list state and its rows are the core's, so the core-owned
/// collection selection and row set stand for the filter here; the sort, that
/// selection, the pick, and the rows must survive the write. A feed-group
/// library paints the group tree, whose header carries no layout switch, so its
/// destination resolves no layout press at all (change
/// `homevideos-grouped-tree-view` design D1, D2); the write is driven directly.
#[test]
fn the_layout_act_writes_only_the_destinations_layout() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut app = feed_group_app();
    apply_gui_library_command(
        &mut app,
        GuiLibraryCommand::ListSort {
            target: GuiSortTarget::Library(0),
            sort: GuiListSort::Oldest,
        },
    );
    stub_gui_state(|gui| {
        // The feed-group tree's one open group is the destination's collection
        // selection: an open folder paints that folder checked.
        gui.emby_feed_open_groups.insert(
            0,
            Some(crate::gui_core::GuiEmbyFeedGroup::Folder(
                CHANNEL.to_string(),
            )),
        );
        gui.emby_libs
            .entry(0)
            .or_default()
            .picked_row
            .set(PICKED.to_string());
    });
    let before = with_stub_gui(&mut app, list_facts);
    assert_eq!(
        (
            before.sort.as_ref().map(|frame| frame.active),
            before.selected.as_deref(),
            before.rows.clone(),
            before
                .collections
                .as_ref()
                .map(|collections| collections.all),
        ),
        (
            Some(GuiListSort::Oldest),
            Some(PICKED),
            vec!["clip-older".to_string(), "clip-newer".to_string()],
            Some(false),
        ),
        "the destination opens on the Oldest sort, both rows, the second row picked, and a checked folder"
    );
    assert_eq!(
        with_stub_gui(&mut app, layout_of_presented_list),
        Some(GuiListLayout::Compact),
        "the destination paints the Compact list before the press"
    );

    let command = GuiLibraryCommand::ListLayout {
        target: GuiLayoutList::Library(0),
        layout: GuiListLayout::Large,
    };

    apply_gui_library_command(&mut app, command);
    assert_eq!(
        with_stub_gui(&mut app, layout_of_presented_list),
        Some(GuiListLayout::Large),
        "the header's layout follows the destination's store"
    );
    assert_eq!(
        with_stub_gui(&mut app, list_facts),
        before,
        "the layout write leaves the sort, the collections, the pick, and the rows alone"
    );
    assert_eq!(
        with_stub_gui(&mut app, |core| core
            .resolve_library_list(&GuiListAct::Layout(GuiListLayout::Large))),
        None,
        "the tree's header paints no layout switch, so no press resolves one"
    );
}
