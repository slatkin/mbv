//! Headless tests of the icon button's own secondary press (`gui-tooltips`
//! design D1): the press stops at the control whether the control is enabled or
//! disabled, so the surface behind it resolves no context gesture of its own. An
//! enabled control runs the press it was given; a disabled control runs nothing
//! and still stops the press, which is why a call site passes its secondary press
//! even while the control is disabled. No test opens a window, sleeps, or reaches
//! the core.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc;

use dioxus_native::prelude::dioxus_html::geometry::{
    ClientPoint, ElementPoint, PagePoint, ScreenPoint,
};
use dioxus_native::prelude::dioxus_html::input_data::{
    MouseButton, MouseButtonSet, decode_mouse_button_set,
};
use dioxus_native::prelude::*;

use super::secondary_press;

/// A right-button press's data: the control's decision reads only the trigger
/// button, so every coordinate stands at its zero.
struct SecondaryPress;

impl InteractionLocation for SecondaryPress {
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

impl InteractionElementOffset for SecondaryPress {
    fn element_coordinates(&self) -> ElementPoint {
        ElementPoint::new(0.0, 0.0)
    }
}

impl ModifiersInteraction for SecondaryPress {
    fn modifiers(&self) -> Modifiers {
        Modifiers::default()
    }
}

impl PointerInteraction for SecondaryPress {
    fn trigger_button(&self) -> Option<MouseButton> {
        Some(MouseButton::Secondary)
    }

    fn held_buttons(&self) -> MouseButtonSet {
        decode_mouse_button_set(0)
    }
}

impl HasPointerData for SecondaryPress {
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

/// A right press that still propagates, as the DOM hands one to the control.
fn press() -> PointerEvent {
    PointerEvent::new(Rc::new(PointerData::new(SecondaryPress)), true)
}

/// What one secondary press left behind: whether it stopped at the control, and
/// whether the control ran its callback.
struct Answered {
    stopped: bool,
    ran: bool,
}

/// Offer `secondary_press` one right press, with the control's own callback
/// present or absent. The callbacks need a mounted scope, so the decision runs
/// inside one and sends its answer back.
fn answered(onsecondary: bool, disabled: bool) -> Answered {
    let (tx, rx) = mpsc::channel();
    let mut vdom = VirtualDom::new_with_props(
        |(onsecondary, disabled, tx): (bool, bool, mpsc::Sender<Answered>)| {
            let ran = Rc::new(Cell::new(false));
            let press_callback = onsecondary.then(|| {
                let ran = Rc::clone(&ran);
                Callback::new(move |()| ran.set(true))
            });
            let event = press();
            secondary_press(&event, press_callback, disabled);
            let _ = tx.send(Answered {
                stopped: !event.propagates(),
                ran: ran.get(),
            });
            rsx! {}
        },
        (onsecondary, disabled, tx),
    );
    vdom.rebuild_in_place();
    rx.try_recv().expect("the control answered its press")
}

/// Contract (design D1): a disabled control stops its own right press, so the
/// surface behind it resolves no context gesture of its own, and runs no
/// callback.
#[test]
fn a_disabled_control_stops_its_right_press_and_runs_nothing() {
    let answered = answered(true, true);
    assert!(
        answered.stopped,
        "a disabled control let its right press reach the surface behind it"
    );
    assert!(!answered.ran, "a disabled control ran its right press");
}

/// Contract (design D1): an enabled control runs the right press it was given,
/// and stops it at itself too.
#[test]
fn an_enabled_control_stops_its_right_press_and_runs_it() {
    let answered = answered(true, false);
    assert!(answered.stopped, "the right press bubbled past the control");
    assert!(answered.ran, "an enabled control ran no right press");
}

/// Contract (design D1): a control with no right press of its own stops nothing,
/// so the surface behind it resolves its context gesture.
#[test]
fn a_control_without_a_right_press_lets_it_through() {
    assert!(!answered(false, true).stopped);
}
