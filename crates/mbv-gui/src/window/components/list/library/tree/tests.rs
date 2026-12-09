//! Headless tests of TREE's contract (`gui-component-architecture` design D1,
//! D7, D11): a toggle opens the row it names and sends the `Toggle` act keyed by
//! that row's identity, an open closes the key's siblings, and the rename
//! draft's `Field` row commits the `Rename` act keyed by its row. The open set
//! and the draft are the window's list state, so no test paints a list, opens
//! a window, or waits.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use dioxus_native::prelude::*;
use rstest::rstest;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListRowFrame, GuiListShape, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::components::list::row::WellEdge;
use crate::window::components::list::viewport::{ListRows, RowHeights, RowLayout};
use crate::window::components::list::{ListRow, ListSink};
use crate::window::list_states::{ListState, ListStates, PaintedLayout, RenameDraft};

use super::super::heights::library_heights;
use super::paint::{TreePaint, painted, subtree_kept};
use super::pinned::pinned_chain;
use super::rows::parent_index;
use super::{TreeExtra, intent_sink, rename_cells, settle_anchor};

/// The list the fixture paints.
const LIST: &str = "library-list";

/// The tree's top-level parent row.
const TOP: &str = "show";

/// A nested parent row under it.
const NESTED: &str = "season";

/// The playlist the rename draft names.
const PLAYLIST: &str = "playlist";

/// The draft text the rename commits.
const DRAFT: &str = "New name";

/// The fixture's list instance.
fn list_id() -> GuiListId {
    GuiListId::new(LIST)
}

/// The row key of `name`.
fn key(name: &str) -> GuiRowKey {
    GuiRowKey::new(name)
}

/// The act the core link received, if any.
fn sent_act(rx: &mpsc::Receiver<CoreInput>) -> Option<GuiListAct> {
    match rx.try_recv().ok()? {
        CoreInput::List(intent) => Some(intent.act),
        _ => None,
    }
}

