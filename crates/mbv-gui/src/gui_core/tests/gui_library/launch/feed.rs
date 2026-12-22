//! A feed-view `homevideos` library's launch entries (change
//! `homevideos-grouped-tree-view` design D6): the tree's one open category band
//! saves under the launch file's `EmbyFeed` collection target and the `Incoming`
//! band's rolling window saves in `incoming_windows`, an entry an older
//! build wrote migrates to the folder it checked, and a destination this session
//! does not present keeps both across an early save. The fixtures hold no Emby
//! client, so a restore's lazy load starts no request: that load is the
//! lazy-load tests' contract, and the restore runs the tree's own open.

use super::*;
use crate::gui_core::gui_library::emby_feed::GuiEmbyFeedGroup;
use mbv_ui_model::feed::IncomingWindow;

/// The stub's feed-view library id, which the config names as a feed-view
/// library.
const FEED: &str = "lib-youtube";

/// One root folder of the library's listing.
fn folder_item(id: &str, name: &str) -> EmbyItem {
    let mut item = make_item(name, "Folder");
    item.id = id.into();
    item.is_folder = true;
    item
}

/// A stub `App` whose one Emby library is a feed-view `homevideos` library over
/// a landed root listing of two folders: the catalog a feed-tree launch entry
/// resolves against.
fn feed_launch_app() -> App {
    let mut app = make_app_stub();
    let mut library = make_item("YouTube", "CollectionFolder");
    library.id = FEED.into();
    library.collection_type = "homevideos".into();
    library.is_folder = true;
    let mut tab = LibraryTab::new(library);
    tab.nav_stack.push(level(
        FEED,
        "YouTube",
        vec![
            folder_item("folder-1", "Channel 1"),
            folder_item("folder-2", "Channel 2"),
        ],
    ));
    app.push_library_for_test(tab);
    app.config_for_test(|config| config.feed_view_libraries.push("youtube".into()));
    app
}

/// The open band the GUI holds for the stub's one feed-view library.
fn open_feed_band() -> Option<GuiEmbyFeedGroup> {
    stub_gui_state(|gui| gui.emby_feed_open_groups.open(0).cloned())
}

/// The rolling window the GUI holds for the stub's one feed-view library, in
/// the summary panel's shared window table (change `library-summary-panel`
/// design D6).
fn incoming_window_held() -> IncomingWindow {
    stub_gui_state(|gui| gui.incoming_window(&emby_library_identity(FEED)))
}

/// A saved location whose feed-view destination holds `keys` as its open band
/// and `days` as its `Incoming` window.
fn feed_location(
    keys: &[&str],
    days: mbv_config::GuiLaunchIncomingDays,
) -> mbv_config::GuiLaunchState {
    let destination = emby_library_identity(FEED);
    mbv_config::GuiLaunchState {
        version: mbv_config::GUI_LAUNCH_STATE_VERSION,
        destination: destination.clone(),
        collections: vec![mbv_config::GuiDestinationCollections {
            destination: destination.clone(),
            target: mbv_config::GuiLaunchCollectionTarget::EmbyFeed,
            group_ids: keys.iter().map(ToString::to_string).collect(),
            order: None,
            picks: Vec::new(),
        }],
        sorts: Vec::new(),
        layouts: Vec::new(),
        pinned: false,
        picks: Vec::new(),
        playlists_pick: None,
        incoming_windows: vec![mbv_config::GuiLaunchIncomingWindow { destination, days }],
        summary_prefs: Vec::new(),
        view_modes: Vec::new(),
        rail_pins: Vec::new(),
    }
}

/// Restore `state` over a fresh feed-view app: the two launch phases a start
/// runs, as a client runs them.
fn restore_location(state: &mbv_config::GuiLaunchState) {
    let mut app = feed_launch_app();
    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut app, state),
        GuiLaunchOpen::Opened(_)
    ));
    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut app,
        state,
        &mbv_config::TabIdentity::Home
    ));
}

