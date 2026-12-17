//! The feed-view destination's tree and its summary panel (change
//! `homevideos-grouped-tree-view` row 4.1; change `library-summary-panel` design
//! D4, D7): the folder-only band order, the empty folder a library hides, the
//! `Recent` tab's rolling window and newest-first order, the `Favourites` tab
//! the library holds a favourite for, and the rows a press, a menu, a hover
//! control, and the Hero resolve.
//!
//! The fixtures seed a stub `App` alone — a root folder listing, its
//! `folder_counts`, and the cached lists — so no Service, worker, or mock
//! transport runs. Labels, cell layout, and the painted row shape are the
//! window's look, which changes often, so no test pins them: the row keys and
//! their order are the destination's own contract.

use super::*;
use crate::bridge::frame::hero::{GuiHeroActionId, GuiHeroFactLabelFrame};
use crate::bridge::frame::list::{GuiRowActionId, GuiRowRole};
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryTab};
use crate::bridge::intent::{GuiHeroAct, GuiListAct};
use crate::gui_core::gui_library::emby::GuiEmbyFeedClaim;
use crate::gui_core::gui_library::request::GuiSectionRequest;
use crate::gui_core::test_support::{date_added_secs_ago, stub_gui_state, with_stub_gui};
use crate::gui_core::{GuiLibraryCommand, GuiRowDestination, GuiRowVerb};
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::make_app_stub;
use mbv_emby_model::test_support::make_item;
use mbv_queue::ServiceKind;
use mbv_ui_model::browse::{BrowseLevel, BrowseResting, ServerRows};
use mbv_ui_model::feed::{FeedHomeVideoSelection, IncomingWindow};
use mbv_ui_model::library_tab::LibraryTab;
use mbv_ui_model::tab_selection::TabSelection;
use mbv_ui_msg::QueueInsertAt;

/// The stub library's id.
const FEED_ID: &str = "lib-youtube";

/// A root folder of the library's listing.
fn folder(id: &str, name: &str) -> EmbyItem {
    let mut item = make_item(name, "Folder");
    item.id = id.to_owned();
    item.is_folder = true;
    item
}

/// One video, added `date_added` as the Service reports it.
fn video(id: &str, parent_id: &str, date_added: &str) -> EmbyItem {
    let mut item = make_item(id, "Video");
    item.id = id.to_owned();
    item.parent_id = parent_id.to_owned();
    item.date_added = date_added.to_owned();
    item
}

/// A browse level over `items`, as the library's root listing.
fn level(items: Vec<EmbyItem>) -> BrowseLevel {
    BrowseLevel {
        parent_id: FEED_ID.to_owned(),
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
    }
}

/// A stub `App` whose active destination is a feed-view library with `folders`
/// as its root listing.
fn feed_app(folders: Vec<EmbyItem>) -> App {
    let mut app = make_app_stub();
    let mut library = make_item("YouTube", "CollectionFolder");
    library.id = FEED_ID.to_owned();
    library.collection_type = "homevideos".to_owned();
    library.is_folder = true;
    app.push_library_for_test(LibraryTab::new(library));
    app.seed_active_tab_for_test(TabSelection::library(ServiceKind::Emby, 0));
    app.config_for_test(|config| config.feed_view_libraries.push("youtube".to_owned()));
    app.edit_library_for_test(0, |library| {
        library.nav_stack.push(level(folders));
        library.feed_home_video = Some(FeedHomeVideoState::default());
    });
    app
}

/// Seed the library's feed cache with `counts` and the cached lists `lists`.
fn seed_feed(
    app: &mut App,
    counts: &[(&str, usize)],
    lists: &[(FeedHomeVideoSelection, Vec<EmbyItem>)],
) {
    app.edit_library_for_test(0, |library| {
        library.feed_home_video = Some(FeedHomeVideoState {
            folder_counts: counts
                .iter()
                .map(|(id, count)| ((*id).to_owned(), *count))
                .collect(),
            items: lists.iter().cloned().collect(),
            ..FeedHomeVideoState::default()
        });
    });
}

/// Seed the library's favourites store with `items` landed.
fn seed_favourites(items: Vec<EmbyItem>) {
    stub_gui_state(|gui| {
        gui.favourites
            .insert(FEED_ID.into(), GuiSectionRequest::Landed(items));
    });
}

/// Seed the summary panel's rolling window.
fn seed_window(window: IncomingWindow) {
    stub_gui_state(|gui| {
        gui.incoming_windows = vec![(
            mbv_config::TabIdentity::ServiceLibrary {
                kind: mbv_queue::ServiceKind::Emby,
                library_id: FEED_ID.into(),
            },
            window,
        )];
    });
}