/// The draft's `Field` row, as the frame mints it.
fn field_row() -> GuiListRowFrame {
    GuiListRowFrame {
        key: key(PLAYLIST),
        role: GuiRowRole::Field,
        depth: 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: PLAYLIST.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// One row of `role` at `depth`, keyed and titled with `name`.
fn role_row(name: &str, role: GuiRowRole, depth: usize, expandable: bool) -> GuiListRowFrame {
    GuiListRowFrame {
        key: key(name),
        role,
        depth,
        cells: GuiRowCellsFrame {
            number: None,
            title: name.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// One leaf row at `depth`, titled with its paint position.
fn depth_row(index: usize, depth: usize) -> GuiListRowFrame {
    role_row(&format!("row-{index}"), GuiRowRole::Leaf, depth, false)
}

/// The tree frame's header: the plain Shows band.
fn header() -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Title("Shows".to_owned()),
        sort: None,
        layout: None,
        columns: Vec::new(),
        choices: Vec::new(),
        filter: None,
        refresh: GuiListRefreshFrame::None,
    }
}

/// A tree frame of `rows`, in paint order.
fn tree_frame(rows: Vec<GuiListRowFrame>) -> GuiListFrame {
    GuiListFrame {
        id: list_id(),
        shape: GuiListShape::Tree,
        selected: None,
        header: Box::new(header()),
        rows: rows.into(),
        letters: None,
        notice: None,
    }
}

/// A tree frame whose rows sit at `depths`, in paint order.
fn depth_frame(depths: &[usize]) -> GuiListFrame {
    tree_frame(
        depths
            .iter()
            .enumerate()
            .map(|(index, &depth)| depth_row(index, depth))
            .collect(),
    )
}

/// The painted branch rows as their title and sibling position, in paint
/// order.
fn painted_siblings(paint: &TreePaint) -> Vec<(String, usize)> {
    paint
        .rows
        .iter()
        .filter_map(|row| match &row.extra {
            TreeExtra::Item {
                sibling: Some(sibling),
                ..
            } => Some((row.cells.title.clone(), *sibling)),
            TreeExtra::None | TreeExtra::Item { .. } | TreeExtra::Rename { .. } => None,
        })
        .collect()
}

/// The painted leaf rows' well edges, in paint order.
fn painted_wells(paint: &TreePaint) -> Vec<WellEdge> {
    paint
        .rows
        .iter()
        .filter_map(|row| match &row.extra {
            TreeExtra::Item {
                well: Some(well), ..
            } => Some(*well),
            TreeExtra::None | TreeExtra::Item { .. } | TreeExtra::Rename { .. } => None,
        })
        .collect()
}

/// The painted leaf rows' well edge and extra height, in paint order.
fn painted_gaps(paint: &TreePaint) -> Vec<(WellEdge, f32)> {
    paint
        .rows
        .iter()
        .filter_map(|row| match &row.extra {
            TreeExtra::Item {
                well: Some(well), ..
            } => Some((*well, row.extra_height)),
            TreeExtra::None | TreeExtra::Item { .. } | TreeExtra::Rename { .. } => None,
        })
        .collect()
}

/// The edge's well gaps as the extra height the row paints with.
fn gaps(wells: &[WellEdge]) -> Vec<(WellEdge, f32)> {
    wells
        .iter()
        .map(|&well| (well, well.top_gap() + well.bottom_gap()))
        .collect()
}

/// A tree of two roots, each holding branch children; the filter keeps the
/// second root's first branch alone.
fn sibling_frame() -> GuiListFrame {
    tree_frame(vec![
        role_row("Show A", GuiRowRole::Root, 0, true),
        role_row("First season", GuiRowRole::Branch, 1, true),
        role_row("Second season", GuiRowRole::Branch, 1, true),
        role_row("Show B", GuiRowRole::Root, 0, true),
        role_row("Third season", GuiRowRole::Branch, 1, true),
    ])
}

/// A tree of two roots whose first root holds a leaf run, a branch with its own
/// leaf run, and the second root a leaf run: each run is `len` leaves long.
fn wells_frame(len: usize) -> GuiListFrame {
    let mut rows = vec![role_row("Show", GuiRowRole::Root, 0, true)];
    rows.extend(
        (0..len).map(|index| role_row(&format!("show-leaf-{index}"), GuiRowRole::Leaf, 1, false)),
    );
    rows.push(role_row("Season", GuiRowRole::Branch, 1, true));
    rows.extend(
        (0..len).map(|index| role_row(&format!("season-leaf-{index}"), GuiRowRole::Leaf, 2, false)),
    );
    rows.push(role_row("Other", GuiRowRole::Root, 0, true));
    rows.extend(
        (0..len).map(|index| role_row(&format!("other-leaf-{index}"), GuiRowRole::Leaf, 1, false)),
    );
    tree_frame(rows)
}

/// The commit the row's rename input carries.
fn commit_of(row: &ListRow<GuiRowKey, TreeExtra>) -> Callback<()> {
    let TreeExtra::Rename { on_commit, .. } = &row.extra else {
        panic!("the field row painted no rename input");
    };
    *on_commit
}

/// A three-depth tree: one root holding two branches, the first of them holding a
/// branch of its own, and a second root.
fn accordion_frame() -> GuiListFrame {
    tree_frame(vec![
        role_row("Show", GuiRowRole::Root, 0, true),
        role_row("Season", GuiRowRole::Branch, 1, true),
        role_row("Disc", GuiRowRole::Branch, 2, true),
        role_row("Season two", GuiRowRole::Branch, 1, true),
        role_row("Other", GuiRowRole::Root, 0, true),
    ])
}

/// The Playlists screen's tree: two saved playlists, each holding one item.
fn playlists_frame() -> GuiListFrame {
    tree_frame(vec![
        role_row("playlist-a", GuiRowRole::Root, 0, true),
        role_row("item-a", GuiRowRole::Leaf, 1, false),
        role_row("playlist-b", GuiRowRole::Root, 0, true),
        role_row("item-b", GuiRowRole::Leaf, 1, false),
    ])
}

/// One accordion fixture: the tree the sink writes for, the state before the
/// acts, the acts, and the answer the sink's writes leave.
#[derive(Clone)]
struct ToggleCase {
    frame: GuiListFrame,
    initial: ListState,
    acts: Vec<GuiListAct>,
    answer: Rc<RefCell<ListState>>,
}

/// The window state the tree's sink leaves after `acts`, applied over `initial`:
/// the tree's own half of the acts, without the core.
fn toggled(frame: &GuiListFrame, initial: ListState, acts: &[GuiListAct]) -> ListState {
    let (tx, _rx) = mpsc::channel::<CoreInput>();
    let case = ToggleCase {
        frame: frame.clone(),
        initial,
        acts: acts.to_vec(),
        answer: Rc::new(RefCell::new(ListState::default())),
    };
    let answer = Rc::clone(&case.answer);
    let mut vdom = VirtualDom::new_with_props(
        |(tx, case): (mpsc::Sender<CoreInput>, ToggleCase)| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let id = case.frame.id.clone();
            let sink = intent_sink(
                CoreLink::clone(&link),
                id.clone(),
                states.clone(),
                parent_index(&case.frame),
            );
            states.update(&id, |state| *state = case.initial);
            for act in case.acts {
                sink.call(GuiListIntent::new(id.clone(), act));
            }
            *case.answer.borrow_mut() = states.state(&id);
            rsx! {}
        },
        (tx, case),
    );
    vdom.rebuild_in_place();
    answer.borrow().clone()
}

/// Contract (design D7): a toggle opens the row it names and sends the
/// `Toggle` act for that row's identity.
#[test]
fn a_toggle_opens_its_row_and_sends_its_act() {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let open = Rc::new(RefCell::new(Vec::new()));
    let captured = Rc::clone(&open);
    let mut vdom = VirtualDom::new_with_props(
        |(tx, captured): (mpsc::Sender<CoreInput>, Rc<RefCell<Vec<GuiRowKey>>>)| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let id = list_id();
            let sink = intent_sink(
                CoreLink::clone(&link),
                id.clone(),
                states.clone(),
                Arc::new(HashMap::from([
                    (key(TOP), None),
                    (key(NESTED), Some(key(TOP))),
                ])),
            );
            sink.call(GuiListIntent::new(
                id.clone(),
                GuiListAct::Toggle(key(NESTED), true),
            ));
            *captured.borrow_mut() = states.state(&id).open;
            rsx! {}
        },
        (tx, captured),
    );
    vdom.rebuild_in_place();
    assert_eq!(
        *open.borrow(),
        vec![key(NESTED)],
        "the toggle opened a row other than the one it named"
    );
    assert_eq!(
        sent_act(&rx),
        Some(GuiListAct::Toggle(key(NESTED), true)),
        "the toggle sent the wrong act"
    );
}

/// Contract (design D6): the subtree scan keeps a parent whose descendant
/// matches, whatever depth order the frame arrives in. The reverse walk starts
/// at the last row's depth, which is a slot the scan must have grown to.
#[rstest]
#[case::one_child(&[0, 1])]
#[case::two_children(&[0, 1, 1])]
#[case::a_grandchild_before_a_child(&[0, 1, 2, 1])]
fn the_subtree_scan_keeps_a_parent_whose_descendant_matches(#[case] depths: &[usize]) {
    let frame = depth_frame(depths);
    let last = depths.len() - 1;
    let matches: Vec<bool> = (0..depths.len()).map(|index| index == last).collect();
    let kept = subtree_kept(&frame, &matches);
    assert!(
        kept[0],
        "the scan lost the top-level parent of a matching row"
    );
    assert!(
        !kept[last],
        "the scan folded the matching row's own match into its subtree fact"
    );
}

/// Contract (design D4): the painted branch rows of one root count from 0,
/// restart under the next root, and re-count when a filter drops a branch.
#[test]
fn a_branch_sibling_counts_the_painted_branches_under_its_root() {
    let frame = sibling_frame();
    let state = ListState {
        open: vec![key("Show A"), key("Show B")],
        ..ListState::default()
    };
    assert_eq!(
        painted_siblings(&painted(&frame, &state)),
        vec![
            ("First season".to_owned(), 0),
            ("Second season".to_owned(), 1),
            ("Third season".to_owned(), 0),
        ],
        "the painted branches did not count from 0 under each root"
    );
    let filtered = ListState {
        filter: "second".to_owned(),
        ..state
    };
    assert_eq!(
        painted_siblings(&painted(&frame, &filtered)),
        vec![("Second season".to_owned(), 0)],
        "the filter did not re-count the branches it kept"
    );
}

/// Contract (design D3): a leaf's well edge follows its place in its painted
/// run, and a branch or root row ends the run.
#[rstest]
#[case(1, vec![WellEdge::Only, WellEdge::Only, WellEdge::Only])]
#[case(
    2,
    vec![
        WellEdge::First,
        WellEdge::Last,
        WellEdge::First,
        WellEdge::Last,
        WellEdge::First,
        WellEdge::Last,
    ]
)]
#[case(
    3,
    vec![
        WellEdge::First,
        WellEdge::Middle,
        WellEdge::Last,
        WellEdge::First,
        WellEdge::Middle,
        WellEdge::Last,
        WellEdge::First,
        WellEdge::Middle,
        WellEdge::Last,
    ]
)]
fn a_leaf_well_edge_follows_its_painted_run(#[case] len: usize, #[case] expected: Vec<WellEdge>) {
    let state = ListState {
        open: vec![key("Show"), key("Season"), key("Other")],
        ..ListState::default()
    };
    let paint = painted(&wells_frame(len), &state);
    assert_eq!(
        painted_wells(&paint),
        expected,
        "a leaf's well edge did not follow its painted run"
    );
    assert_eq!(
        painted_gaps(&paint),
        gaps(&expected),
        "a leaf's extra height did not hold its well's gaps"
    );
}

