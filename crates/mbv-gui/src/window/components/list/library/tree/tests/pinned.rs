//! Headless tests of TREE's pinned band (`tree-accordion-library-roots` design
//! D3, D4): the pure walk that names the rows a scrolled tree keeps at its top,
//! and the band a tree paints from it — the pinned row's painted title, the wheel
//! it handles itself, and the press that closes its node and scrolls it home —
//! or, on a collection band, keeps the category open and scrolls it home.
//! The walk's cases read the cached rows and their layout; the band's mount the
//! level over a laid-out document and dispatch real Blitz events, so no window
//! opens, nothing sleeps, and the acts land in a channel, never in a core.
//!
//! The mounted tree also carries the record an open writes (change
//! `tree-accordion-animated-toggles`), so the rows it grew paint their mark on the
//! `li` beside the band's own facts.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;

use blitz_dom::Document as _;
use blitz_dom::UserAgentStylesheet;
use blitz_traits::events::MouseEventButtons;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use crate::bridge::frame::list::{
    GuiChoiceKey, GuiLetterFrame, GuiLettersFrame, GuiListFrame, GuiListRowFrame, GuiRowKey,
    GuiRowRole, GuiRowSwitchFrame, GuiRowSwitchOptionFrame,
};
use crate::bridge::intent::GuiListAct;
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::list::LibraryTreeView;
use crate::window::components::list::ListRow;
use crate::window::components::list::viewport::{RowHeights, RowLayout};
use crate::window::input::f32_from_f64;
use crate::window::list_states::{ListStates, TreeMotion};
use crate::window::pointer_target::ROW_ATTRIBUTE;
use crate::window::sections::SectionRef;
use crate::window::test_fixture::{MountedBoxes, PointerKind, attribute_values, pointer};

use super::super::TreeExtra;
use super::super::pinned::pinned_chain;
use super::{key, list_id, role_row, tree_frame};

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

/// Contract (design D3, spec "The headers of a tree list stay pinned at the top" of
/// a tree list"): the band holds the open ancestors of the row in view, from the
/// outermost down, and a node whose last row the viewport scrolled past leaves it.
#[rstest]
#[case::no_open_node_in_view(&[], 50.0, vec![])]
#[case::one_open_root_scrolled_past(&["Show"], 25.0, vec!["Show"])]
#[case::a_root_and_a_branch_scrolled_past(&["Show", "Season"], 45.0, vec!["Show", "Season"])]
#[case::the_open_nodes_own_row_reaches_the_top(&["Show"], 5.0, vec!["Show"])]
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

/// The headers fixture, in paint order at twenty pixels a row: an open root, the
/// letter A over a closed artist and an open one with its leaf, and the letter B
/// over a closed artist.
fn lettered_rows() -> Vec<ListRow<GuiRowKey, TreeExtra>> {
    [
        ("Jazz", GuiRowRole::Root, 0, true),
        ("A", GuiRowRole::Heading, 1, false),
        ("Abbey", GuiRowRole::Root, 1, true),
        ("Alice", GuiRowRole::Root, 1, true),
        ("album", GuiRowRole::Leaf, 2, false),
        ("B", GuiRowRole::Heading, 1, false),
        ("Bill", GuiRowRole::Root, 1, true),
    ]
    .into_iter()
    .map(|(name, role, depth, expandable)| {
        ListRow::from_frame(role_row(name, role, depth, expandable), TreeExtra::None)
    })
    .collect()
}

/// Contract (spec "The headers of a tree list stay pinned at the top"): a letter
/// heading and an open node's row stick as soon as they reach the pinned rows
/// above them, and a letter gives its place to the next one.
#[rstest]
#[case::the_letter_reaches_the_root(5.0, vec!["Jazz", "A"])]
#[case::an_open_node_reaches_the_letter(25.0, vec!["Jazz", "A", "Alice"])]
#[case::the_next_letter_takes_over(85.0, vec!["Jazz", "B"])]
fn the_pinned_chain_holds_letter_headings_and_open_nodes(
    #[case] top: f32,
    #[case] expected: Vec<&str>,
) {
    let rows = lettered_rows();
    let layout = RowLayout::new(&rows, RowHeights::uniform(BAND_ROW_HEIGHT));
    let open = HashMap::from([(key("Jazz"), true), (key("Alice"), true)]);
    let pinned: Vec<&str> = pinned_chain(&rows, &open, &layout, top)
        .into_iter()
        .map(|index| rows[index].key.as_str())
        .collect();
    assert_eq!(
        pinned, expected,
        "the band held the wrong rows for the top edge {top}"
    );
}