/// The tree's own section frame over the stub `App` a test holds.
fn section_of(app: &mut App) -> GuiLibrarySection {
    with_stub_gui(app, |core| section(core, 0, Some("YouTube")))
}

/// Every row's key, in paint order.
fn row_keys(section: &GuiLibrarySection) -> Vec<String> {
    section
        .list
        .rows
        .iter()
        .map(|row| row.key.as_str().to_owned())
        .collect()
}

/// The band rows' keys, in paint order.
fn band_keys(section: &GuiLibrarySection) -> Vec<String> {
    section
        .list
        .rows
        .iter()
        .filter(|row| row.role == GuiRowRole::Collection)
        .map(|row| row.key.as_str().to_owned())
        .collect()
}

/// The summary panel's painted card keys, in paint order.
fn summary_keys(section: &GuiLibrarySection) -> Vec<String> {
    section
        .summary
        .as_ref()
        .expect("a feed-view library paints its summary panel")
        .rows
        .iter()
        .map(|row| row.key.as_str().to_owned())
        .collect()
}

/// The summary panel's rolling-window options and the active one.
fn window_options(section: &GuiLibrarySection) -> Vec<(String, bool)> {
    section
        .summary
        .as_ref()
        .and_then(|summary| summary.window_switch.as_ref())
        .expect("the Recent tab paints the rolling-window switch")
        .options
        .iter()
        .map(|option| (option.key.as_str().to_owned(), option.active))
        .collect()
}

/// The summary panel's tabs and their counts, in paint order.
fn tabs(section: &GuiLibrarySection) -> Vec<(GuiSummaryTab, usize)> {
    section
        .summary
        .as_ref()
        .expect("a feed-view library paints its summary panel")
        .tabs
        .iter()
        .map(|tab| (tab.tab, tab.count))
        .collect()
}

/// One folder's cached list, as a fetch's landing leaves it.
fn folder_list(folder_id: &str, items: Vec<EmbyItem>) -> (FeedHomeVideoSelection, Vec<EmbyItem>) {
    (FeedHomeVideoSelection::Folder(folder_id.to_owned()), items)
}

/// Contract (change `library-summary-panel` design D4): the tree holds folder
/// bands alone — the `Incoming` and `Favourites` bands and the top spacer are
/// the summary panel's now — and each band hangs its own video rows under it.
#[test]
fn the_tree_paints_folder_bands_alone() {
    let _guard = TestStateDirGuard::new();
    let mut app = feed_app(vec![
        folder("folder-1", "Channel 1"),
        folder("folder-2", "Channel 2"),
    ]);
    seed_feed(
        &mut app,
        &[("folder-1", 1), ("folder-2", 1)],
        &[
            (
                FeedHomeVideoSelection::All,
                vec![video("vid-all", FEED_ID, &date_added_secs_ago(0))],
            ),
            folder_list(
                "folder-1",
                vec![video("vid-1", "folder-1", &date_added_secs_ago(0))],
            ),
            folder_list(
                "folder-2",
                vec![video("vid-2", "folder-2", &date_added_secs_ago(0))],
            ),
        ],
    );

    let section = section_of(&mut app);

    assert_eq!(
        row_keys(&section),
        [
            "emby-feed-group:folder:folder-1",
            "emby-feed-folder:folder-1:vid-1",
            "emby-feed-group:folder:folder-2",
            "emby-feed-folder:folder-2:vid-2",
        ],
        "the tree paints its folder bands and their videos, and no category band and no spacer"
    );
    assert_eq!(
        section.list.shape,
        GuiListShape::Tree,
        "the feed-view library paints a tree"
    );
    assert_eq!(
        section.list.id.to_string(),
        "emby:0:tree",
        "the tree list is its own"
    );
}

/// A folder holding no video gets no band (design D2, spec "Every folder
/// holding videos gets a group band"): a folder whose count is zero, and a
/// folder whose count has not landed, paint no band.
#[test]
fn a_folder_holding_no_video_gets_no_band() {
    let _guard = TestStateDirGuard::new();
    let mut app = feed_app(vec![
        folder("folder-1", "Channel 1"),
        folder("folder-2", "Empty"),
        folder("folder-3", "Uncounted"),
    ]);
    seed_feed(&mut app, &[("folder-1", 2), ("folder-2", 0)], &[]);

    let section = section_of(&mut app);

    assert_eq!(
        band_keys(&section),
        ["emby-feed-group:folder:folder-1"],
        "only a folder holding videos paints a band"
    );
}

