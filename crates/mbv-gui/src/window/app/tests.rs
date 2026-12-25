//! Headless tests of the window root (D16): the effects it mounts with, and
//! the drain that dispatches its queued events. The effect contract is the one
//! the review of task 4.1 pinned — the `uiResetEpoch` effect settles. Every
//! signal write marks its subscribers (an equal value included), so an effect
//! that reads a signal in its body and then writes it re-queues itself forever,
//! and the scheduler's task/effect drain never empties: the live window's render
//! loop would spin at 100 % CPU after the first frame. No scheduler entry
//! can bound that drain, so the host's effect body carries a run-count
//! tripwire: a self-queued run past the bound panics out of the scheduler,
//! and the test fails fast without hanging. The idle assertion itself drives
//! only `now_or_never(wait_for_work)` passes, which never enter the render
//! loop. The host runs the exact effect body the root runs
//! ([`note_panel_ui_reset`]). No test opens a window, sleeps, or reaches the
//! core.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use dioxus_native::prelude::*;
use futures_channel::mpsc::unbounded;
use futures_util::FutureExt;
use mbv_config::GuiPanelWidths;

use super::drain::drain_queued;
use super::reset::note_panel_ui_reset;
use super::views::{MiniView, destination_pressed};
use crate::bridge::frame::GuiPanelToggles;
use crate::bridge::sections::GuiSectionBatch;
use crate::window::arrangement::GuiArrangement;
use crate::window::channel::WindowEvent;
use crate::window::components::library_top_bar::HeaderPress;
use crate::window::pin::state::{PinState, PinnedView};
use crate::window::resize::PanelWidthsStore;
use crate::window::sections::Sections;

mod paint;
mod rail;
mod reader;

/// The pass bound for the idle assertion: a settling effect goes `Pending`
/// within a few passes; a self-triggering one never does.
const PASS_BOUND: usize = 16;

/// The run bound the effect's tripwire enforces: a settling effect runs once
/// per fold; the ninth run in one phase means the effect re-queued itself.
const RUN_BOUND: usize = 8;

/// What the root hands the test: the section stores.
type FixtureHandles = Sections;

#[derive(Clone)]
struct FixtureProps {
    runs: Rc<Cell<usize>>,
    handle: Rc<std::cell::RefCell<Option<FixtureHandles>>>,
}

/// The effect's host: the same `uiResetEpoch` fold the root's effect runs,
/// over a width store whose saver records nothing.
fn reset_host(props: FixtureProps) -> Element {
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    let widths = use_hook(|| PanelWidthsStore::new(GuiPanelWidths::default(), Arc::new(|_| {})));
    let mut store = widths;
    let host_sections = sections.clone();
    let runs = props.runs;
    use_effect(move || {
        let count = runs.get() + 1;
        runs.set(count);
        assert!(
            count <= RUN_BOUND,
            "the uiResetEpoch effect re-queued itself: run {count} of at most {RUN_BOUND}"
        );
        let _reset = note_panel_ui_reset(&mut store, &host_sections);
    });
    props.handle.borrow_mut().replace(sections);
    rsx! {
        div { "the reset effect's host" }
    }
}

struct Fixture {
    vdom: VirtualDom,
    sections: Sections,
    runs: Rc<Cell<usize>>,
}

impl Fixture {
    /// Whether the effect settled in this phase: the scheduler reached a
    /// pass with no dirty scope and no ready task, within the pass bound. A
    /// `Ready` pass runs at most one queued task or effect — never the
    /// render loop — so a self-triggering effect is caught by the tripwire
    /// in the host's effect body, not by a spin here.
    fn settles(&mut self) -> bool {
        self.runs.set(0);
        for _ in 0..PASS_BOUND {
            let work = self.vdom.wait_for_work();
            if std::pin::pin!(work).now_or_never().is_none() {
                return true;
            }
        }
        false
    }

    /// Write the `panel` section's toggles, as the drain task would.
    fn set_panel(&mut self, toggles: GuiPanelToggles) {
        let mut panel = self.sections.panel;
        self.vdom.in_runtime(move || panel.set(toggles));
    }
}

fn built() -> Fixture {
    let runs = Rc::new(Cell::new(0));
    let handle = Rc::new(std::cell::RefCell::new(None));
    let mut vdom = VirtualDom::new_with_props(
        reset_host,
        FixtureProps {
            runs: Rc::clone(&runs),
            handle: Rc::clone(&handle),
        },
    );
    vdom.rebuild_in_place();
    let sections = handle
        .borrow_mut()
        .take()
        .expect("the root handed the stores over");
    Fixture {
        vdom,
        sections,
        runs,
    }
}

/// Contract (review of task 4.1): the `uiResetEpoch` effect settles. The
/// first fold only seeds the store, and a new epoch — the core's Reset UI
/// State — folds again; neither the seed's write nor a reset's write may
/// re-queue the effect that read it, at mount or after a section change.
#[test]
fn the_ui_reset_effect_settles() {
    let mut fixture = built();
    assert!(fixture.settles(), "the effect did not settle at mount");
    fixture.set_panel(GuiPanelToggles {
        collapsed: false,
        queue_folded: false,
        ui_reset_epoch: 1,
        user_play_epoch: 0,
        config: mbv_config::PanelConfig::default(),
    });
    assert!(fixture.settles(), "the effect did not settle after a reset");
}

