//! Tests of the launch copy (D5): the root focus restore (D8) and the pointer
//! target (`gui-pointer-target-interaction` D1). No test opens a window, sleeps,
//! or reaches the core.

use std::cell::Cell;
use std::rc::Rc;

use blitz_dom::Document as _;
use blitz_dom::LocalName;
use blitz_traits::events::MouseEventButtons;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::winit::dpi::{LogicalSize, Size};
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::{GuiPanelWidths, PanelConfig};
use rstest::rstest;

use crate::bridge::frame::list::GuiListId;
use crate::window::app::ROOT_ELEMENT_ID;
use crate::window::channel::WindowEvent;
use crate::window::input::f32_from_f64;
use crate::window::pin::host::{
    Edge, Gutters, PanelError, PanelHost, PanelOptions, PinAvailability, Reserve,
};
use crate::window::pin::start::PinStart;
use crate::window::pointer_target::{PointerList, PointerTarget, PointerTargetStore, PointerZone};
use crate::window::test_fixture::{PointerKind, pointer, poll_until_idle};
use crate::window::tooltip::DismissKind;

use super::document::{focus_within, restore_root_focus};
use super::shell_events::{PointerHold, Showing, TooltipEventKind, tooltip_step};
use super::{RedockGuard, focus_lost, redock_attributes, startup_attributes};