/// Contract (change `library-summary-panel` design D4, spec "Rolling-window
/// selector updates Homevideos and Podcasts Recent in place"): the `Recent` tab
/// carries the `7d` / `14d` / `30d` switch with the destination's stored window
/// active, and its cards are the videos inside that window, newest first.
#[test]
fn the_recent_tab_carries_the_window_switch_and_keeps_inside_it() {
    let _guard = TestStateDirGuard::new();
    let mut app = feed_app(Vec::new());
    seed_feed(
        &mut app,
        &[],
        &[(
            FeedHomeVideoSelection::All,
            vec![
                video("vid-3d", FEED_ID, &date_added_secs_ago(3 * 86_400)),
                video("vid-10d", FEED_ID, &date_added_secs_ago(10 * 86_400)),
                video("vid-20d", FEED_ID, &date_added_secs_ago(20 * 86_400)),
            ],
        )],
    );

    let seven = section_of(&mut app);
    seed_window(IncomingWindow::Days14);
    let fourteen = section_of(&mut app);

    assert_eq!(
        summary_keys(&seven),
        ["emby-feed-incoming:vid-3d"],
        "the default 7d window keeps the last week alone"
    );
    assert_eq!(
        window_options(&seven),
        options("7d"),
        "the 7d switch is the active one"
    );
    assert_eq!(
        summary_keys(&fourteen),
        ["emby-feed-incoming:vid-3d", "emby-feed-incoming:vid-10d",],
        "the 14d window reaches ten days back, newest first"
    );
    assert_eq!(
        window_options(&fourteen),
        options("14d"),
        "the switch paints the stored window as the active one"
    );
}

/// The three window options, with `active` marked: the shared vocabulary, in
/// paint order.
fn options(active: &str) -> Vec<(String, bool)> {
    ["7d", "14d", "30d"]
        .into_iter()
        .map(|key| (key.to_owned(), key == active))
        .collect()
}

/// `Recent` drops a video with no parseable date added (design D4), while the
/// video still paints under its folder band: a folder band keeps every row it
/// holds.
#[test]
fn the_recent_tab_excludes_an_undated_video() {
    let _guard = TestStateDirGuard::new();
    let mut app = feed_app(vec![folder("folder-1", "Channel 1")]);
    seed_feed(
        &mut app,
        &[("folder-1", 1)],
        &[
            (
                FeedHomeVideoSelection::All,
                vec![
                    video("vid-dated", "folder-1", &date_added_secs_ago(0)),
                    video("vid-undated", "folder-1", ""),
                ],
            ),
            folder_list("folder-1", vec![video("vid-undated", "folder-1", "")]),
        ],
    );

    let section = section_of(&mut app);

    assert_eq!(
        summary_keys(&section),
        ["emby-feed-incoming:vid-dated"],
        "an undated video has no place on Recent's timeline"
    );
    assert_eq!(
        row_keys(&section),
        [
            "emby-feed-group:folder:folder-1",
            "emby-feed-folder:folder-1:vid-undated",
        ],
        "the folder band still holds it"
    );
}

/// A folder band orders its videos newest first (design D2, spec "Ordering
/// ignores played state"): by `date_added`, the video's id the tie-break, and
/// an undated video last instead of first.
#[test]
fn a_folder_band_orders_its_videos_newest_first() {
    let _guard = TestStateDirGuard::new();
    let mut app = feed_app(vec![folder("folder-1", "Channel 1")]);
    seed_feed(
        &mut app,
        &[("folder-1", 3)],
        &[folder_list(
            "folder-1",
            vec![
                video("vid-undated", "folder-1", ""),
                video("vid-oldest", "folder-1", &date_added_secs_ago(2 * 86_400)),
                video("vid-newest", "folder-1", &date_added_secs_ago(0)),
            ],
        )],
    );

    let section = section_of(&mut app);

    assert_eq!(
        row_keys(&section),
        [
            "emby-feed-group:folder:folder-1",
            "emby-feed-folder:folder-1:vid-newest",
            "emby-feed-folder:folder-1:vid-oldest",
            "emby-feed-folder:folder-1:vid-undated",
        ],
        "the band paints newest first, and an undated video last"
    );
}

