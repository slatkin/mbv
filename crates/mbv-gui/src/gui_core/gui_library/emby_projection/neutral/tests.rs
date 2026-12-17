//! Tests of the plain Emby library's neutral frames (design D5, D6): the list
//! frame's rows, columns, and header, the Emby Hero's heart addresses the
//! selected item, and the summary panel's tabs and picks. The projections read
//! the seeded stores alone, so no Service, worker, or mock transport runs.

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
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryTab};
use crate::bridge::intent::GuiListAct;
use crate::gui_core::gui_library::{
    GuiLibraryCommand, GuiLibraryMenuRow, GuiRowDestination, GuiRowVerb,
};
use crate::gui_core::test_support::gui_emby_select;
use mbv_ui_msg::QueueInsertAt;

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
}

/// The summary panel the active destination paints.
fn panel_of(app: &mut App) -> GuiSummaryFrame {
    section_of(app)
        .summary
        .expect("the plain library paints its summary panel")
}

/// The tabs `summary` offers, in paint order: the category and the count its
/// label trails.
fn tabs_of(summary: &GuiSummaryFrame) -> Vec<(GuiSummaryTab, usize)> {
    summary
        .tabs
        .iter()
        .map(|tab| (tab.tab, tab.count))
        .collect()
}

/// One movie added `secs_ago` seconds before the assertion: a smaller value is
/// the newer item.
fn dated(id: &str, name: &str, secs_ago: u64) -> EmbyItem {
    let mut item = movie(id, name, 1999);
    item.date_added = crate::gui_core::test_support::date_added_secs_ago(secs_ago);
    item
}

/// One favourite collection of the active library: a `BoxSet` is a folder, as
/// the Service returns it, and the root listing does not hold it.
fn favourite_boxset(id: &str, name: &str) -> EmbyItem {
    let mut item = make_item(name, "BoxSet");
    item.id = id.to_string();
    item.is_folder = true;
    item
}

/// Seed the active library's favourites store with `item` and open the panel's
/// `Favourites` tab: the panel a card's press starts from.
fn seed_favourite(item: EmbyItem) {
    let destination = mbv_config::TabIdentity::ServiceLibrary {
        kind: ServiceKind::Emby,
        library_id: LIB_ID.to_string(),
    };
    crate::gui_core::test_support::stub_gui_state(|gui| {
        gui.favourites.insert(
            LIB_ID.to_string(),
            crate::gui_core::gui_library::GuiSectionRequest::landed(vec![item]),
        );
        gui.set_summary_tab(destination, GuiSummaryTab::Favourites);
    });
}

/// The command one list act of the active library resolves.
fn resolve(app: &mut App, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    crate::gui_core::test_support::with_stub_gui(app, |core| core.resolve_library_list(act))
}

/// Press the row or card `key` of the active library, as the window does.
fn pick(app: &mut App, key: &str) {
    let command =
        resolve(app, &GuiListAct::Press(GuiRowKey::new(key))).expect("the press resolves a select");
    crate::gui_core::test_support::apply_gui_library_command(app, command);
}

/// The row `key` names in `frame`.
fn row<'a>(frame: &'a GuiListFrame, key: &str) -> &'a GuiListRowFrame {
    frame
        .rows
        .iter()
        .find(|row| row.key.as_str() == key)
        .expect("the list carries the row")
}