/// The window's root, as `window::app` paints it: the element that carries the
/// window's one `keydown` handler, with a queue row as a `button` beside a text
/// field.
fn root_app() -> Element {
    let mut blurred = use_signal(|| false);
    rsx! {
        main {
            id: "{ROOT_ELEMENT_ID}",
            tabindex: 0,
            "data-blurred": blurred().then_some(""),
            onblur: move |_| blurred.set(true),
            onkeydown: move |_| {},
            input { "data-field": "", r#type: "text" }
            button { "type": "button", "data-row": "", "row" }
        }
    }
}

/// The root fixture, built and resolved, with the root element's node id.
/// Nothing focused yet.
fn root_document() -> (DioxusDocument, blitz_dom::NodeId) {
    let mut doc = DioxusDocument::new(
        VirtualDom::new(root_app),
        DocumentConfig {
            viewport: Some(Viewport::new(400, 300, 1.0, ColorScheme::Light)),
            ua_stylesheets: vec![blitz_dom::UserAgentStylesheet::default_sheet()],
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.inner.borrow_mut().resolve(0.0);
    let root = doc
        .inner()
        .get_element_by_id(ROOT_ELEMENT_ID)
        .expect("the root element carries the id");
    (doc, root)
}

/// A node the selector names, in the root fixture.
fn node_of(doc: &DioxusDocument, selector: &str) -> blitz_dom::NodeId {
    doc.inner()
        .query_selector(selector)
        .expect("the selector is valid")
        .unwrap_or_else(|| panic!("the fixture paints {selector}"))
}

/// One press and release on `node`, as the shell delivers a click.
fn click(doc: &mut DioxusDocument, node: blitz_dom::NodeId) {
    let rect = doc
        .inner()
        .get_client_bounding_rect(node)
        .expect("the node is laid out");
    let x = f32_from_f64(rect.x + rect.width / 2.0);
    let y = f32_from_f64(rect.y + rect.height / 2.0);
    doc.handle_ui_event(pointer(PointerKind::Move, x, y, MouseEventButtons::None));
    doc.handle_ui_event(pointer(PointerKind::Down, x, y, MouseEventButtons::Primary));
    doc.handle_ui_event(pointer(PointerKind::Up, x, y, MouseEventButtons::None));
}

/// Contract (D8): a click on a queue row does not cost the window its
/// keyboard. Blitz clears the document's DOM focus on a click that matches no
/// text input, checkbox, radio, summary, label or link (`handle_click`'s
/// `if !matched { clear_focus() }`), and a row is a plain `button`; the shell
/// then delivers a keydown to the document's `<html>` element, which carries no
/// Dioxus id, so no key reaches the window's handler — every key in the window
/// went dead after the first click on a row (live run of PR 1003). The launch
/// copy gives the root the focus back, so the next keydown reaches it.
#[test]
fn a_click_that_blitz_clears_the_focus_of_leaves_the_window_root_focused() {
    let (mut doc, root) = root_document();
    doc.inner.borrow_mut().set_focus_to(root);
    let row = node_of(&doc, "[data-row]");

    click(&mut doc, row);

    assert!(
        !focus_within(&doc.inner(), root),
        "a row click leaves the DOM focus outside the window's root, where no keydown reaches it"
    );
    restore_root_focus(&mut doc.inner.borrow_mut());
    assert_eq!(
        doc.inner().get_focussed_node_id(),
        Some(root),
        "the root takes the keyboard back"
    );
}

/// Regression (2026-11-19, a double-click on a Queue row did nothing): a click
/// on a row blurs the window root, so the root's `blur` is not the window
/// losing the pointer. The root forwarded its blur as a `cancel`, which clears
/// the core's double-click pair, so no second press ever paired with the first
/// and the press log never held a `double-click`. The root must not forward a
/// blur; this pins the premise that makes the forward wrong.
#[test]
fn a_row_click_blurs_the_window_root() {
    let (mut doc, root) = root_document();
    doc.inner.borrow_mut().set_focus_to(root);
    let row = node_of(&doc, "[data-row]");

    click(&mut doc, row);
    doc.poll(None);

    assert!(
        doc.inner()
            .get_node(root)
            .and_then(|node| node.attr(LocalName::from("data-blurred")))
            .is_some(),
        "the row click blurred the root, so a root `onblur` fires on every press"
    );
}

/// Contract (D8): the restore fills an empty focus only. A text input that took
/// the focus keeps it, so an open field still types.
#[test]
fn the_restore_keeps_the_focus_a_text_input_took() {
    let (doc, _root) = root_document();
    let field = node_of(&doc, "[data-field]");
    doc.inner.borrow_mut().set_focus_to(field);

    restore_root_focus(&mut doc.inner.borrow_mut());

    assert_eq!(
        doc.inner().get_focussed_node_id(),
        Some(field),
        "the field keeps the keyboard"
    );
}

/// Contract (`gui-pin-window` design D5, step 3): a pinned re-dock has no
/// minimum surface size, so the 72 px rail fits, and it sets no size of its own;
/// an unpinned re-dock has the window's minimum and the logical size it had
/// before the pin. A window born pinned has no such size, so its unpinned
/// re-dock sets none and keeps the minimum.
#[rstest]
#[case::pinned(true, Some(LogicalSize::new(960.0, 640.0)), None, None)]
#[case::unpinned(
    false,
    Some(LogicalSize::new(960.0, 640.0)),
    Some(Size::from(LogicalSize::new(400.0, 200.0))),
    Some(Size::from(LogicalSize::new(960.0, 640.0)))
)]
#[case::unpinned_without_a_remembered_size(
    false,
    None,
    Some(Size::from(LogicalSize::new(400.0, 200.0))),
    None
)]
fn redock_attributes_size_the_window_by_its_pin_state(
    #[case] pinned: bool,
    #[case] restore_size: Option<LogicalSize<f64>>,
    #[case] minimum: Option<Size>,
    #[case] restored: Option<Size>,
) {
    let attributes = redock_attributes(pinned, restore_size);

    assert_eq!(attributes.min_surface_size, minimum);
    assert_eq!(attributes.surface_size, restored);
}

/// Contract (`gui-pin-window` design D5): a focus loss while the re-dock guard
/// is armed reports as guarded, so the root can tell the change the re-dock caused.
#[test]
fn a_focus_loss_while_the_redock_guard_is_armed_reports_as_guarded() {
    let mut guard = RedockGuard::default();
    guard.arm();

    assert!(matches!(
        focus_lost(guard),
        WindowEvent::FocusLost { guarded: true }
    ));
}

/// A saved pinned start, with the default `[panel]` and widths.
fn pinned_start() -> PinStart {
    PinStart::new(PanelConfig::default(), GuiPanelWidths::default(), true)
}

/// A panel host that accepts every call, so a requested startup pin is accepted.
struct AcceptingHost;

impl PanelHost for AcceptingHost {
    fn open_panel(&self, _options: &PanelOptions) -> Result<(), PanelError> {
        Ok(())
    }

    fn toggle(&self) -> Result<(), PanelError> {
        Ok(())
    }

    fn release_panel(&self) -> Result<(), PanelError> {
        Ok(())
    }