/// Contract (design D6): the band the tree has open and the rolling window it
/// covers survive a save and a restart, the band under the launch file's
/// `EmbyFeed` target and the window in `incoming_windows`.
#[test]
fn a_saved_feed_open_group_and_window_restore() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut source = feed_launch_app();
    source.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    stub_gui_state(|gui| {
        gui.emby_feed_open_groups
            .set(0, Some(GuiEmbyFeedGroup::Folder("folder-1".into())));
        gui.set_incoming_window(emby_library_identity(FEED), IncomingWindow::Days14);
    });

    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut source, |core| core.gui_launch_state());
    let entry = saved.collections.first().expect("the open band saves");
    assert_eq!(entry.destination, emby_library_identity(FEED));
    assert_eq!(
        entry.target,
        mbv_config::GuiLaunchCollectionTarget::EmbyFeed
    );
    assert_eq!(entry.group_ids, ["folder:folder-1".to_string()].as_slice());
    assert_eq!(
        saved.incoming_windows,
        vec![mbv_config::GuiLaunchIncomingWindow {
            destination: emby_library_identity(FEED),
            days: mbv_config::GuiLaunchIncomingDays::Days14,
        }],
        "the window saves under the destination's stable identity"
    );

    mbv_config::save_gui_launch_state(&saved).expect("the snapshot is written");
    let loaded = mbv_config::load_gui_launch_state().expect("the snapshot is read");

    // The Client state belongs to one Client, so the fresh start begins with a
    // fresh one: the band and the window must come from the file.
    stub_gui_state(|state| {
        *state = crate::gui_core::GuiClientState::new(false);
    });
    restore_location(&loaded);

    assert_eq!(
        open_feed_band(),
        Some(GuiEmbyFeedGroup::Folder("folder-1".into())),
        "the saved band reopens through the tree's own open"
    );
    assert_eq!(
        incoming_window_held(),
        IncomingWindow::Days14,
        "the saved window installs on the destination it names"
    );
}

/// Contract (design D6): a feed entry an older build wrote migrates to the band
/// it named — the dropdown's single checked folder — and to nothing when the set
/// was `All`, held several folders, or names a folder the library no longer
/// lists. The `incoming` and `favourites` keys name summary bands the panel
/// paints now, so they open no band (change `library-summary-panel` design D6;
/// the `summary` test module owns that migration).
#[rstest]
#[case::saved_folder(&["folder:folder-2"], Some(GuiEmbyFeedGroup::Folder("folder-2".into())))]
#[case::legacy_folder(&["folder-2"], Some(GuiEmbyFeedGroup::Folder("folder-2".into())))]
#[case::lost_folder(&["folder-gone"], None)]
#[case::lost_saved_folder(&["folder:folder-gone"], None)]
#[case::old_all(&[], None)]
#[case::old_multi_folder(&["folder-1", "folder-2"], None)]
fn a_saved_feed_entry_migrates_to_its_band(
    #[case] keys: &[&str],
    #[case] expected: Option<GuiEmbyFeedGroup>,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();

    restore_location(&feed_location(
        keys,
        mbv_config::GuiLaunchIncomingDays::Days7,
    ));

    assert_eq!(open_feed_band(), expected);
}

/// Contract (design D6): a feed-view destination this session does not present
/// keeps its saved band and window across an early save, so a start that saves
/// before the other Service connects never drops them.
#[test]
fn an_unpresented_feed_destination_keeps_its_band_and_window() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let state = feed_location(&["incoming"], mbv_config::GuiLaunchIncomingDays::Days30);
    // A catalog is presented, and it is not the saved feed-view library: the
    // entry resolves to no destination this session serves.
    let mut app = aggregate_launch_app();

    assert!(matches!(
        crate::gui_core::test_support::open_launch_destination(&mut app, &state),
        GuiLaunchOpen::Opened(_)
    ));
    assert!(crate::gui_core::test_support::restore_launch_collections(
        &mut app,
        &state,
        &mbv_config::TabIdentity::Home
    ));
    let saved =
        crate::gui_core::test_support::with_stub_gui(&mut app, |core| core.gui_launch_state());

    let entry = saved
        .collections
        .iter()
        .find(|entry| entry.target == mbv_config::GuiLaunchCollectionTarget::EmbyFeed)
        .expect("the saved band is carried forward");
    assert_eq!(entry.destination, emby_library_identity(FEED));
    assert_eq!(entry.group_ids, ["incoming".to_string()].as_slice());
    assert_eq!(
        saved.incoming_windows,
        vec![mbv_config::GuiLaunchIncomingWindow {
            destination: emby_library_identity(FEED),
            days: mbv_config::GuiLaunchIncomingDays::Days30,
        }],
        "the saved window is carried forward"
    );
}