/// Contract (design D11): the draft's `Field` row commits the `Rename` act for
/// its own row, and the commit closes the draft.
#[test]
fn the_field_row_commit_sends_rename_for_its_row() {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let closed = Rc::new(Cell::new(false));
    let captured = Rc::clone(&closed);
    let mut vdom = VirtualDom::new_with_props(
        |(tx, captured): (mpsc::Sender<CoreInput>, Rc<Cell<bool>>)| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let id = list_id();
            let sink = ListSink::new(
                id.clone(),
                Callback::new(move |intent: GuiListIntent| link.list(intent)),
                Callback::new(|key: GuiRowKey| key),
            );
            let draft = RenameDraft {
                key: key(PLAYLIST),
                draft: DRAFT.to_owned(),
            };
            states.set_rename(&id, Some(draft.clone()));
            let mut rows = vec![ListRow::from_frame(field_row(), TreeExtra::None)];
            rename_cells(&mut rows, &draft, &states, &id, &sink);
            commit_of(&rows[0]).call(());
            captured.set(states.state(&id).rename.is_none());
            rsx! {}
        },
        (tx, captured),
    );
    vdom.rebuild_in_place();
    assert_eq!(
        sent_act(&rx),
        Some(GuiListAct::Rename(key(PLAYLIST), DRAFT.to_owned())),
        "the field row committed the wrong act"
    );
    assert!(closed.get(), "the commit left the draft open");
}