/// Contract (change `library-summary-panel` design D4): the `Favourites` tab
/// paints only while the library holds a favourite, and its cards are the
/// favourited videos, newest first, at the panel's `Landscape` art shape.
#[test]
fn the_favourites_tab_paints_only_while_the_library_holds_one() {
    let _guard = TestStateDirGuard::new();
    let mut app = feed_app(Vec::new());

    let without = section_of(&mut app);
    seed_favourites(vec![
        video("vid-older", FEED_ID, &date_added_secs_ago(2 * 86_400)),
        video("vid-newer", FEED_ID, &date_added_secs_ago(0)),
    ]);
    let with = section_of(&mut app);

    assert_eq!(
        tabs(&without),
        [(GuiSummaryTab::Recent, 0)],
        "an empty favourites store leaves the Recent tab alone"
    );
    assert_eq!(
        tabs(&with),
        [(GuiSummaryTab::Recent, 0), (GuiSummaryTab::Favourites, 2)],
        "the favourite videos open their own tab, counted"
    );
    assert_eq!(
        with.summary.as_ref().map(|summary| summary.art_shape),
        Some(GuiSummaryArtShape::Landscape),
        "a feed-view card paints landscape art"
    );
}

/// A folder band names no video, so a press and a right press on it resolve
/// nothing (design D2, D5): only a video row is a pick or a menu.
#[test]
fn a_band_takes_no_press_and_no_menu() {
    let _guard = TestStateDirGuard::new();
    let mut app = feed_app(vec![folder("folder-1", "Channel 1")]);
    seed_feed(&mut app, &[("folder-1", 1)], &[]);
    let band = GuiRowKey::new("emby-feed-group:folder:folder-1");

    assert_eq!(
        resolved(&mut app, &GuiListAct::Press(band.clone())),
        None,
        "a folder band picks no video"
    );
    assert_eq!(
        resolved(&mut app, &GuiListAct::Menu(band)),
        None,
        "a folder band opens no row menu"
    );
}

/// The command the active feed-view library resolves `act` to (design D4, D5):
/// the acts the window sends, through the core's own library dispatch.
fn resolved(app: &mut App, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    with_stub_gui(app, |core| core.resolve_library_list(act))
}

/// The text of the tree Hero's `Added` fact row, while the Hero paints one.
fn added_fact(section: &GuiLibrarySection) -> Option<String> {
    let row = section
        .hero
        .as_ref()?
        .rows
        .iter()
        .find(|row| row.label == GuiHeroFactLabelFrame::Added)?;
    Some(row.value.iter().map(|run| run.text.as_str()).collect())
}

/// A video row selects its branch-scoped key, plays the video the key names,
/// gives the Hero that video's facts — `Added` among them — and resolves through
/// the row menu's own lookup, which probes the cached feed lists (design D2,
/// D5).
#[test]
fn a_video_row_selects_plays_and_paints_its_hero() {
    let _guard = TestStateDirGuard::new();
    let mut app = feed_app(vec![folder("folder-1", "Channel 1")]);
    seed_feed(
        &mut app,
        &[("folder-1", 1)],
        &[folder_list(
            "folder-1",
            vec![video("vid-1", "folder-1", "2020-01-01T10:00:00.0000000Z")],
        )],
    );
    let key = "emby-feed-folder:folder-1:vid-1";

    assert_eq!(
        resolved(&mut app, &GuiListAct::Press(GuiRowKey::new(key))),
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Emby { lib_idx: 0 },
            verb: GuiRowVerb::Select,
            id: key.to_owned(),
        }),
        "a press picks the row by its branch-scoped key"
    );
    assert_eq!(
        resolved(&mut app, &GuiListAct::Activate(GuiRowKey::new(key))),
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Emby { lib_idx: 0 },
            verb: GuiRowVerb::Play,
            id: "vid-1".to_owned(),
        }),
        "a double-click plays the video the row names"
    );

    assert_eq!(
        resolved(
            &mut app,
            &GuiListAct::RowAction(GuiRowKey::new(key), GuiRowActionId::Enqueue)
        ),
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Emby { lib_idx: 0 },
            verb: GuiRowVerb::Queue(QueueInsertAt::Tail),
            id: "vid-1".to_owned(),
        }),
        "the row's Enqueue control, which a Queue drop re-points, adds the video"
    );

    with_stub_gui(&mut app, |core| core.gui_emby_select(0, key));
    let section = section_of(&mut app);

    assert_eq!(
        section.list.selected.as_ref().map(GuiRowKey::as_str),
        Some(key),
        "the pick is the row that was pressed"
    );
    assert_eq!(
        added_fact(&section),
        Some("1 Jan 2020".to_owned()),
        "the Hero describes the picked video, its date added included"
    );
    assert_eq!(
        with_stub_gui(&mut app, |core| core.resolve_library_hero(
            &GuiHeroAct::Action(GuiHeroActionId::new("play"))
        )),
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Emby { lib_idx: 0 },
            verb: GuiRowVerb::Play,
            id: "vid-1".to_owned(),
        }),
        "the Hero's play acts on the picked video"
    );
    let resolved_item = with_stub_gui(&mut app, |core| {
        crate::gui_core::gui_library::library_item(&core.app, &core.gui, "vid-1")
    });
    assert_eq!(
        resolved_item.map(|(lib_idx, item)| (lib_idx, item.id)),
        Some((0, "vid-1".to_owned())),
        "a video row resolves through the row menu's own lookup"
    );
}

