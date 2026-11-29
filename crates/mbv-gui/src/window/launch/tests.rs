//! Tests of the launch copy (D5): the root focus restore (D8) and the pointer
//! target (`gui-pointer-target-interaction` D1). No test opens a window, sleeps,
//! or reaches the core.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use blitz_dom::Document as _;
use blitz_dom::LocalName;
use blitz_traits::events::{
    BlitzPointerEvent, BlitzPointerId, MouseEventButton, MouseEventButtons, Point, PointerCoords,
    PointerDetails, UiEvent,
};
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use crate::bridge::frame::list::GuiListId;
use crate::window::app::ROOT_ELEMENT_ID;
use crate::window::input::f32_from_f64;
use crate::window::pointer_target::{PointerList, PointerTarget, PointerTargetStore, PointerZone};

use super::{focus_within, restore_root_focus};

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

/// The pointer event the shell builds for `x`/`y` in client coordinates, with
/// the button `buttons` says is held.
fn pointer(kind: BlitzPointerKind, x: f32, y: f32, buttons: MouseEventButtons) -> UiEvent {
    let coords = PointerCoords {
        page_x: x,
        page_y: y,
        screen_x: x,
        screen_y: y,
        client_x: x,
        client_y: y,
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
        BlitzPointerKind::Move => UiEvent::PointerMove(event),
        BlitzPointerKind::Down => UiEvent::PointerDown(event),
        BlitzPointerKind::Up => UiEvent::PointerUp(event),
    }
}

/// The pointer kind one step of a press-and-release carries.
#[derive(Clone, Copy)]
enum BlitzPointerKind {
    Move,
    Down,
    Up,
}

/// One press and release on `node`, as the shell delivers a click.
fn click(doc: &mut DioxusDocument, node: blitz_dom::NodeId) {
    let rect = doc
        .inner()
        .get_client_bounding_rect(node)
        .expect("the node is laid out");
    let x = f32_from_f64(rect.x + rect.width / 2.0);
    let y = f32_from_f64(rect.y + rect.height / 2.0);
    doc.handle_ui_event(pointer(
        BlitzPointerKind::Move,
        x,
        y,
        MouseEventButtons::None,
    ));
    doc.handle_ui_event(pointer(
        BlitzPointerKind::Down,
        x,
        y,
        MouseEventButtons::Primary,
    ));
    doc.handle_ui_event(pointer(BlitzPointerKind::Up, x, y, MouseEventButtons::None));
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

/// Poll the document until its pending renders and effects have landed (a
/// fixed poll count with a tripwire: never an unbounded wait).
fn poll_until_idle(doc: &mut DioxusDocument) {
    for _ in 0..8 {
        if !doc.poll(None) {
            return;
        }
    }
    panic!("document did not become idle");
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