/// The parents of `frame`'s expandable rows, as each row's own key and its
/// parent's, in the frame's order.
fn parents(frame: &GuiListFrame) -> Vec<(String, Option<String>)> {
    let index = parent_index(frame);
    frame
        .rows
        .iter()
        .filter(|row| row.expandable)
        .map(|row| {
            let parent = index
                .get(&row.key)
                .cloned()
                .flatten()
                .map(|parent| parent.as_str().to_owned());
            (row.key.as_str().to_owned(), parent)
        })
        .collect()
}

/// Contract (design D1): the parent index names each expandable row's nearest
/// earlier row at a smaller depth, and no parent for a depth-0 row.
#[test]
fn the_parent_index_names_each_rows_parent() {
    assert_eq!(
        parents(&accordion_frame()),
        vec![
            ("Show".to_owned(), None),
            ("Season".to_owned(), Some("Show".to_owned())),
            ("Disc".to_owned(), Some("Season".to_owned())),
            ("Season two".to_owned(), Some("Show".to_owned())),
            ("Other".to_owned(), None),
        ],
        "the parent index named the wrong parent"
    );
}

/// Contract (design D1): an open closes the key's open siblings under the same
/// parent, and their descendants keep their entries, so a sibling reopens with
/// its children as they were.
#[test]
fn an_open_closes_open_siblings_and_keeps_their_descendants() {
    let state = toggled(
        &accordion_frame(),
        ListState {
            open: vec![key("Season"), key("Disc")],
            ..ListState::default()
        },
        &[GuiListAct::Toggle(key("Season two"), true)],
    );
    assert_eq!(
        state.open,
        vec![key("Disc"), key("Season two")],
        "the open did not close the sibling alone"
    );
}