/// The props of the header-press harness.
#[derive(Clone)]
struct PressProps {
    pin: PinState,
    view: MiniView,
    press: HeaderPress,
    result: Rc<RefCell<Option<(PinState, MiniView)>>>,
}

/// One header press in a Mini window: reports the resulting pin and Mini view.
fn press_app(props: PressProps) -> Element {
    let PressProps {
        pin,
        view,
        press,
        result,
    } = props;
    let mut pin_signal = use_signal(move || pin);
    let mut view_signal = use_signal(move || view);
    use_hook(move || {
        destination_pressed(
            GuiArrangement::Mini,
            &mut pin_signal,
            &mut view_signal,
            press,
            None,
            false,
            false,
        );
        result
            .borrow_mut()
            .replace((pin_signal.cloned(), view_signal.cloned()));
    });
    rsx! {
        div { "press-harness" }
    }
}

/// Run one header press in a Mini window and return the resulting state.
fn mini_press(pin: PinState, view: MiniView, press: HeaderPress) -> (PinState, MiniView) {
    let result = Rc::new(RefCell::new(None));
    let mut vdom = VirtualDom::new_with_props(
        press_app,
        PressProps {
            pin,
            view,
            press,
            result: Rc::clone(&result),
        },
    );
    vdom.rebuild_in_place();
    result.borrow_mut().take().expect("the press harness ran")
}

/// Contract (user request 2026-12-19, design D3 of `gui-pinned-mini-browse`):
/// the Queue press — the navigation rail's Queue section since
/// `add-miniview-navigation-rail` row 4.5 — selects the Queue view in an
/// unpinned Mini window, and the Queue view on the Queue pick in a pinned one.
#[test]
fn the_queue_row_selects_the_queue_view() {
    let (pin, view) = mini_press(PinState::Unpinned, MiniView::Library, HeaderPress::Queue);
    assert_eq!(pin, PinState::Unpinned);
    assert_eq!(view, MiniView::Queue);

    let (pin, _view) = mini_press(
        PinState::Pinned {
            view: PinnedView::Full,
            pick: MiniView::Library,
        },
        MiniView::Library,
        HeaderPress::Queue,
    );
    assert_eq!(
        pin,
        PinState::Pinned {
            view: PinnedView::Queue,
            pick: MiniView::Queue,
        }
    );
}

/// The event's kind, for the drain tests' order assertions.
fn event_kind(event: &WindowEvent) -> &'static str {
    match event {
        WindowEvent::Batch(_) => "batch",
        WindowEvent::Quit => "quit",
        WindowEvent::Art(_) => "art",
        WindowEvent::Timer(_) => "timer",
        WindowEvent::Viewport => "viewport",
        WindowEvent::FocusLost { .. } => "focus_lost",
        WindowEvent::PinCommitted { .. } => "pin_committed",
        WindowEvent::PanelVisibility { .. } => "panel_visibility",
        WindowEvent::TogglePinnedWindow => "toggle_pinned_window",
        WindowEvent::SetPinnedWindow { .. } => "set_pinned_window",
        WindowEvent::WindowVideoCoreRequest(_) => "window_video_core_request",
        WindowEvent::StopVideoRoute => "stop_video_route",
        WindowEvent::FocusWindow { .. } => "focus_window",
    }
}

/// Contract (the coalescing drain): every event already queued behind the
/// awaited one dispatches in the same drain call, in send order. Two
/// landing batches that queue together apply in one poll, so Dioxus renders
/// them once and the intermediate painted state between them never reaches
/// the DOM.
#[test]
fn drain_queued_dispatches_every_queued_event_in_one_call() {
    let (tx, mut rx) = unbounded::<WindowEvent>();
    let batch = GuiSectionBatch::default();
    tx.unbounded_send(WindowEvent::Batch(Box::new(batch)))
        .unwrap();
    tx.unbounded_send(WindowEvent::Quit).unwrap();
    let mut dispatched = Vec::new();
    let ended = drain_queued(&mut rx, &mut |event| dispatched.push(event_kind(&event)));
    assert!(
        !ended,
        "an open channel with a drained queue keeps the drain"
    );
    assert_eq!(
        dispatched,
        ["batch", "quit"],
        "the queued events dispatch in order, in one call"
    );
}

/// Contract (the coalescing drain): a closed-and-drained channel ends the
/// drain, and the last queued event still dispatches before the end.
#[test]
fn drain_queued_ends_on_a_closed_and_drained_channel() {
    let (tx, mut rx) = unbounded::<WindowEvent>();
    tx.unbounded_send(WindowEvent::Quit).unwrap();
    drop(tx);
    let mut dispatched = Vec::new();
    let ended = drain_queued(&mut rx, &mut |event| dispatched.push(event_kind(&event)));
    assert!(ended, "a closed and drained channel ends the drain");
    assert_eq!(
        dispatched,
        ["quit"],
        "the last queued event still dispatches"
    );
}
