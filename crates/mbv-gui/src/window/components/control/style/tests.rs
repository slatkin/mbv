//! Headless tests of the control base's press (`gui-component-architecture`
//! design D1, D2): every disabled-capable variant runs this one decision, so a
//! press either reaches the consumer's callback or reaches nothing. The look,
//! the hover veil, and the focus ring are the stylesheet's work, so no test
//! checks them here. No test opens a window, sleeps, or reaches the core.

use std::cell::Cell;
use std::rc::Rc;

use dioxus_native::prelude::*;

use super::press;

/// Run the base's press once inside a mounted scope — `Callback::new` needs
/// one — and report whether the press reached the callback.
fn pressed(disabled: bool) -> bool {
    let reached = Rc::new(Cell::new(false));
    let mut vdom = VirtualDom::new_with_props(
        |(disabled, reached): (bool, Rc<Cell<bool>>)| {
            let fired = reached;
            press(disabled, Some(Callback::new(move |()| fired.set(true))));
            rsx! {}
        },
        (disabled, Rc::clone(&reached)),
    );
    vdom.rebuild_in_place();
    reached.get()
}

/// Contract (design D1, D2): a press on an enabled control runs the consumer's
/// intent.
#[test]
fn an_enabled_press_runs_the_intent() {
    assert!(pressed(false), "an enabled control's press sent nothing");
}

/// Contract (design D1, D2): a disabled control takes no press, so its intent
/// never runs.
#[test]
fn a_disabled_press_runs_nothing() {
    assert!(!pressed(true), "a disabled control's press sent its intent");
}
