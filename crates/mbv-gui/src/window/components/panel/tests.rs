//! Headless tests of PANEL BASE's functional decisions (`gui-component-architecture`
//! design D1, D9, D10): the no-collapse rule, which keeps the `z` toggle off
//! while the Library panel does not show beside the queue, and the divider drag,
//! whose capture carries its moves and its release wherever the pointer goes.
//! The state the measurement and the toggles pick is `window/panel/tests.rs`;
//! each state's region order, the rail's and the strip's own content, and every
//! hover look are shape, so no test checks them here. The drag test dispatches
//! real Blitz pointer events, so no test opens a window, sleeps, or reaches the
//! core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_traits::events::{
    BlitzPointerEvent, BlitzPointerId, MouseEventButton, MouseEventButtons, Point, PointerCoords,
    PointerDetails, UiEvent,
};
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;

use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::GuiPanelWidths;

use super::{DividerName, DividerSide, PanelDivider, painted_toggles};
use crate::bridge::frame::GuiPanelToggles;
use crate::bridge::layout::LayoutSize;
use crate::window::input::f32_from_f64;
use crate::window::panel::{GuiPanelState, panel_state};
use crate::window::resize::PanelWidthsStore;

/// A container tall enough for the expanded artboard, so the size picks no
/// state and only the toggles do.
const TALL: LayoutSize = LayoutSize {
    width: 640.0,
    height: 900.0,
};

/// The sized column's width when the drag starts, in pixels: the Queue panel's
/// default, so the clamp's ends sit one drag distance apart.
const START_WIDTH: f32 = 400.0;

/// The container the divider's drag resizes inside: wide enough that the clamp
/// lets the width follow the pointer to both of its ends.
const CONTAINER_WIDTH: f32 = 1200.0;

/// The pointer x outside the window the drag leaves through, in pixels.
const OUTSIDE_X: f32 = -1000.0;

/// The toggles a test hands the rule: the collapse on, the fold as asked.
fn collapsed(queue_folded: bool) -> GuiPanelToggles {
    GuiPanelToggles {
        collapsed: true,
        queue_folded,
        ui_reset_epoch: 0,
    }
}

/// The root of the drag fixture: the divider over a container of the fixture's
/// width, wired to the width store as the Queue column's divider is
/// (`render::queue_divider`), whose callback clamps and saves every step.
fn divider_app(props: FixtureProps) -> Element {
    let FixtureProps { side, handle } = props;
    let store = use_hook(|| PanelWidthsStore::new(GuiPanelWidths::default(), Arc::new(|_| {})));
    handle.borrow_mut().replace(store.clone());
    let mut drag_widths = store.clone();
    rsx! {
        div {
            style: "display: flex; flex-direction: row; width: {CONTAINER_WIDTH}px; height: 300px;",
            PanelDivider {
                side: side,
                name: DividerName::Queue,
                width: START_WIDTH,
                on_drag: move |width| {
                    drag_widths.drag_queue_width(width, CONTAINER_WIDTH);
                },
                on_reset: move |()| {},
            }
        }
    }
}

/// The handles the root hands the test.
#[derive(Clone)]
struct FixtureProps {
    /// The side the sized column sits on.
    side: DividerSide,
    /// The width store the divider's drag saves through.
    handle: Rc<RefCell<Option<PanelWidthsStore>>>,
}

/// One mounted divider the test drives through Blitz pointer events.
struct Fixture {
    doc: DioxusDocument,
    store: PanelWidthsStore,
}

impl Fixture {
    fn poll_until_idle(&mut self) {
        for _ in 0..8 {
            if !self.doc.poll(None) {
                return;
            }
        }
        panic!("document did not become idle");
    }

    /// The divider band's centre, in the window's logical pixels.
    fn centre(&self) -> (f32, f32) {
        let node = self
            .doc
            .inner()
            .query_selector("[data-divider=\"queue\"]")
            .expect("the selector is valid")
            .expect("the band is painted");
        let rect = self
            .doc
            .inner()
            .get_client_bounding_rect(node)
            .expect("the band is laid out");
        (
            f32_from_f64(rect.x + rect.width / 2.0),
            f32_from_f64(rect.y + rect.height / 2.0),
        )
    }

    /// Dispatch one Blitz pointer event at `x`/`y`.
    fn pointer(&mut self, kind: PointerKind, x: f32, y: f32) {
        self.doc.handle_ui_event(pointer_event(kind, x, y));
    }

    /// The Queue column's saved width, as the drag's callback left it.
    fn saved_queue_width(&self) -> Option<f32> {
        self.store.dragged().queue
    }
}

/// The pointer kind one step of the drag carries.
#[derive(Clone, Copy)]
enum PointerKind {
    Move,
    Down,
    Up,
}

/// The pointer event the shell builds for `x`/`y`, with the button the kind
/// says is held.
fn pointer_event(kind: PointerKind, x: f32, y: f32) -> UiEvent {
    let coords = PointerCoords {
        page_x: x,
        page_y: y,
        screen_x: x,
        screen_y: y,
        client_x: x,
        client_y: y,
    };
    let buttons = match kind {
        PointerKind::Move | PointerKind::Up => MouseEventButtons::None,
        PointerKind::Down => MouseEventButtons::Primary,
    };
    let event = BlitzPointerEvent {
        id: BlitzPointerId::mouse(),
        is_primary: true,
        coords,
        button: MouseEventButton::Main,
        buttons,
        mods: Modifiers::default(),
        details: PointerDetails::default(),
        element: Point::default(),
        active_pointers: Arc::default(),
    };
    match kind {
        PointerKind::Move => UiEvent::PointerMove(event),
        PointerKind::Down => UiEvent::PointerDown(event),
        PointerKind::Up => UiEvent::PointerUp(event),
    }
}

/// One mounted divider on a container of the fixture's width.
fn built(side: DividerSide) -> Fixture {
    let handle = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            divider_app,
            FixtureProps {
                side,
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(1280, 400, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.inner.borrow_mut().resolve(0.0);
    let store = handle
        .borrow()
        .clone()
        .expect("the root handed the width store over");
    let mut fixture = Fixture { doc, store };
    fixture.poll_until_idle();
    fixture.doc.inner.borrow_mut().resolve(0.0);
    fixture.poll_until_idle();
    fixture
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

/// Contract (task 2.3, the spec's "A divider drag leaves the window"): the
/// divider captures the pointer on its press, so a drag that leaves the window
/// keeps reporting the sized column's width — the saved width is the callback's
/// clamp — and the release outside ends the drag.
#[rstest::rstest]
#[case::a_drag_left_narrows_the_queue_column_to_the_min(DividerSide::Left, 400.0)]
#[case::a_drag_right_widens_the_queue_column_to_the_max(DividerSide::Right, 720.0)]
fn a_divider_drag_leaves_the_window(#[case] side: DividerSide, #[case] expected: f32) {
    let mut fixture = built(side);
    let (x, y) = fixture.centre();
    fixture.pointer(PointerKind::Down, x, y);
    fixture.poll_until_idle();
    fixture.pointer(PointerKind::Move, OUTSIDE_X, y);
    fixture.poll_until_idle();
    fixture.pointer(PointerKind::Up, OUTSIDE_X, y);
    fixture.poll_until_idle();

    assert_eq!(fixture.saved_queue_width(), Some(expected));
}
