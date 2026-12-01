//! The mounted pinned edge handle (`gui-pin-window` design D8, task 6.2): a Queue
//! drag runs through real Blitz pointer events on a headless document, and the
//! width the release saves is the last one the host accepted. No window opens,
//! nothing sleeps, and no core is reached.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::{GuiPanelWidths, PanelConfig, PanelSide};

use super::{Call, RecordingHost};
use crate::bridge::frame::GuiPanelToggles;
use crate::bridge::layout::LayoutSize;
use crate::window::input::f32_from_f64;
use crate::window::pin::edge_handle::PinEdgeHandle;
use crate::window::pin::host::PinAvailability;
use crate::window::pin::state::PinnedView;
use crate::window::resize::PanelWidthsStore;
use crate::window::sections::Sections;
use crate::window::test_fixture::{PointerKind, pointer, poll_until_idle};

/// The width of the container the handle sits in: the 400 px window.
const WINDOW_WIDTH: f32 = 400.0;

/// The handles the root hands the test: the host the handle sets the size on,
/// and the width store the release saves through.
#[derive(Clone)]
struct FixtureProps {
    host: RecordingHost,
    store: Rc<RefCell<Option<PanelWidthsStore>>>,
}

/// The root: a left-docked Queue-view handle over a 400 px container, with the
/// host and the width store the test reads.
fn edge_app(props: FixtureProps) -> Element {
    let FixtureProps { host, store } = props;
    let availability = use_hook(|| Rc::new(PinAvailability::Available(Box::new(host))));
    provide_context(availability);
    let sections = use_hook(|| {
        let mut sections = Sections::new();
        sections.panel.set(GuiPanelToggles {
            collapsed: false,
            queue_folded: false,
            ui_reset_epoch: 0,
            user_play_epoch: 0,
            config: PanelConfig {
                side: PanelSide::Left,
                ..PanelConfig::default()
            },
        });
        sections
    });
    provide_context(sections);
    let widths = use_hook(|| PanelWidthsStore::new(GuiPanelWidths::default(), Arc::new(|_| {})));
    provide_context(widths.clone());
    store.borrow_mut().replace(widths);
    let container = use_signal(|| LayoutSize {
        width: WINDOW_WIDTH,
        height: 300.0,
    });
    rsx! {
        div {
            style: "position: relative; width: {WINDOW_WIDTH}px; height: 300px;",
            PinEdgeHandle { view: PinnedView::Queue, container }
        }
    }
}

/// One mounted handle the test drives through Blitz pointer events.
struct Fixture {
    doc: DioxusDocument,
    store: PanelWidthsStore,
}

impl Fixture {
    fn poll_until_idle(&mut self) {
        poll_until_idle(&mut self.doc);
    }

    /// The handle band's centre, in the window's logical pixels.
    fn centre(&self) -> (f32, f32) {
        let node = self
            .doc
            .inner()
            .query_selector("[data-divider=\"pin-edge\"]")
            .expect("the selector is valid")
            .expect("the handle is painted");
        let rect = self
            .doc
            .inner()
            .get_client_bounding_rect(node)
            .expect("the handle is laid out");
        (
            f32_from_f64(rect.x + rect.width / 2.0),
            f32_from_f64(rect.y + rect.height / 2.0),
        )
    }

    /// Dispatch one Blitz pointer event at `x`/`y`.
    fn pointer(&mut self, kind: PointerKind, x: f32, y: f32) {
        self.doc
            .handle_ui_event(pointer(kind, x, y, kind.buttons()));
    }

    /// The Queue width the release saved.
    fn saved_queue_width(&self) -> Option<f32> {
        self.store.dragged().queue
    }
}

/// One mounted handle on the fixture's container, over a host the test keeps a
/// handle to.
fn built(host: RecordingHost) -> Fixture {
    let store = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            edge_app,
            FixtureProps {
                host,
                store: Rc::clone(&store),
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(1280, 400, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.inner.borrow_mut().resolve(0.0);
    let store = store
        .borrow()
        .clone()
        .expect("the root handed the width store over");
    let mut fixture = Fixture { doc, store };
    fixture.poll_until_idle();
    fixture.doc.inner.borrow_mut().resolve(0.0);
    fixture.poll_until_idle();
    fixture
}

/// The widths the host received through `set_size`, in order.
fn set_size_px(host: &RecordingHost) -> Vec<u32> {
    host.calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::SetSize { px, .. } => Some(px),
            _ => None,
        })
        .collect()
}

/// Contract (task 6.2, gui-pin-window design D8): a Queue-view drag from 400 px
/// in a 400 px window sends each accepted width to the host, and a refused
/// 500 px target is never saved. The release saves 450 px, the last width the
/// host accepted.
#[test]
fn a_refused_drag_target_is_not_saved_and_the_last_accepted_width_is() {
    let host = RecordingHost::default();
    let mut fixture = built(host.clone());
    let (x, y) = fixture.centre();
    fixture.pointer(PointerKind::Down, x, y);
    fixture.poll_until_idle();
    fixture.pointer(PointerKind::Move, x + 50.0, y);
    fixture.poll_until_idle();
    host.refuse_next("the output has no room");
    fixture.pointer(PointerKind::Move, x + 100.0, y);
    fixture.poll_until_idle();
    fixture.pointer(PointerKind::Up, x + 100.0, y);
    fixture.poll_until_idle();

    assert_eq!(fixture.saved_queue_width(), Some(450.0));
    assert_eq!(set_size_px(&host), [450, 500]);
}

/// Contract (gui-pin-window design D8): a drag move whose clamped, rounded
/// width equals the last accepted width sends no `set_size`, so a move that
/// changes no pixel costs no host round-trip.
#[test]
fn a_move_that_clamps_to_the_last_accepted_width_sends_no_set_size() {
    let host = RecordingHost::default();
    let mut fixture = built(host.clone());
    let (x, y) = fixture.centre();
    fixture.pointer(PointerKind::Down, x, y);
    fixture.poll_until_idle();
    fixture.pointer(PointerKind::Move, x + 50.0, y);
    fixture.poll_until_idle();
    fixture.pointer(PointerKind::Move, x + 50.0, y);
    fixture.poll_until_idle();
    fixture.pointer(PointerKind::Up, x + 50.0, y);
    fixture.poll_until_idle();

    assert_eq!(fixture.saved_queue_width(), Some(450.0));
    assert_eq!(set_size_px(&host), [450]);
}
