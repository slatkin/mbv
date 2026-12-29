//! Headless tests of TREE's open and close motion (change
//! `tree-accordion-animated-toggles`): the record a write leaves, the rows the
//! paint walk marks from it, and the one-shot timer that retires it — including
//! the cancellation a write that replaces the record needs. The clock records, so
//! no test sleeps, and nothing opens a window.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use dioxus_native::prelude::*;
use rstest::rstest;

use crate::bridge::frame::list::{GuiListFrame, GuiRowKey, GuiRowRole};
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::list::viewport::RowHeights;
use crate::window::components::list::{ListRow, RowMotion};
use crate::window::list_states::{ListState, ListStates, TreeMotion};

use super::super::TreeExtra;
use super::super::intent_sink;
use super::super::motion::{MOTION_MS, armed_after, retire};
use super::super::paint::{TreePaint, painted};
use super::super::rows::{collections, parent_index, trim_leaving, without};
use super::{accordion_frame, key, list_id, painted_list, publish_facts, role_row, wells_frame};

/// A vdom scope for the motion rules: the store and the timer router hold
/// signals, so the scope creates them and every write runs inside its runtime.
struct Scope {
    vdom: VirtualDom,
    states: ListStates,
    fired: FiredTimers,
}

/// A scope with an empty store and no fired timer.
fn scope() -> Scope {
    let out: Rc<RefCell<Option<(ListStates, FiredTimers)>>> = Rc::new(RefCell::new(None));
    let mut vdom = VirtualDom::new_with_props(scope_root, Rc::clone(&out));
    vdom.rebuild_in_place();
    let (states, fired) = out
        .borrow_mut()
        .take()
        .expect("the scope built its handles");
    Scope {
        vdom,
        states,
        fired,
    }
}

/// The scope's root: the two values the motion rules hold, handed back out
/// through the fixture. The values live in the hooks after this, so the handle
/// is spent here.
fn scope_root(out: Rc<RefCell<Option<(ListStates, FiredTimers)>>>) -> Element {
    let states = use_hook(ListStates::new);
    let fired = use_hook(FiredTimers::new);
    out.borrow_mut().replace((states, fired));
    drop(out);
    rsx! {}
}

/// A deadline far past every timer the test arms, for
/// [`RecordingClock::fire_due`].
fn long_past() -> Instant {
    Instant::now() + Duration::from_secs(3600)
}

/// Contract (change `tree-accordion-animated-toggles`): the timer firing clears
/// the record, so the tree rebuilds its rows without marks.
#[test]
fn the_fired_timer_clears_the_record() {
    let scope = scope();
    let clock = RecordingClock::new();
    let timer = clock.after(Duration::from_millis(MOTION_MS));
    let states = scope.states;
    let fired = scope.fired;
    let answer = Rc::new(RefCell::new(None));
    let captured = Rc::clone(&answer);
    scope.vdom.in_runtime(|| {
        let id = list_id();
        states.set_motion(
            &id,
            Some(TreeMotion {
                grow: vec![key("Show")],
                timer: Some(timer),
                ..TreeMotion::default()
            }),
        );
        let mut fired = fired;
        fired.push(timer);
        let retired = retire(&states, &id, &mut fired);
        *captured.borrow_mut() = Some((retired, states.state(&id).motion));
    });
    assert_eq!(
        answer.borrow().clone(),
        Some((true, None)),
        "the fired timer left the record standing"
    );
}

/// Contract (change `tree-accordion-animated-toggles`): a write that replaces the
/// record cancels the timer the old one armed, so the retire of a running
/// animation never lands on the record that replaced it.
#[test]
fn a_replaced_record_cancels_its_timer() {
    let clock = RecordingClock::new();
    let timer = clock.after(Duration::from_millis(MOTION_MS));
    let replaced = TreeMotion {
        shrink: vec![key("Show")],
        ..TreeMotion::default()
    };

    assert_eq!(
        armed_after(Some(timer), Some(&replaced), &clock),
        None,
        "the view kept the timer of the record a write replaced"
    );
    assert!(
        clock.fire_due(long_past()).is_empty(),
        "the replaced record's timer still fired"
    );
}

