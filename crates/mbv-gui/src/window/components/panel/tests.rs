//! Headless tests of PANEL BASE's functional decisions (`gui-component-architecture`
//! design D1, D9, D10): the no-collapse rule, which keeps the `z` toggle off
//! while the Library panel does not show beside the queue, and the divider drag,
//! which reports the sized column's new width until it ends. The state the
//! measurement and the toggles pick is `window/panel/tests.rs`; each state's
//! region order, the rail's and the strip's own content, and every hover look are
//! shape, so no test checks them here. No test opens a window, sleeps, or reaches
//! the core.

use std::cell::RefCell;
use std::rc::Rc;

use dioxus_native::prelude::*;

use super::{DividerDrag, DividerSide, painted_toggles};
use crate::bridge::frame::GuiPanelToggles;
use crate::bridge::layout::LayoutSize;
use crate::window::panel::{GuiPanelState, panel_state};

/// A container tall enough for the expanded artboard, so the size picks no
/// state and only the toggles do.
const TALL: LayoutSize = LayoutSize {
    width: 640.0,
    height: 900.0,
};

/// The sized column's width when the drag starts, in pixels.
const START_WIDTH: f32 = 300.0;

/// The pointer x a drag starts at, in pixels.
const ORIGIN_X: f64 = 100.0;

/// The toggles a test hands the rule: the collapse on, the fold as asked.
fn collapsed(queue_folded: bool) -> GuiPanelToggles {
    GuiPanelToggles {
        collapsed: true,
        queue_folded,
        ui_reset_epoch: 0,
    }
}

/// One pointer fact the root reports to a drag under way.
#[derive(Clone, Copy)]
enum Step {
    /// A move to this pointer x.
    Move(f64),
    /// The release or cancel that ends the drag.
    Release,
}

/// What a mounted scope runs one drag with.
#[derive(Clone)]
struct DragRun {
    /// The side the sized column sits on.
    side: DividerSide,
    /// The pointer facts the root reports, in order.
    steps: Vec<Step>,
    /// The widths the drag reports, in order.
    reported: Rc<RefCell<Vec<f32>>>,
}

/// Run one drag in a mounted scope — `Callback::new` and `Signal::new` need one —
/// and return the widths it reported.
fn drag_reports(side: DividerSide, steps: &[Step]) -> Vec<f32> {
    let reported = Rc::new(RefCell::new(Vec::new()));
    let run = DragRun {
        side,
        steps: steps.to_vec(),
        reported: Rc::clone(&reported),
    };
    let mut vdom = VirtualDom::new_with_props(
        |run: DragRun| {
            let mut drag = DividerDrag::new();
            let dragging = use_signal(|| false);
            let sink = Rc::clone(&run.reported);
            let on_drag = Callback::new(move |width: f32| sink.borrow_mut().push(width));
            drag.start(ORIGIN_X, START_WIDTH, run.side, dragging, on_drag);
            for step in &run.steps {
                match step {
                    Step::Move(client_x) => drag.pointer_move(*client_x),
                    Step::Release => drag.end(),
                }
            }
            rsx! {}
        },
        run,
    );
    vdom.rebuild_in_place();
    reported.borrow().clone()
}

/// Contract (task 13.24, design D10): the collapse toggle paints the rail only
/// while the Library panel shows beside the queue, so a queue-only window keeps
/// the expanded artboard; the queue fold is untouched and still folds the queue.
#[rstest::rstest]
#[case::a_queue_only_window_keeps_the_expanded_artboard(false, false, GuiPanelState::Expanded)]
#[case::a_collapsed_panel_beside_the_library_paints_the_rail(true, false, GuiPanelState::Rail)]
#[case::a_queue_only_window_still_folds_its_queue(false, true, GuiPanelState::ExpandedWithoutQueue)]
fn the_collapse_toggle_applies_only_beside_the_library(
    #[case] library_visible: bool,
    #[case] queue_folded: bool,
    #[case] expected: GuiPanelState,
) {
    let toggles = painted_toggles(collapsed(queue_folded), library_visible);

    assert_eq!(panel_state(TALL, &toggles), expected);
}

/// Contract (task 13.24, design D10): a drag reports the sized column's new
/// width — the width it started from plus the drag distance, signed by the side
/// the column sits on.
#[rstest::rstest]
#[case::a_drag_right_widens_a_left_column(DividerSide::Left, 340.0)]
#[case::a_drag_right_narrows_a_right_column(DividerSide::Right, 260.0)]
fn a_drag_reports_the_sized_columns_new_width(#[case] side: DividerSide, #[case] expected: f32) {
    let reported = drag_reports(side, &[Step::Move(ORIGIN_X + 40.0)]);

    assert_eq!(reported, vec![expected]);
}

/// Contract (task 13.24, design D10): the release ends the drag, so a pointer
/// that moves on afterwards resizes nothing.
#[test]
fn a_released_drag_reports_nothing_more() {
    let reported = drag_reports(
        DividerSide::Left,
        &[
            Step::Move(ORIGIN_X + 40.0),
            Step::Release,
            Step::Move(ORIGIN_X + 90.0),
        ],
    );

    assert_eq!(reported, vec![340.0]);
}