/// The root the band's component tests scroll past.
const BAND_ROOT: &str = "Jazz";

/// The tree the band's component tests paint: an open root over thirty artist
/// rows, so a scroll past the root's own row leaves only its children in view.
fn band_frame() -> GuiListFrame {
    let mut rows = vec![role_row(BAND_ROOT, GuiRowRole::Root, 0, true)];
    rows.extend(
        (0..30).map(|index| role_row(&format!("artist-{index}"), GuiRowRole::Leaf, 1, false)),
    );
    tree_frame(rows)
}

/// The collection the switch cases own: the depth-0 band their frame paints.
pub(super) const BAND_CATEGORY: &str = "Jazz";

/// The window the switch cases' band marks chosen.
const ACTIVE_CHOICE: &str = "7d";

/// The window the switch cases press: the option beside the chosen one, so the
/// press names a change rather than the state the row already holds.
pub(super) const PRESSED_CHOICE: &str = "14d";

/// A collection band row of `name` offering the inline switch `7d` / `14d` /
/// `30d`, `active` chosen (change `homevideos-grouped-tree-view` design D4).
fn switch_row(name: &str, active: &str) -> GuiListRowFrame {
    let mut row = role_row(name, GuiRowRole::Collection, 0, true);
    row.switch = Some(GuiRowSwitchFrame {
        label: name.to_owned(),
        options: [ACTIVE_CHOICE, PRESSED_CHOICE, "30d"]
            .into_iter()
            .map(|window| GuiRowSwitchOptionFrame {
                key: GuiChoiceKey::new(window),
                label: window.to_uppercase(),
                active: window == active,
            })
            .collect(),
    });
    row
}

/// The tree the switch cases paint: the open collection band offering the inline
/// switch over thirty video rows, so a scroll past the band's own row pins it and
/// leaves only its rows in view.
pub(super) fn category_frame() -> GuiListFrame {
    let mut rows = vec![switch_row(BAND_CATEGORY, ACTIVE_CHOICE)];
    rows.extend(
        (0..30).map(|index| role_row(&format!("clip-{index}"), GuiRowRole::Leaf, 1, false)),
    );
    tree_frame(rows)
}

/// The acts a band's press reaches: the `Toggle`s and `RowChoice`s in `acts`, as
/// the tree sent them. The mounted tree's own layout sends view reports too, and
/// a band's press never reaches those.
pub(super) fn press_acts(acts: Vec<GuiListAct>) -> Vec<GuiListAct> {
    acts.into_iter()
        .filter(|act| matches!(act, GuiListAct::Toggle(..) | GuiListAct::RowChoice(..)))
        .collect()
}

/// The selector the switch cases press: the option `window` painted inside the
/// pinned band, not the band's own row in the list it stands in for.
fn switch_option(window: &str) -> String {
    format!("[data-tree-pinned-band] [data-row-switch-option=\"{window}\"]")
}

/// The second root the box case paints below the band fixture's rows: a depth-0
/// row the list keeps painting while the band pins the open root above it, and
/// therefore the row a pinned row is compared against.
const SECOND_ROOT: &str = "Other";

/// The tree the box case paints: the band fixture under a second closed root,
/// and — when `lettered` — under a letter heading the frame's rail names, so the
/// list paints its rail beside the rows and the band.
fn box_frame(lettered: bool) -> GuiListFrame {
    let mut frame = band_frame();
    let mut rows = frame.rows.to_vec();
    rows.push(role_row(SECOND_ROOT, GuiRowRole::Root, 0, true));
    if lettered {
        rows.insert(0, role_row("J", GuiRowRole::Heading, 0, false));
        frame.letters = Some(GuiLettersFrame {
            letters: vec![GuiLetterFrame {
                letter: 'J',
                first: Some(key("J")),
            }],
        });
    }
    frame.rows = rows.into();
    frame
}