/// Contract (design D1): an open under a narrowing filter shuts the siblings the
/// filter opened, so only the node the user opened stays open.
#[test]
fn an_open_under_a_filter_shuts_the_filter_opened_siblings() {
    let state = toggled(
        &accordion_frame(),
        ListState {
            filter: "e".to_owned(),
            ..ListState::default()
        },
        &[GuiListAct::Toggle(key("Season two"), true)],
    );
    assert_eq!(
        state.filter_closed,
        vec![key("Season")],
        "the open left a filter-opened sibling open"
    );
    assert!(
        !state.filter_closed.contains(&key("Season two")),
        "the open closed the row it opened"
    );
    assert!(
        state.open.is_empty(),
        "an open under a filter wrote the open set"
    );
}

/// Contract (design D1, spec "In every GUI tree list ... a node that opens
/// closes every open sibling"): the Playlists tree keeps one playlist open, so
/// the window's open set agrees with the core's one open playlist.
#[test]
fn a_second_playlist_open_leaves_one_open_key() {
    let state = toggled(
        &playlists_frame(),
        ListState::default(),
        &[
            GuiListAct::Toggle(key("playlist-a"), true),
            GuiListAct::Toggle(key("playlist-b"), true),
        ],
    );
    assert_eq!(
        state.open,
        vec![key("playlist-b")],
        "the second playlist open left two open keys"
    );
}

/// The painted rows and layout the tree builds for `frame` at `state`.
fn painted_list(frame: &GuiListFrame, state: &ListState) -> ListRows<GuiRowKey, TreeExtra> {
    ListRows::new(painted(frame, state).rows, library_heights(frame), None)
}

/// Publish `list` as the tree's painted facts (design D2, D3): the layout and
/// the keys that name its spans.
fn publish_facts(states: &ListStates, list: &ListRows<GuiRowKey, TreeExtra>) {
    let keys: Arc<[GuiRowKey]> = list.rows.iter().map(|row| row.key.clone()).collect();
    states.publish_painted(
        &list_id(),
        PaintedLayout {
            layout: list.layout.clone(),
            keys: Some(keys),
            open: None,
            parents: None,
        },
    );
}

/// The offset in `list`'s view of the row `key`, at `scroll_top`.
fn offset_in_view(list: &ListRows<GuiRowKey, TreeExtra>, key: &GuiRowKey, scroll_top: f32) -> f32 {
    let index = list
        .rows
        .iter()
        .position(|row| &row.key == key)
        .expect("the tree paints the row");
    let (top, _) = list.layout.span(index).expect("the tree laid the row out");
    top - scroll_top
}

/// The scroll offset the anchor test starts from: midway down the fixture, so
/// the opened row sits below the sibling its open closes.
const SCROLL: f32 = 100.0;

/// What the anchor test reads back: the row's offset in the view before the
/// open, the offset it holds after the settle, and the scroll offset written.
type AnchorAnswer = Rc<RefCell<Option<(f32, f32, f32)>>>;

