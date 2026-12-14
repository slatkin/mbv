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

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListRowFrame, GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::components::list::host::{RowHost, SubtreeFacts};
use crate::window::components::list::row::WellEdge;
use crate::window::components::list::viewport::ListRows;
use crate::window::components::list::{ListRow, ListSink, RowState};
use crate::window::list_states::{ListState, ListStates, PaintedLayout, RenameDraft};
use crate::window::test_fixture::{attribute_values, marked_values, poll_until_idle};

use super::super::heights::library_heights;
use super::geometry::{TREE_BRANCH_ROW_HEIGHT, TREE_LEAF_ROW_HEIGHT, TREE_ROOT_ROW_HEIGHT};
use super::paint::{TreePaint, painted, subtree_kept};
use super::rows::{Collections, collections, parent_index};
use super::{TreeExtra, WellInset, intent_sink, rename_cells, settle_anchor};
use crate::window::components::list::RowMotion;

mod collection;
mod motion;
mod pinned;
mod rail;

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
        open_seed: None,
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

/// The painted well rows' well edges, in paint order.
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

/// The painted well rows' well edge and extra height, in paint order.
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

/// A tree of two roots whose first root holds `len` leaves and a branch with
/// `len` leaves of its own — one well run, because the branch joins it — and the
/// second root a run of `len` leaves.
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

/// A one-season show: one root, one branch under it, and that branch's two
/// episodes.
fn season_frame() -> GuiListFrame {
    tree_frame(vec![
        role_row("Show", GuiRowRole::Root, 0, true),
        role_row("Season", GuiRowRole::Branch, 1, true),
        role_row("Episode one", GuiRowRole::Leaf, 2, false),
        role_row("Episode two", GuiRowRole::Leaf, 2, false),
    ])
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
                collections(&case.frame),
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
                Collections::default(),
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

/// Contract (design D4): a branch's swatch position counts the frame's branch
/// rows under its root, from 0 and restarted by the next root, and a filter
/// does not change it — the filter drops rows, never re-counts the ones it
/// keeps.
#[test]
fn a_branch_swatch_position_counts_the_frames_branch_rows_under_its_root_and_a_filter_changes_none()
{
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
        "the frame's branches did not count from 0 under each root"
    );
    let filtered = ListState {
        filter: "second".to_owned(),
        ..state
    };
    assert_eq!(
        painted_siblings(&painted(&frame, &filtered)),
        vec![("Second season".to_owned(), 1)],
        "the filter re-counted the branch it kept"
    );
}

/// Contract (design D3, D5): a well row's edge follows its place in its painted
/// run, and a root or collection row ends the run — a branch row joins it.
#[rstest]
#[case(1, vec![WellEdge::First, WellEdge::Middle, WellEdge::Last, WellEdge::Only])]
#[case(
    2,
    vec![
        WellEdge::First,
        WellEdge::Middle,
        WellEdge::Middle,
        WellEdge::Middle,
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
        WellEdge::Middle,
        WellEdge::Middle,
        WellEdge::Middle,
        WellEdge::Middle,
        WellEdge::Last,
        WellEdge::First,
        WellEdge::Middle,
        WellEdge::Last,
    ]
)]
fn a_well_edge_follows_its_painted_run(#[case] len: usize, #[case] expected: Vec<WellEdge>) {
    let state = ListState {
        open: vec![key("Show"), key("Season"), key("Other")],
        ..ListState::default()
    };
    let paint = painted(&wells_frame(len), &state);
    assert_eq!(
        painted_wells(&paint),
        expected,
        "a well row's well edge did not follow its painted run"
    );
    assert_eq!(
        painted_gaps(&paint),
        gaps(&expected),
        "a well row's extra height did not hold its well's gaps"
    );
}