/// The mounted tree's props: the frame it paints, the node it starts open, the
/// list states it hands back, and the core channel it sends through.
#[derive(Clone)]
struct TreeProps {
    frame: GuiListFrame,
    open: GuiRowKey,
    handles: Rc<RefCell<Option<ListStates>>>,
    core: mpsc::Sender<CoreInput>,
}

/// The mounted tree: the contexts a Library tree reads — its list states, the
/// core link, the window's clock, and its timer router — and the tree itself,
/// with its root opened once, as the user's own open would leave it: the record
/// of that open moves the root's rows, so they paint their mark.
fn tree_app(props: TreeProps) -> Element {
    let TreeProps {
        frame,
        open,
        handles,
        core,
    } = props;
    let opened = frame.id.clone();
    let grown = open.clone();
    let states = use_hook(move || {
        let states = ListStates::new();
        states.update(&opened, |state| {
            state.open.push(open);
            state.motion = Some(TreeMotion {
                grow: vec![grown],
                ..TreeMotion::default()
            });
        });
        states
    });
    provide_context(states.clone());
    let link = use_hook(move || CoreLink::new(core));
    provide_context(link);
    provide_context(Arc::new(RecordingClock::new()) as Arc<dyn Clock>);
    provide_context(use_hook(FiredTimers::new));
    *handles.borrow_mut() = Some(states);
    // The window gives the column its height, so the scroller has one to scroll
    // inside; the fixture states it, because no window frame does.
    rsx! {
        div {
            style: "height: 600px; display: flex;",
            LibraryTreeView { section: SectionRef::new(frame) }
        }
    }
}

/// The fixture CSS: the utilities the Library tree lays out with, and the hover
/// controls' placement from `assets/app.css` shown at rest.
const TREE_FIXTURE_CSS: &str = concat!(
    ".flex { display: flex; }",
    ".flex-col { flex-direction: column; }",
    ".flex-1 { flex: 1 1 0%; }",
    ".flex-none { flex: none; }",
    ".min-h-0 { min-height: 0; }",
    ".min-w-0 { min-width: 0; }",
    ".items-center { align-items: center; }",
    ".justify-center { justify-content: center; }",
    ".shrink-0 { flex-shrink: 0; }",
    ".w-full { width: 100%; }",
    ".h-full { height: 100%; }",
    ".overflow-hidden { overflow: hidden; }",
    ".relative { position: relative; }",
    ".absolute { position: absolute; }",
    ".text-right { text-align: right; }",
    ".row-hover-host { position: relative; }",
    ".row-hover-actions { display: flex; position: absolute; top: 0; right: 0; bottom: 0; z-index: 1; align-items: center; }",
    "[data-row-action] { width: 24px; height: 24px; }",
    "button { padding: 0; border: 0; }",
);

/// A mounted Library tree over a laid-out headless document, with its list states
/// and the acts that reached the core.
pub(super) struct PaintedTree {
    /// The laid-out document the tree painted in.
    doc: DioxusDocument,
    /// The window's list map the tree reads and writes.
    states: ListStates,
    /// The acts the tree sent to the core.
    core: mpsc::Receiver<CoreInput>,
}

/// The mounted tree, laid out with its scroller measured.
fn painted_tree() -> PaintedTree {
    painted_tree_of(band_frame(), key(BAND_ROOT))
}

/// The mounted tree over `frame`, with `open` opened once and laid out with its
/// scroller measured.
pub(super) fn painted_tree_of(frame: GuiListFrame, open: GuiRowKey) -> PaintedTree {
    let handles = Rc::new(RefCell::new(None));
    let (core, received) = mpsc::channel();
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            tree_app,
            TreeProps {
                frame,
                open,
                handles: Rc::clone(&handles),
                core,
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(600, 600, 1.0, ColorScheme::Light)),
            ua_stylesheets: vec![
                UserAgentStylesheet::default_sheet(),
                UserAgentStylesheet::parse(TREE_FIXTURE_CSS),
            ],
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.lay_out();
    let states = handles
        .borrow_mut()
        .take()
        .expect("the tree handed its list states over");
    PaintedTree {
        doc,
        states,
        core: received,
    }
}