/// Contract (design D2, spec "the opened node's row stays at the same place in
/// the list's view"): an open that closes a sibling above the row scrolls the
/// list by the closed rows' height, so the row keeps its offset in the view.
#[test]
fn an_accordion_close_keeps_the_opened_rows_offset_in_view() {
    let frame = accordion_frame();
    let answer: AnchorAnswer = Rc::new(RefCell::new(None));
    let captured = Rc::clone(&answer);
    let mut vdom = VirtualDom::new_with_props(
        |(frame, captured): (GuiListFrame, AnchorAnswer)| {
            let (tx, _rx) = mpsc::channel::<CoreInput>();
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let id = frame.id.clone();
            let sink = intent_sink(
                CoreLink::clone(&link),
                id.clone(),
                states.clone(),
                parent_index(&frame),
            );
            states.update(&id, |state| {
                state.open = vec![key("Show"), key("Season"), key("Disc")];
            });
            let before = painted_list(&frame, &states.state(&id));
            publish_facts(&states, &before);
            states.set_scroll(&id, before.layout.total(), SCROLL);
            let viewed = offset_in_view(&before, &key("Season two"), SCROLL);
            sink.call(GuiListIntent::new(
                id.clone(),
                GuiListAct::Toggle(key("Season two"), true),
            ));
            let after = painted_list(&frame, &states.state(&id));
            settle_anchor(&states, &id, &after.rows, &after.layout);
            let settled = states.scroll(&id).scroll_top;
            assert!(
                states.state(&id).pending_anchor.is_none(),
                "the settle left the anchor pending"
            );
            *captured.borrow_mut() = Some((
                viewed,
                offset_in_view(&after, &key("Season two"), settled),
                settled,
            ));
            rsx! {}
        },
        (frame, captured),
    );
    vdom.rebuild_in_place();
    let (viewed, kept, settled) = answer.borrow().expect("the anchor test ran");
    assert!(
        (kept - viewed).abs() < 0.01,
        "the opened row moved in the view: {viewed} became {kept}"
    );
    assert!(
        settled < SCROLL,
        "the sibling the open closed did not move the list"
    );
}

/// The height every row of the pinned fixture paints at: the chain's arithmetic
/// is the layout's, so a uniform row keeps the offsets exact.
const BAND_ROW_HEIGHT: f32 = 20.0;

/// One row of the pinned fixture: `name` at `depth`, opening when `expandable`.
fn band_row(name: &str, depth: usize, expandable: bool) -> ListRow<GuiRowKey, TreeExtra> {
    let role = if expandable {
        GuiRowRole::Root
    } else {
        GuiRowRole::Leaf
    };
    ListRow::from_frame(role_row(name, role, depth, expandable), TreeExtra::None)
}

/// The pinned fixture, in paint order: an open root over an open branch and its
/// two leaves, a closed branch, and a second closed root over a leaf. At twenty
/// pixels a row: the root ends at 20, the branch at 40, its leaves at 60 and 80,
/// the closed branch at 100, the second root at 120.
fn band_rows() -> Vec<ListRow<GuiRowKey, TreeExtra>> {
    [
        ("Show", 0, true),
        ("Season", 1, true),
        ("leaf-a", 2, false),
        ("leaf-b", 2, false),
        ("B-side", 1, true),
        ("Other", 0, true),
        ("other-leaf", 1, false),
    ]
    .into_iter()
    .map(|(name, depth, expandable)| band_row(name, depth, expandable))
    .collect()
}

/// The pinned fixture's chain, titled by each pinned row's key, with `open`
/// scrolled to `top`.
fn chain(open: &[&str], top: f32) -> Vec<String> {
    let rows = band_rows();
    let layout = RowLayout::new(&rows, RowHeights::uniform(BAND_ROW_HEIGHT));
    let open: HashMap<GuiRowKey, bool> = rows
        .iter()
        .map(|row| (row.key.clone(), open.contains(&row.key.as_str())))
        .collect();
    pinned_chain(&rows, &open, &layout, top)
        .into_iter()
        .map(|index| rows[index].key.as_str().to_owned())
        .collect()
}

/// Contract (design D3, spec "The rows of the open path stay pinned at the top of
/// a tree list"): the band holds the open ancestors of the row in view, from the
/// outermost down, and a node whose last row the viewport scrolled past leaves it.
#[rstest]
#[case::no_open_node_in_view(&[], 50.0, vec![])]
#[case::one_open_root_scrolled_past(&["Show"], 25.0, vec!["Show"])]
#[case::a_root_and_a_branch_scrolled_past(&["Show", "Season"], 45.0, vec!["Show", "Season"])]
#[case::the_open_nodes_own_row_in_view(&["Show"], 5.0, vec![])]
#[case::scrolled_past_a_nodes_last_row(&["Show", "Season"], 85.0, vec!["Show"])]
fn the_pinned_chain_holds_the_open_ancestors_of_the_row_in_view(
    #[case] open: &[&str],
    #[case] top: f32,
    #[case] expected: Vec<&str>,
) {
    assert_eq!(
        chain(open, top),
        expected,
        "the band held the wrong rows for the top edge {top}"
    );
}
