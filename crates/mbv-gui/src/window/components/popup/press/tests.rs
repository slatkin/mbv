//! Headless tests of the popup card's inside press (`gui-component-architecture`
//! design D1, D8): a card that closes on an outside press takes the press at
//! itself, so the surface that owns the close never reads a press on the card as
//! an outside one, and runs the consumer's own inside act. The card's look and
//! its anchor's placement are the stylesheet's and the anchor's work, so no test
//! checks them here. No test opens a window, sleeps, or reaches the core.

use std::cell::Cell;
use std::rc::Rc;

use dioxus_native::prelude::dioxus_html::geometry::{
    ClientPoint, ElementPoint, PagePoint, ScreenPoint,
};
use dioxus_native::prelude::dioxus_html::input_data::{
    MouseButton, MouseButtonSet, decode_mouse_button_set,
};
use dioxus_native::prelude::*;

use super::inside_press;

/// A press's data: the card's decision reads no value of it, so every one
/// stands at its zero and the press names the primary button, as a mouse press
/// does.
struct Press;

impl InteractionLocation for Press {
    fn client_coordinates(&self) -> ClientPoint {
        ClientPoint::new(0.0, 0.0)
    }

    fn screen_coordinates(&self) -> ScreenPoint {
        ScreenPoint::new(0.0, 0.0)
    }

    fn page_coordinates(&self) -> PagePoint {
        PagePoint::new(0.0, 0.0)
    }
}

impl InteractionElementOffset for Press {
    fn element_coordinates(&self) -> ElementPoint {
        ElementPoint::new(0.0, 0.0)
    }
}

impl ModifiersInteraction for Press {
    fn modifiers(&self) -> Modifiers {
        Modifiers::default()
    }
}

impl PointerInteraction for Press {
    fn trigger_button(&self) -> Option<MouseButton> {
        Some(MouseButton::Primary)
    }

    fn held_buttons(&self) -> MouseButtonSet {
        decode_mouse_button_set(0)
    }
}

impl HasPointerData for Press {
    fn pointer_id(&self) -> i32 {
        0
    }

    fn width(&self) -> f64 {
        0.0
    }

    fn height(&self) -> f64 {
        0.0
    }

    fn pressure(&self) -> f32 {
        0.0
    }

    fn tangential_pressure(&self) -> f32 {
        0.0
    }

    fn tilt_x(&self) -> i32 {
        0
    }

    fn tilt_y(&self) -> i32 {
        0
    }

    fn twist(&self) -> i32 {
        0
    }

    fn pointer_type(&self) -> String {
        "mouse".to_owned()
    }

    fn is_primary(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// A press that still propagates, as the DOM hands one to the card.
fn press() -> PointerEvent {
    PointerEvent::new(Rc::new(PointerData::new(Press)), true)
}

/// Contract (design D8): the card takes the press at itself, so the surface that
/// closes on an outside press never reads a press on the card as an outside one.
#[test]
fn a_press_inside_the_card_stops_at_it() {
    let event = press();

    inside_press(&event, None);

    assert!(
        !event.propagates(),
        "a press inside the card bubbled to the surface that closes on an outside press"
    );
}

/// Contract (design D1, D8): the card runs its consumer's own inside act.
#[test]
fn a_press_inside_the_card_runs_the_consumer_act() {
    let reached = Rc::new(Cell::new(false));
    let mut vdom = VirtualDom::new_with_props(
        |reached: Rc<Cell<bool>>| {
            let act = Callback::new(move |()| reached.set(true));
            inside_press(&press(), Some(act));
            rsx! {}
        },
        Rc::clone(&reached),
    );

    vdom.rebuild_in_place();

    assert!(reached.get(), "the card took the press and ran no act");
}