impl PaintedTree {
    /// Wheel `lines` lines over the tree's scroller, as the window's wheel does: a
    /// negative count scrolls the list down, which is the way Blitz reads a wheel.
    pub(super) fn scroll(&mut self, lines: f64) {
        self.doc.wheel_over("data-list-viewport", lines);
    }

    /// The offset the list's scroll store holds.
    pub(super) fn offset(&self) -> f32 {
        self.states.scroll(&list_id()).scroll_top
    }

    /// The titles of the rows the band paints, in paint order.
    pub(super) fn pinned(&self) -> Vec<String> {
        attribute_values(&self.doc, "data-tree-pinned")
    }

    /// The motion mark of every painted row that carries one, in paint order.
    fn motion_marks(&self) -> Vec<String> {
        attribute_values(&self.doc, "data-row-motion")
    }

    /// The keys of the rows the shell paints, in paint order.
    fn rows(&self) -> Vec<String> {
        attribute_values(&self.doc, ROW_ATTRIBUTE)
    }

    /// The laid-out horizontal box of the first node `selector` names: its left
    /// edge and its width, in logical pixels.
    fn horizontal_box(&self, selector: &str) -> (f32, f32) {
        let node = self
            .doc
            .inner()
            .query_selector(selector)
            .expect("the selector is valid")
            .expect("the tree paints the box");
        let rect = self
            .doc
            .inner()
            .get_client_bounding_rect(node)
            .expect("the box is laid out");
        (f32_from_f64(rect.x), f32_from_f64(rect.width))
    }

    /// One press and release on the box `selector` names.
    pub(super) fn click(&mut self, selector: &str) {
        let node = self
            .doc
            .inner()
            .query_selector(selector)
            .expect("the selector is valid")
            .expect("the tree paints the box");
        let rect = self
            .doc
            .inner()
            .get_client_bounding_rect(node)
            .expect("the box is laid out");
        let x = f32_from_f64(rect.x + rect.width / 2.0);
        let y = f32_from_f64(rect.y + rect.height / 2.0);
        self.doc
            .handle_ui_event(pointer(PointerKind::Move, x, y, MouseEventButtons::None));
        self.doc
            .handle_ui_event(pointer(PointerKind::Down, x, y, MouseEventButtons::Primary));
        self.doc
            .handle_ui_event(pointer(PointerKind::Up, x, y, MouseEventButtons::None));
        self.doc.lay_out();
    }

    /// The acts the tree sent to the core, in order.
    pub(super) fn sent(&self) -> Vec<GuiListAct> {
        self.core
            .try_iter()
            .filter_map(|input| match input {
                CoreInput::List(intent) => Some(intent.act),
                _ => None,
            })
            .collect()
    }
}

/// Contract (design D3): a pinned row paints in the box the same row has in the
/// list — the scroller's own horizontal padding at its left, and its right
/// padding plus the rail at its right — so the band never jumps wider than the
/// rows it stands in for.
#[rstest]
#[case::a_list_with_no_rail(false)]
#[case::a_list_beside_the_letter_rail(true)]
fn a_pinned_row_paints_in_its_list_row_s_box(#[case] lettered: bool) {
    let mut tree = painted_tree_of(box_frame(lettered), key(BAND_ROOT));
    tree.scroll(-6.0);

    let (pinned_left, pinned_width) = tree.horizontal_box("[data-tree-pinned]");
    let (listed_left, listed_width) =
        tree.horizontal_box(&format!("li[data-pointer-row=\"{SECOND_ROOT}\"]"));

    assert!(
        (pinned_left - listed_left).abs() < 0.5,
        "the pinned row starts at {pinned_left}, its list row at {listed_left}"
    );
    assert!(
        (pinned_width - listed_width).abs() < 0.5,
        "the pinned row is {pinned_width} wide, its list row {listed_width}"
    );
}

/// Contract (design D3, spec "The headers of a tree list stay pinned at the top" of
/// a tree list"): a tree the user scrolled past an open root's own row pins that
/// row at the top of the list. Contract (change
/// `tree-accordion-animated-toggles`): the rows the open record grew paint their
/// mark on the `li`, and the row that grew them paints none.
#[test]
fn a_tree_scrolled_past_an_open_root_pins_its_row() {
    let mut tree = painted_tree();
    tree.scroll(-6.0);

    assert_eq!(
        tree.pinned(),
        vec![BAND_ROOT.to_owned()],
        "the band did not pin the open root's row alone"
    );
    assert_eq!(
        tree.motion_marks().len(),
        tree.rows().len(),
        "a row the open revealed painted no mark"
    );
    assert!(
        tree.motion_marks().iter().all(|mark| mark == "enter"),
        "a row the open revealed painted another motion"
    );
}