/// The motion record the tree's sink leaves after `acts`, over `initial`, with
/// the painted facts published first so an open measures where its siblings
/// painted: the tree's own half of the acts, without the core (change
/// `tree-accordion-animated-toggles`).
fn motion_after(
    frame: &GuiListFrame,
    initial: ListState,
    acts: &[GuiListAct],
) -> Option<TreeMotion> {
    /// The motion record the fixture's render read back.
    type Answer = Rc<RefCell<Option<TreeMotion>>>;
    let answer: Answer = Rc::new(RefCell::new(None));
    let captured = Rc::clone(&answer);
    let case = (frame.clone(), initial, acts.to_vec(), captured);
    let mut vdom = VirtualDom::new_with_props(
        |(frame, initial, acts, captured): (GuiListFrame, ListState, Vec<GuiListAct>, Answer)| {
            let (tx, _rx) = mpsc::channel::<CoreInput>();
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let id = frame.id.clone();
            states.update(&id, |state| *state = initial.clone());
            publish_facts(&states, &painted_list(&frame, &initial));
            let sink = intent_sink(
                CoreLink::clone(&link),
                id.clone(),
                states.clone(),
                parent_index(&frame),
                collections(&frame),
            );
            for act in acts {
                sink.call(GuiListIntent::new(id.clone(), act));
            }
            *captured.borrow_mut() = states.state(&id).motion;
            rsx! {}
        },
        case,
    );
    vdom.rebuild_in_place();
    answer.borrow().clone()
}

/// Contract (change `tree-accordion-animated-toggles`): an open grows the row it
/// reveals and shrinks the open siblings the tree painted, and a close
/// shrinks the row's own children.
#[rstest]
#[case::an_open_below_the_sibling(
    vec!["Show", "Season two"],
    GuiListAct::Toggle(key("Season"), true),
    TreeMotion {
        grow: vec![key("Season")],
        shrink: vec![key("Season two")],
        anchor: Some(44.0),
        ..TreeMotion::default()
    },
)]
#[case::an_open_above_the_sibling(
    vec!["Show", "Season"],
    GuiListAct::Toggle(key("Season two"), true),
    TreeMotion {
        grow: vec![key("Season two")],
        shrink: vec![key("Season")],
        anchor: Some(108.0),
        ..TreeMotion::default()
    },
)]
#[case::a_close(
    vec!["Show", "Season"],
    GuiListAct::Toggle(key("Season"), false),
    TreeMotion {
        grow: Vec::new(),
        shrink: vec![key("Season")],
        ..TreeMotion::default()
    },
)]
fn a_toggle_records_the_rows_it_moves(
    #[case] open: Vec<&str>,
    #[case] act: GuiListAct,
    #[case] expected: TreeMotion,
) {
    let initial = ListState {
        open: open.iter().map(|name| key(name)).collect(),
        ..ListState::default()
    };
    assert_eq!(
        motion_after(&accordion_frame(), initial, &[act]),
        Some(expected),
        "the toggle recorded the wrong rows"
    );
}

/// Contract (change `tree-accordion-animated-toggles`): a new open or close
/// replaces the record a running one left, so the rows it moved stop where they
/// are and the new animation starts, under the other collapse name.
#[test]
fn a_second_toggle_replaces_the_record() {
    let initial = ListState {
        open: vec![key("Show"), key("Season two")],
        ..ListState::default()
    };
    let motion = motion_after(
        &accordion_frame(),
        initial,
        &[
            GuiListAct::Toggle(key("Season"), true),
            GuiListAct::Toggle(key("Other"), true),
        ],
    );
    assert_eq!(
        motion,
        Some(TreeMotion {
            grow: vec![key("Other")],
            shrink: vec![key("Show")],
            anchor: Some(116.0),
            alternate: true,
            ..TreeMotion::default()
        }),
        "the second write left the record the first one wrote"
    );
}

/// The painted rows' titles and their motion, in paint order.
fn painted_motions(paint: &TreePaint) -> Vec<(String, RowMotion)> {
    paint
        .rows
        .iter()
        .map(|row| (row.cells.title.clone(), row.motion))
        .collect()
}