/// Contract (design D1, D5): one well holds the seasons and the episodes of an
/// open season, so an episode does not start a run of its own — the run's
/// `First` … `Last` spans the season and its episodes.
#[test]
fn an_open_seasons_episodes_share_the_seasons_well_run() {
    let state = ListState {
        open: vec![key("Show"), key("Season")],
        ..ListState::default()
    };
    let paint = painted(&season_frame(), &state);
    assert_eq!(
        painted_wells(&paint),
        vec![WellEdge::First, WellEdge::Middle, WellEdge::Last],
        "the season's episodes did not share the season's well run"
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
/// open, the offset it holds after the settle, the scroll offset written, the
/// content's collapse shift, and the height of the rows shrinking out.
type AnchorAnswer = Rc<RefCell<Option<(f32, f32, f32, f32, f32)>>>;

/// Contract (design D2, spec "the opened node's row stays at the same place in
/// the list's view"): an open that closes a sibling above the row scrolls the
/// list by the closed rows' height, so the row keeps its offset in the view,
/// and the content slides back over that height while those rows shrink.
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
                collections(&frame),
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
            settle_anchor(
                &states,
                &id,
                &after.rows,
                &after.layout,
                library_heights(&frame),
            );
            let settled = states.scroll(&id).scroll_top;
            assert!(
                states.state(&id).pending_anchor.is_none(),
                "the settle left the anchor pending"
            );
            let heights = library_heights(&frame);
            let leaving = after
                .rows
                .iter()
                .filter(|row| row.motion == RowMotion::Leave)
                .map(|row| heights.of(row))
                .sum();
            *captured.borrow_mut() = Some((
                viewed,
                offset_in_view(&after, &key("Season two"), settled),
                settled,
                states.state(&id).motion.map_or(0.0, |motion| motion.shift),
                leaving,
            ));
            rsx! {}
        },
        (frame, captured),
    );
    vdom.rebuild_in_place();
    let (viewed, kept, settled, shift, leaving) = answer.borrow().expect("the anchor test ran");
    assert!(
        (kept - viewed).abs() < 0.01,
        "the opened row moved in the view: {viewed} became {kept}"
    );
    assert!(
        settled < SCROLL,
        "the sibling the open closed did not move the list"
    );
    assert!(
        leaving > 0.0 && (shift - leaving).abs() < 0.01,
        "the rows closing above would move the opened row: {shift} for {leaving}"
    );
}

/// A tree root's row: the row the tree's level 1 paints, with the inset fact
/// the walk records on it.
fn root_row(inset: WellInset, name: &str) -> ListRow<GuiRowKey, TreeExtra> {
    let frame = role_row(name, GuiRowRole::Root, 1, true);
    ListRow::from_frame(
        frame,
        TreeExtra::Item {
            sibling: None,
            well: None,
            inset,
            under_branch: false,
        },
    )
}

/// The tree's two kinds of root in one host: the row under a band, and the row
/// of a tree that has no band.
fn roots_root() -> Element {
    let sink = ListSink::new(
        list_id(),
        Callback::new(|_: GuiListIntent| {}),
        Callback::new(|key: GuiRowKey| key),
    );
    rsx! {
        div {
            RowHost::<TreeExtra> {
                row: root_row(WellInset::Banded, "show"),
                state: RowState::default(),
                subtree: SubtreeFacts::default(),
                height: TREE_ROOT_ROW_HEIGHT,
                sender: sink.sender(),
            }
            RowHost::<TreeExtra> {
                row: root_row(WellInset::Top, "playlist"),
                state: RowState::default(),
                subtree: SubtreeFacts::default(),
                height: TREE_ROOT_ROW_HEIGHT,
                sender: sink.sender(),
            }
        }
    }
}