/// Contract (design D3): the band is no scroll container, so it moves the list's
/// scroll store itself, by the distance the scrollbar's track moves it.
#[test]
fn a_wheel_over_the_band_scrolls_the_list() {
    let mut tree = painted_tree();
    tree.scroll(-6.0);
    let held = tree.offset();

    tree.doc.wheel_over("data-tree-pinned-band", -2.0);

    assert_eq!(
        tree.offset(),
        held + 40.0,
        "the band's wheel did not move the list by its own distance"
    );
}

/// Contract (design D4, spec "A pinned row SHALL take no other gesture"): a press
/// on a pinned row closes its node and scrolls the row under the pinned rows of
/// its own open ancestors, and it sends no `Press`, so nothing is picked.
#[test]
fn a_press_on_a_pinned_row_closes_its_node_and_scrolls_it_home() {
    let mut tree = painted_tree();
    tree.scroll(-6.0);

    tree.click("[data-tree-pinned]");

    let acts = tree.sent();
    assert!(
        acts.contains(&GuiListAct::Toggle(key(BAND_ROOT), false)),
        "the press did not close the node: {acts:?}"
    );
    assert!(
        !acts.iter().any(|act| matches!(act, GuiListAct::Press(_))),
        "the press picked the row: {acts:?}"
    );
    assert_eq!(
        tree.offset(),
        0.0,
        "the press did not scroll the row under its ancestors' pinned rows"
    );
}

/// Contract (change `homevideos-grouped-tree-view` design D4): a press on a
/// pinned collection band keeps its category open and scrolls the band's own row
/// back under the pinned headers, so the category the band heads stays where the
/// press lands. It sends no `Toggle` — the close is a non-category row's — and no
/// `Press`, so nothing is picked.
#[test]
fn a_press_on_a_pinned_collection_band_keeps_it_open_and_scrolls_it_home() {
    let mut tree = painted_tree_of(category_frame(), key(BAND_CATEGORY));
    tree.scroll(-6.0);
    assert_eq!(
        tree.pinned(),
        vec![BAND_CATEGORY.to_owned()],
        "the band did not pin the open collection"
    );

    tree.click("[data-tree-pinned] button");

    let acts = tree.sent();
    assert!(
        !acts.iter().any(|act| matches!(act, GuiListAct::Toggle(..))),
        "the press closed the category: {acts:?}"
    );
    assert!(
        !acts.iter().any(|act| matches!(act, GuiListAct::Press(_))),
        "the press picked the row: {acts:?}"
    );
    assert!(
        tree.states
            .state(&list_id())
            .open
            .contains(&key(BAND_CATEGORY)),
        "the press dropped the category's open entry"
    );
    assert_eq!(
        tree.offset(),
        0.0,
        "the press did not scroll the band's own row back under the pinned headers"
    );
}

/// Contract (change `homevideos-grouped-tree-view` design D4, task 2.2): a press
/// on a pinned band's inline switch option sends that option's `RowChoice` alone
/// — no `Toggle` — and leaves the list's scroll where it was, so a choice never
/// closes or moves the band it sits on.
#[test]
fn a_press_on_a_pinned_switch_option_sends_its_choice_alone() {
    let mut tree = painted_tree_of(category_frame(), key(BAND_CATEGORY));
    tree.scroll(-6.0);
    let held = tree.offset();
    assert!(held > 0.0, "the fixture's scroll did not pin the band");

    tree.click(&switch_option(PRESSED_CHOICE));

    assert_eq!(
        press_acts(tree.sent()),
        vec![GuiListAct::RowChoice(
            key(BAND_CATEGORY),
            GuiChoiceKey::new(PRESSED_CHOICE)
        )],
        "the option's press sent more than its own choice"
    );
    assert_eq!(tree.offset(), held, "the choice moved the list");
}