/// Contract (change `tree-accordion-animated-toggles`): only the rows a growing
/// node revealed carry the growth, so a node whose children already painted
/// never animates twice.
#[test]
fn only_the_rows_a_growing_node_revealed_are_marked_enter() {
    let state = ListState {
        open: vec![key("Show"), key("Season")],
        motion: Some(TreeMotion {
            grow: vec![key("Season")],
            shrink: Vec::new(),
            ..TreeMotion::default()
        }),
        ..ListState::default()
    };
    assert_eq!(
        painted_motions(&painted(&wells_frame(1), &state, 0)),
        vec![
            ("Show".to_owned(), RowMotion::None),
            ("show-leaf-0".to_owned(), RowMotion::None),
            ("Season".to_owned(), RowMotion::None),
            ("season-leaf-0".to_owned(), RowMotion::Enter),
            ("Other".to_owned(), RowMotion::None),
        ],
        "the growth did not stop at the rows the node revealed"
    );
}

/// Contract (change `tree-accordion-animated-toggles`): the children of a node
/// the write closed still paint — they are what shrinks out — and they are no
/// open fact of the list's.
#[test]
fn a_closed_nodes_children_paint_leave_and_carry_no_open_fact() {
    let state = ListState {
        open: vec![key("Show")],
        motion: Some(TreeMotion {
            grow: Vec::new(),
            shrink: vec![key("Season")],
            ..TreeMotion::default()
        }),
        ..ListState::default()
    };
    let paint = painted(&accordion_frame(), &state, 0);
    assert_eq!(
        painted_motions(&paint),
        vec![
            ("Show".to_owned(), RowMotion::None),
            ("Season".to_owned(), RowMotion::None),
            ("Disc".to_owned(), RowMotion::Leave),
            ("Season two".to_owned(), RowMotion::None),
            ("Other".to_owned(), RowMotion::None),
        ],
        "the rows of the closed node did not paint while they shrink"
    );
    assert!(
        !paint.open.contains_key(&key("Disc")),
        "a row shrinking out stayed an open fact"
    );
    assert!(
        paint.open.contains_key(&key("Season two")),
        "the write dropped a row that stays"
    );
}

/// Contract (change `tree-accordion-animated-toggles`): the facts the window
/// publishes — its keys and its parent index — name only the rows a key can
/// reach, so a row that is only still painted to animate out is no toggle, no
/// rail entry, and no pinned row.
#[test]
fn a_row_shrinking_out_is_no_published_key_or_parent() {
    let leaving = vec![key("Disc")];
    let parents = without(parent_index(&accordion_frame()), &leaving);
    assert!(
        !parents.contains_key(&key("Disc")),
        "the parent index still named a row shrinking out"
    );
    assert!(
        parents.contains_key(&key("Season")),
        "the filter dropped a row that stays"
    );
}

/// The height a fixture row paints at, in logical pixels.
const LEAF_HEIGHT: f32 = 44.0;

/// `count` leaf rows a close shrinks out, in paint order.
fn leaving_rows(count: usize) -> Vec<ListRow<GuiRowKey, TreeExtra>> {
    (0..count)
        .map(|index| {
            let frame = role_row(&format!("leaf-{index}"), GuiRowRole::Leaf, 1, false);
            let mut row = ListRow::from_frame(frame, TreeExtra::None);
            row.motion = RowMotion::Leave;
            row
        })
        .collect()
}

/// Contract (change `tree-accordion-animated-toggles`): a close keeps only the
/// leaving rows one viewport can show. A closed Movies letter group lays its
/// whole run at one top edge, so an uncapped record paints, mounts, and
/// animates every row of it on every frame.
#[test]
fn a_close_keeps_one_viewports_height_of_leaving_rows() {
    let mut rows = leaving_rows(20);
    let motion = TreeMotion {
        shrink: vec![key("Show")],
        ..TreeMotion::default()
    };

    trim_leaving(
        &mut rows,
        &motion,
        RowHeights::uniform(LEAF_HEIGHT),
        2.0 * LEAF_HEIGHT,
    );

    let kept: Vec<GuiRowKey> = rows.iter().map(|row| row.key.clone()).collect();
    assert_eq!(
        kept,
        vec![key("leaf-0"), key("leaf-1")],
        "the trim kept more leaving rows than one viewport shows"
    );
}