    fn set_size(
        &self,
        _px: u32,
        _reserve: Reserve,
        _tween_ms: Option<u32>,
    ) -> Result<(), PanelError> {
        Ok(())
    }

    fn set_edge(&self, _edge: Edge) -> Result<(), PanelError> {
        Ok(())
    }

    fn set_gutters(&self, _gutters: Gutters) -> Result<(), PanelError> {
        Ok(())
    }

    fn set_reserve(&self, _reserve: Reserve) -> Result<(), PanelError> {
        Ok(())
    }

    fn output_size(&self) -> Option<(u32, u32)> {
        None
    }
}

/// Contract (`gui-pin-window` design D10): a saved pin the panel host cannot
/// take opens a normal first window, and the start stays unaccepted.
#[test]
fn a_saved_pin_without_a_host_opens_a_normal_first_window() {
    let start = pinned_start();

    let attributes = startup_attributes(&start, &PinAvailability::Unavailable);

    assert!(attributes.min_surface_size.is_some());
    assert!(!start.accepted());
}

/// Contract (`gui-pin-window` design D10): a saved pin the panel host accepts
/// opens the first window with no minimum surface size, and marks the start
/// accepted.
#[test]
fn a_saved_pin_the_host_accepts_opens_the_first_window_pinned() {
    let start = pinned_start();
    let host = PinAvailability::Available(Box::new(AcceptingHost));

    let attributes = startup_attributes(&start, &host);

    assert!(attributes.min_surface_size.is_none());
    assert!(start.accepted());
}

/// The store test's props: the handle the root provides its signal through,
/// and the render count that witnesses each signal write.
#[derive(Clone)]
struct StoreProps {
    store: PointerTargetStore,
    renders: Rc<Cell<usize>>,
}

/// The root: it provides its pointer-target signal through the store, as the
/// app root does, and counts its renders — a render follows each signal write,
/// an equal value included, so the count is the write witness.
fn store_app(props: StoreProps) -> Element {
    let store = props.store;
    let target = use_signal(PointerTarget::default);
    provide_context(target);
    use_hook(move || store.provide(target));
    props.renders.set(props.renders.get() + 1);
    let zone = target.cloned().zone.map_or("none", PointerZone::token);
    rsx! {
        div { "data-zone": "{zone}" }
    }
}

