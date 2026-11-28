//! Headless test of HERO BASE's contract (`gui-component-architecture` design
//! D7): an action press sends `GuiHeroAct::Action` for the action's own id.
//! The pills' look is CONTROL BASE's and the stylesheet's work, so no test
//! paints a Hero, opens a window, or waits.

use std::cell::RefCell;
use std::rc::Rc;

use dioxus_native::prelude::*;
use rstest::rstest;

use super::actions::action_press;
use crate::bridge::frame::hero::{GuiHeroActionFrame, GuiHeroActionId};
use crate::bridge::intent::GuiHeroAct;

/// Contract (design D7): a press on one of the Hero's actions sends the act
/// that names that action's own id, so the core resolves the action the user
/// pressed.
#[rstest]
#[case::play("play")]
#[case::shuffle("shuffle")]
#[case::enqueue("enqueue")]
fn an_action_press_sends_its_action_id(#[case] action: &'static str) {
    let acts = Rc::new(RefCell::new(Vec::new()));
    let captured = Rc::clone(&acts);
    let mut vdom = VirtualDom::new_with_props(
        |(action, captured): (&'static str, Rc<RefCell<Vec<GuiHeroAct>>>)| {
            let frame = GuiHeroActionFrame {
                id: GuiHeroActionId::new(action),
                label: String::new(),
            };
            let send = Callback::new(move |act: GuiHeroAct| {
                captured.borrow_mut().push(act);
            });
            action_press(&frame, send).call(());
            rsx! {}
        },
        (action, captured),
    );
    vdom.rebuild_in_place();

    assert_eq!(
        *acts.borrow(),
        vec![GuiHeroAct::Action(GuiHeroActionId::new(action))],
        "the press sent an act other than the action's own id"
    );
}