/// The painted roots, after their first build settled.
fn roots_document() -> DioxusDocument {
    let mut doc = DioxusDocument::new(VirtualDom::new(roots_root), DocumentConfig::default());
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// The `style` of every painted row button of `role`, in document order.
fn row_button_styles(doc: &DioxusDocument, role: &str) -> Vec<String> {
    let dom = doc.inner();
    let selector = format!("[data-list-row=\"{role}\"]");
    let buttons = dom
        .query_selector_all(&selector)
        .expect("the selector is valid");
    buttons
        .into_iter()
        .map(|id| {
            dom.get_node(id)
                .and_then(|node| node.attr("style".into()))
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

/// Contract (change `tree-list-visual-hierarchy` design D1, D2, D6): a root
/// indents by its own inset — 30 px under a band, 14 px at depth 0 — and no root
/// paints a divider.
#[test]
fn a_root_indents_by_its_inset_and_paints_no_divider() {
    let styles = row_button_styles(&roots_document(), "root");
    assert_eq!(styles.len(), 2, "the tree painted no pair of root rows");
    assert!(
        styles[0].contains("padding: 0 14px 0 30px;"),
        "the root under a band painted no level-1 indent: {}",
        styles[0]
    );
    assert!(
        styles[1].contains("padding: 0 14px 0 14px;"),
        "the depth-0 root painted no tree inset: {}",
        styles[1]
    );
    assert!(
        styles.iter().all(|style| !style.contains("border-bottom")),
        "a root painted a divider: {styles:?}"
    );
}

/// A branch's row: an open season carrying its year and its episode count, as
/// the projection mints one, under a band.
fn branch_row() -> ListRow<GuiRowKey, TreeExtra> {
    let mut frame = role_row("Season one", GuiRowRole::Branch, 1, true);
    frame.cells.subtitle = Some("1998".to_owned());
    frame.cells.facts = vec![GuiMetaSegmentFrame {
        text: "12 episodes".to_owned(),
        kind: GuiMetaKindFrame::Count,
    }];
    ListRow::from_frame(
        frame,
        TreeExtra::Item {
            sibling: Some(0),
            well: Some(WellEdge::Only),
            inset: WellInset::Banded,
            under_branch: false,
        },
    )
}

/// The branch through the shared row host, with the branch painter painting it:
/// the tree's level, one row.
fn branch_root() -> Element {
    let sink = ListSink::new(
        list_id(),
        Callback::new(|_: GuiListIntent| {}),
        Callback::new(|key: GuiRowKey| key),
    );
    rsx! {
        RowHost::<TreeExtra> {
            row: branch_row(),
            state: RowState {
                open: Some(true),
                ..RowState::default()
            },
            subtree: SubtreeFacts::default(),
            height: TREE_BRANCH_ROW_HEIGHT,
            sender: sink.sender(),
        }
    }
}

/// The painted branch, after its first build settled.
fn branch_document() -> DioxusDocument {
    let mut doc = DioxusDocument::new(VirtualDom::new(branch_root), DocumentConfig::default());
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// The `style` of the painted node `selector` names.
fn painted_style(doc: &DioxusDocument, selector: &str) -> String {
    let dom = doc.inner();
    let node = dom
        .query_selector(selector)
        .expect("the selector is valid")
        .expect("the row paints the node");
    dom.get_node(node)
        .and_then(|node| node.attr("style".into()))
        .unwrap_or_default()
        .to_owned()
}

/// The `class` of the painted node `selector` names.
fn painted_class(doc: &DioxusDocument, selector: &str) -> String {
    let dom = doc.inner();
    let node = dom
        .query_selector(selector)
        .expect("the selector is valid")
        .expect("the row paints the node");
    dom.get_node(node)
        .and_then(|node| node.attr("class".into()))
        .unwrap_or_default()
        .to_owned()
}

/// The `style` of every box above the painted `selector`, nearest first: the
/// strip is the box the row's button sits in, whatever the painter nests there.
fn ancestor_styles(doc: &DioxusDocument, selector: &str) -> Vec<String> {
    let dom = doc.inner();
    let Ok(Some(start)) = dom.query_selector(selector) else {
        return Vec::new();
    };
    let mut styles = Vec::new();
    let mut above = dom.get_node(start).and_then(|node| node.parent);
    while let Some(id) = above {
        let Some(node) = dom.get_node(id) else {
            break;
        };
        if let Some(style) = node.attr("style".into()) {
            styles.push(style.to_owned());
        }
        above = node.parent;
    }
    styles
}

/// Whether the painted nodes `selector` and `other` are children of one box.
fn share_a_box(doc: &DioxusDocument, selector: &str, other: &str) -> bool {
    let dom = doc.inner();
    let parent_of = |selector: &str| -> Option<blitz_dom::NodeId> {
        dom.query_selector(selector)
            .ok()
            .flatten()
            .and_then(|id| dom.get_node(id))
            .and_then(|node| node.parent)
    };
    match (parent_of(selector), parent_of(other)) {
        (Some(box_id), Some(other_box)) => box_id == other_box,
        _ => false,
    }
}

/// Contract (change `tree-list-visual-hierarchy` design D2, D7): a branch paints
/// one line of the well — a strip at its root's inset, the well's segment inside
/// it, and the 14 px swatch, the title, and the facts on that one line — with no
/// state chevron, no rail, and no divider.
#[test]
fn a_branch_paints_its_well_line_with_no_chevron_rail_or_divider() {
    let doc = branch_document();
    assert_eq!(
        marked_values(&doc, "data-tree-well", "data-tree-well"),
        vec!["only".to_owned()],
        "the branch painted no well segment of its own"
    );
    assert!(
        painted_style(&doc, "[data-tree-well]").contains("height: 34px;"),
        "the well's segment did not hold the row and the well's floor padding"
    );
    assert_eq!(
        attribute_values(&doc, "data-tree-swatch"),
        vec!["1".to_owned()],
        "the branch painted no swatch"
    );
    assert!(
        painted_style(&doc, "[data-tree-swatch]").contains("width: 14px; height: 14px;"),
        "the swatch is not the well's 14 px square"
    );
    assert!(
        share_a_box(&doc, "[data-list-title]", "[data-list-facts]"),
        "the title and the facts did not paint on one line"
    );
    assert_eq!(
        marked_values(&doc, "data-list-facts", "data-list-facts"),
        vec!["1998 · 12 episodes".to_owned()],
        "the branch painted no facts line"
    );
    assert!(
        painted_class(&doc, "[data-list-facts]").contains("truncate"),
        "the facts line does not cut with an ellipsis"
    );
    assert!(
        painted_style(&doc, "[data-list-facts]")
            .contains("flex-shrink: 1; min-width: 0; max-width: 50%;"),
        "the facts line does not give way to the title"
    );
    let strip = ancestor_styles(&doc, "[data-list-row=\"branch\"]");
    assert!(
        strip
            .iter()
            .any(|style| style.contains("padding: 4px 0 4px 30px")
                && style.contains("background: var(--ef-bg0)")),
        "the strip did not start at its root's inset: {strip:?}"
    );
    assert!(
        matches!(doc.inner().query_selector("svg"), Ok(None)),
        "the branch painted a state chevron"
    );
    assert!(
        attribute_values(&doc, "data-tree-rail").is_empty(),
        "the branch painted a rail"
    );
    assert!(
        !painted_style(&doc, "[data-list-row=\"branch\"]").contains("border-bottom"),
        "the branch painted a divider"
    );
}

/// A leaf's row: an episode under a branch when `under_branch`, and the item
/// directly under a root otherwise, both in a well run of their own.
fn leaf_row(under_branch: bool, name: &str) -> ListRow<GuiRowKey, TreeExtra> {
    let depth = if under_branch { 2 } else { 1 };
    ListRow::from_frame(
        role_row(name, GuiRowRole::Leaf, depth, false),
        TreeExtra::Item {
            sibling: None,
            well: Some(WellEdge::Only),
            inset: WellInset::Banded,
            under_branch,
        },
    )
}

/// The tree's two kinds of leaf in one host: the episode under a branch, and the
/// item directly under a root.
fn leaves_root() -> Element {
    let sink = ListSink::new(
        list_id(),
        Callback::new(|_: GuiListIntent| {}),
        Callback::new(|key: GuiRowKey| key),
    );
    rsx! {
        div {
            RowHost::<TreeExtra> {
                row: leaf_row(true, "Episode one"),
                state: RowState::default(),
                subtree: SubtreeFacts::default(),
                height: TREE_LEAF_ROW_HEIGHT,
                sender: sink.sender(),
            }
            RowHost::<TreeExtra> {
                row: leaf_row(false, "Item"),
                state: RowState::default(),
                subtree: SubtreeFacts::default(),
                height: TREE_LEAF_ROW_HEIGHT,
                sender: sink.sender(),
            }
        }
    }
}

/// The painted leaves, after their first build settled.
fn leaves_document() -> DioxusDocument {
    let mut doc = DioxusDocument::new(VirtualDom::new(leaves_root), DocumentConfig::default());
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// Contract (change `tree-list-visual-hierarchy` design D2, D7): a leaf under a
/// branch indents one swatch step (24 px) past the well's own 14 px inset, and a
/// leaf directly under a root keeps the well's inset.
#[test]
fn a_leaf_indents_under_a_branch_and_not_under_a_root() {
    let styles = row_button_styles(&leaves_document(), "leaf");
    assert_eq!(styles.len(), 2, "the tree painted no pair of leaf rows");
    assert!(
        styles[0].contains("padding: 0 14px 0 38px;"),
        "the leaf under a branch painted no swatch indent: {}",
        styles[0]
    );
    assert!(
        styles[1].contains("padding: 0 14px 0 14px;"),
        "the leaf under a root painted no well inset: {}",
        styles[1]
    );
}