/// Contract (change `homevideos-grouped-tree-view` design D2): the home-video
/// library paints a tree, so its header offers no dropdown, no sort, no List
/// layout, and no column — the bands and the filter field are the whole
/// control set.
#[test]
fn the_home_video_tree_header_offers_no_dropdown() {
    let _guard = TestStateDirGuard::new();
    let mut app = home_video_app(&[("f-1", "Channel 1"), ("f-2", "Channel 2")], Vec::new());

    let frame = section_of(&mut app);
    let header = &frame.list.header;

    assert_eq!(
        frame.list.shape,
        GuiListShape::Tree,
        "a feed-view library paints a tree"
    );
    assert!(
        header.choices.is_empty(),
        "the tree carries no collection dropdown"
    );
    assert!(
        header.sort.is_none() && header.layout.is_none() && header.columns.is_empty(),
        "the tree offers no sort, no List layout, and no column"
    );
    assert_eq!(
        header
            .filter
            .as_ref()
            .map(|filter| filter.placeholder.as_str()),
        Some("Filter videos"),
        "the filter field names the videos it narrows"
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

/// Contract (change `homevideos-grouped-tree-view` design D2): a tree video row
/// carries no Fact column. Its `date_added` rides the trailing trail as a date
/// rather than a column, and the runtime stays under the title because the
/// folder band above the row already names the channel.
#[test]
fn the_feed_tree_rows_trail_their_date_added() {
    let _guard = TestStateDirGuard::new();
    let mut clip = movie("v-1", "A Clip", 2020);
    clip.item_type = "Video".into();
    clip.date_added = crate::gui_core::test_support::date_added_secs_ago(0);
    clip.parent_id = "f-1".into();
    clip.runtime_ticks = 90 * mbv_emby_model::TICKS_PER_SECOND;
    let mut app = home_video_app(&[("f-1", "Channel 1")], vec![clip.clone()]);
    app.edit_library_for_test(0, |library| {
        let state = library
            .feed_home_video
            .get_or_insert_with(FeedHomeVideoState::default);
        state.folder_counts.insert("f-1".into(), 1);
        state
            .items
            .insert(FeedHomeVideoSelection::Folder("f-1".into()), vec![clip]);
    });

    let frame = section_of(&mut app);
    let painted = row(&frame.list, "emby-feed-folder:f-1:v-1");

    assert!(
        painted.columns.is_empty(),
        "a tree row carries no Fact column"
    );
    let trail = painted
        .cells
        .trailing
        .as_ref()
        .expect("the row trails its date added");
    assert_eq!(
        trail.kind,
        GuiMetaKindFrame::Date,
        "the trail paints as a date"
    );
    assert!(!trail.text.is_empty(), "the trail names the day added");
    assert_eq!(
        painted.cells.subtitle.as_deref(),
        Some("1:30"),
        "the runtime stays under the title, the band naming the channel"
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

/// Contract (change `library-summary-panel` design D4): the plain library's
/// `Recent` tab holds the twenty newest dated items, newest first, and no
/// undated item.
#[test]
fn the_recent_tab_holds_the_twenty_newest_dated_items() {
    let _guard = TestStateDirGuard::new();
    let mut items: Vec<EmbyItem> = (0..21)
        .map(|age| dated(&format!("m-{age}"), &format!("Movie {age}"), age))
        .collect();
    items.push(movie("m-undated", "Aardvark", 1999));
    let mut app = library_app(items);

    let recent: Vec<String> = panel_of(&mut app)
        .rows
        .iter()
        .map(|row| row.key.as_str().to_owned())
        .collect();

    assert_eq!(recent.len(), 20, "Recent caps at twenty items");
    assert_eq!(
        recent.first().map(String::as_str),
        Some("emby-recent:m-0"),
        "the newest dated item leads"
    );
    assert_eq!(
        recent.last().map(String::as_str),
        Some("emby-recent:m-19"),
        "the twenty-first dated item and the undated one stay out"
    );
}

/// Contract (change `library-summary-panel` design D4): the panel is the plain
/// library's own, its cards are landscape, and the Favourites tab is absent
/// until the library holds a favourite.
#[test]
fn the_panel_paints_landscape_recent_and_omits_an_empty_favourites() {
    let _guard = TestStateDirGuard::new();
    let mut app = library_app(vec![
        dated("m-1", "A Movie", 60),
        dated("m-2", "B Movie", 0),
    ]);

    let summary = panel_of(&mut app);

    assert_eq!(summary.id, GuiListId::new("summary:emby:0"));
    assert_eq!(summary.art_shape, GuiSummaryArtShape::Landscape);
    assert_eq!(
        tabs_of(&summary),
        [(GuiSummaryTab::Recent, 2)],
        "an empty Favourites tab paints no tab"
    );
}

/// Contract (change `library-summary-panel` design D4, D7): a `Recent` card's
/// press keeps the item's Hero and leaves the flat list dark — the card's key
/// names no flat row, so only the panel highlights it.
#[test]
fn a_panel_card_press_keeps_the_hero_and_leaves_the_flat_list_dark() {
    let _guard = TestStateDirGuard::new();
    let mut app = library_app(vec![
        dated("m-1", "A Movie", 60),
        dated("m-2", "B Movie", 0),
    ]);

    pick(&mut app, "emby-recent:m-2");

    let section = section_of(&mut app);
    assert_eq!(
        section.summary.map(|summary| summary.selected),
        Some(Some(GuiRowKey::new("emby-recent:m-2"))),
        "the pressed card holds the highlight"
    );
    assert_eq!(
        section.list.selected, None,
        "the flat list paints no highlight"
    );
    assert_eq!(
        section.hero.map(|hero| hero.title),
        Some("B Movie".to_owned()),
        "the Hero still describes the card's item"
    );
}

/// Contract (change `library-summary-panel` design D4, D7): a `Favourites`
/// card's item is a folder — a `BoxSet`, a Series, an album, or an artist — so
/// its press paints that item's Hero, as the retired Plain Emby Favourites view
/// (7d1f1ba46) did, where the `hero_item` gate alone paints none.
#[test]
fn a_favourite_collection_card_press_paints_its_hero() {
    let _guard = TestStateDirGuard::new();
    let mut app = library_app(vec![dated("m-1", "A Movie", 0)]);
    seed_favourite(favourite_boxset("box-a", "A Collection"));

    pick(&mut app, "emby-fav:box-a");

    let section = section_of(&mut app);
    assert_eq!(
        section.summary.map(|summary| summary.selected),
        Some(Some(GuiRowKey::new("emby-fav:box-a"))),
        "the pressed card holds the highlight"
    );
    assert_eq!(
        section.list.selected, None,
        "the flat list paints no highlight"
    );
    assert_eq!(
        section.hero.map(|hero| hero.title),
        Some("A Collection".to_owned()),
        "the favourite collection paints the Hero the retired view painted"
    );
}

/// Contract (change `library-summary-panel` design D7): a flat row's press
/// after a card's press highlights the list alone, so the panel's card no longer
/// carries it.
#[test]
fn a_flat_row_press_after_a_card_press_highlights_only_the_list() {
    let _guard = TestStateDirGuard::new();
    let mut app = library_app(vec![
        dated("m-1", "A Movie", 60),
        dated("m-2", "B Movie", 0),
    ]);
    pick(&mut app, "emby-recent:m-2");

    pick(&mut app, "m-1");

    let section = section_of(&mut app);
    assert_eq!(
        section.list.selected.map(|key| key.as_str().to_owned()),
        Some("m-1".to_owned()),
        "the flat list highlights the row the user pressed"
    );
    assert_eq!(
        section.summary.map(|summary| summary.selected),
        Some(None),
        "the panel highlights no card"
    );
}

/// Contract (change `library-summary-panel` design D4, D7): every item act a
/// card can send names the card's own item through the plain library's flat
/// resolver, so a card a repaint painted is never a stale row.
#[test]
fn a_panel_cards_item_acts_resolve_through_the_flat_resolver() {
    let _guard = TestStateDirGuard::new();
    let mut app = library_app(vec![dated("m-1", "A Movie", 0)]);
    let card = || GuiRowKey::new("emby-recent:m-1");
    let row = |verb| GuiLibraryCommand::Row {
        dest: GuiRowDestination::Emby { lib_idx: 0 },
        verb,
        id: "m-1".to_owned(),
    };

    assert_eq!(
        resolve(&mut app, &GuiListAct::Activate(card())),
        Some(row(GuiRowVerb::Play)),
        "a card's double-click plays the item it paints"
    );
    assert_eq!(
        resolve(&mut app, &GuiListAct::Menu(card())),
        Some(GuiLibraryCommand::RowMenu {
            row: GuiLibraryMenuRow::Emby("m-1".to_owned()),
        }),
        "a card's context menu names the item it paints"
    );
    assert_eq!(
        resolve(
            &mut app,
            &GuiListAct::RowAction(card(), GuiRowActionId::Enqueue),
        ),
        Some(row(GuiRowVerb::Queue(QueueInsertAt::Tail))),
        "a card's hover control runs the item's command"
    );
}