/// The document the store test writes into, built and idle.
fn store_document(store: PointerTargetStore, renders: Rc<Cell<usize>>) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(store_app, StoreProps { store, renders }),
        DocumentConfig {
            viewport: Some(Viewport::new(400, 300, 1.0, ColorScheme::Light)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// Contract (`gui-pointer-target-interaction` 3.2): the launch copy writes the
/// pointer target from the vdom's runtime when it changed, and writes nothing
/// when it did not — a signal write marks its subscribers, an equal value
/// included, so an unchanged hover must cost no render.
#[test]
fn a_pointer_target_writes_only_when_it_changes() {
    let store = PointerTargetStore::new();
    let renders = Rc::new(Cell::new(0));
    let mut doc = store_document(store.clone(), Rc::clone(&renders));
    let settled = renders.get();

    let target = PointerTarget {
        zone: Some(PointerZone::Library),
        list: Some(PointerList::Neutral(GuiListId::new("music-1"))),
        row: Some("artist-1".to_owned()),
        carousel: None,
    };
    store.set(&doc.vdom, target.clone());
    poll_until_idle(&mut doc);
    assert_eq!(renders.get(), settled + 1, "a changed target writes once");

    store.set(&doc.vdom, target);
    poll_until_idle(&mut doc);
    assert_eq!(
        renders.get(),
        settled + 1,
        "an unchanged target writes nothing"
    );
}

/// Contract (design D2 of `gui-tooltips`, PR 1142 review): a hover read that
/// arrives while the primary button is held would arm a tooltip during a drag
/// that captures no pointer — a scrollbar thumb, a text selection — so the hold
/// stops the read and outlasts the event.
#[test]
fn a_held_primary_button_reads_no_hover() {
    let step = tooltip_step(TooltipEventKind::Other, PointerHold::Held, Showing::Hidden);
    assert!(
        !step.read_hover,
        "an event during a held drag still read the hover"
    );
    assert_eq!(step.hold, PointerHold::Held, "the hold did not outlast it");
}

/// Contract (design D2, PR 1142 review): the hold stops a reveal, not a tooltip
/// the pointer is already reading, so a drag keeps the visible tooltip and the
/// item leaving the pointer still hides it.
#[test]
fn a_held_primary_button_reads_the_hover_of_a_visible_tooltip() {
    let step = tooltip_step(TooltipEventKind::Other, PointerHold::Held, Showing::Shown);
    assert!(
        step.read_hover,
        "the hold froze a visible tooltip for the rest of the drag"
    );
}

/// Contract (design D2): the release reads the hover again, so a tooltip appears
/// after a drag ends.
#[test]
fn the_primary_release_reads_the_hover_again() {
    let step = tooltip_step(
        TooltipEventKind::PrimaryRelease,
        PointerHold::Held,
        Showing::Hidden,
    );
    assert!(
        step.read_hover,
        "the release left the window reading no hover"
    );
    assert_eq!(step.hold, PointerHold::Released);
}

/// Contract (design D2, PR 1142 review): the primary press dismisses a pending
/// reveal and holds the button, so a press a control swallows still cancels the
/// tooltip that had not shown yet.
#[test]
fn the_primary_press_holds_the_button_and_dismisses() {
    let step = tooltip_step(
        TooltipEventKind::PrimaryPress,
        PointerHold::Released,
        Showing::Hidden,
    );
    assert_eq!(step.dismiss, Some(DismissKind::Interaction));
    assert_eq!(step.hold, PointerHold::Held);
    assert!(!step.read_hover, "the press kept reading the hover");
}

/// Contract (design D2, "Clicking an icon leaves its tooltip standing",
/// regression of the `gui-tooltips` user test): a press reads the hover while a
/// tooltip is painted, which is what keeps the bubble up and lets the label the
/// press changes — Play becoming Pause — update in place.
#[test]
fn a_press_reads_the_hover_of_a_visible_tooltip() {
    let step = tooltip_step(
        TooltipEventKind::PrimaryPress,
        PointerHold::Released,
        Showing::Shown,
    );
    assert!(step.read_hover, "the press left a visible tooltip unread");
    assert_eq!(step.dismiss, Some(DismissKind::Interaction));
}

/// Contract (design D2, "The wheel leaves a visible tooltip standing"): the
/// wheel asks for [`DismissKind::Scroll`], which cancels a pending reveal without
/// suppressing anything and leaves a painted tooltip to the pointer, so a list
/// scrolling under a still pointer keeps the label unless the item moves out from
/// under the pointer.
#[rstest]
#[case::pending(Showing::Hidden, false)]
#[case::visible(Showing::Shown, true)]
fn the_wheel_reads_the_hover_of_a_visible_tooltip(#[case] showing: Showing, #[case] reads: bool) {
    let step = tooltip_step(TooltipEventKind::Wheel, PointerHold::Released, showing);
    assert_eq!(step.dismiss, Some(DismissKind::Scroll));
    assert_eq!(step.read_hover, reads);
}

/// Contract (design D2): a lost release — a focus loss, the pointer leaving the
/// window — drops the hold, so a window that never saw the release keeps reading
/// its hover.
#[test]
fn a_lost_release_drops_the_hold() {
    let focus_lost = tooltip_step(
        TooltipEventKind::FocusLost,
        PointerHold::Held,
        Showing::Hidden,
    );
    assert_eq!(
        focus_lost.hold,
        PointerHold::Released,
        "a focus loss kept the hold"
    );

    let pointer_left = tooltip_step(
        TooltipEventKind::PointerLeft,
        PointerHold::Held,
        Showing::Hidden,
    );
    assert_eq!(
        pointer_left.hold,
        PointerHold::Released,
        "the pointer leaving kept the hold"
    );
}

/// Contract (design D2, "The pointer leaving the window hides the tooltip"):
/// the pointer leaving asks for [`DismissKind::Clear`] whatever is painted, and
/// reads nothing back, because Blitz cleared the hovered node with the pointer.
#[test]
fn the_pointer_leaving_clears_the_tooltip() {
    let step = tooltip_step(
        TooltipEventKind::PointerLeft,
        PointerHold::Released,
        Showing::Shown,
    );
    assert_eq!(step.dismiss, Some(DismissKind::Clear));
    assert!(!step.read_hover, "the read could re-arm the tooltip");
}