/// Contract (change `library-summary-panel` design D4, D7): a summary panel
/// card is a video row in every presentation — a press, a double-click, a menu,
/// and a hover control all resolve the video its key names — and a press marks
/// the panel alone, so the folder tree it sits above stays dark.
#[test]
fn a_summary_card_press_resolves_in_the_feed_view_and_leaves_the_tree_dark() {
    let _guard = TestStateDirGuard::new();
    let mut app = feed_app(vec![folder("folder-1", "Channel 1")]);
    seed_feed(
        &mut app,
        &[("folder-1", 1)],
        &[
            (
                FeedHomeVideoSelection::All,
                vec![video("vid-1", "folder-1", &date_added_secs_ago(0))],
            ),
            folder_list(
                "folder-1",
                vec![video("vid-1", "folder-1", &date_added_secs_ago(0))],
            ),
        ],
    );
    let card = "emby-feed-incoming:vid-1";

    assert_eq!(
        resolved(&mut app, &GuiListAct::Press(GuiRowKey::new(card))),
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Emby { lib_idx: 0 },
            verb: GuiRowVerb::Select,
            id: card.to_owned(),
        }),
        "a card's press picks the card"
    );
    assert_eq!(
        resolved(&mut app, &GuiListAct::Activate(GuiRowKey::new(card))),
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Emby { lib_idx: 0 },
            verb: GuiRowVerb::Play,
            id: "vid-1".to_owned(),
        }),
        "a card's double-click plays its video"
    );
    assert_eq!(
        resolved(&mut app, &GuiListAct::Menu(GuiRowKey::new(card))),
        Some(GuiLibraryCommand::RowMenu {
            row: crate::gui_core::GuiLibraryMenuRow::Emby("vid-1".to_owned()),
        }),
        "a card's right press opens its video's menu"
    );
    assert_eq!(
        resolved(
            &mut app,
            &GuiListAct::RowAction(GuiRowKey::new(card), GuiRowActionId::Play)
        ),
        Some(GuiLibraryCommand::Row {
            dest: GuiRowDestination::Emby { lib_idx: 0 },
            verb: GuiRowVerb::Play,
            id: "vid-1".to_owned(),
        }),
        "a card's hover control acts on its video"
    );

    with_stub_gui(&mut app, |core| core.gui_emby_select(0, card));
    let section = section_of(&mut app);

    assert_eq!(
        section
            .summary
            .as_ref()
            .and_then(|summary| summary.selected.as_ref())
            .map(GuiRowKey::as_str),
        Some(card),
        "the panel marks the card that was pressed"
    );
    assert_eq!(
        section.list.selected, None,
        "only the clicked surface highlights, so the folder tree stays dark"
    );
    assert!(
        section.hero.is_some(),
        "the Hero describes the card's video, so a panel press keeps it"
    );
}

/// A group whose fetch failed paints no load line (design D5): the tree paints
/// the load line only for a list still coming, so a failed target's band does
/// not spin for good.
#[test]
fn a_failed_group_paints_no_load_line() {
    let _guard = TestStateDirGuard::new();
    let mut app = feed_app(vec![folder("folder-1", "Channel 1")]);
    seed_feed(&mut app, &[("folder-1", 1)], &[]);
    with_stub_gui(&mut app, |core| {
        core.gui
            .emby_feed_open_groups
            .insert(0, Some(GuiEmbyFeedGroup::Folder("folder-1".to_owned())));
        core.gui.emby_libs.entry(0).or_default().feed_claim = Some(GuiEmbyFeedClaim {
            failed: [FeedHomeVideoSelection::Folder("folder-1".to_owned())]
                .into_iter()
                .collect(),
        });
    });

    let section = section_of(&mut app);

    assert!(
        section.list.notice.is_none(),
        "a failed group's fetch is over, so its band paints no load line"
    );
}
