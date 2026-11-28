//! Headless tests of BAR BASE's press contract (`gui-component-architecture`
//! design D8): a bar control's press sends the act of the target it painted,
//! once, and no point is resolved for it. The band's slots are data, so no
//! test here paints a bar, opens a window, or waits.

use std::sync::mpsc::{Sender, channel};

use dioxus_native::prelude::*;

use super::press_act;
use crate::bridge::intent::{GuiPointerAct, GuiPointerGesture};
use crate::bridge::layout::{QueuePlaybackTargetId, RegionTarget};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;

/// Build the bar's press in a mounted scope — `Callback::new` needs one — and
/// call it once. A control that reports no press sends nothing.
fn press_once(sender: Sender<CoreInput>, target: RegionTarget) {
    let mut vdom = VirtualDom::new_with_props(
        |(sender, target): (Sender<CoreInput>, RegionTarget)| {
            if let Some(press) = press_act(Some(CoreLink::new(sender)), target) {
                press.call(());
            }
            rsx! {}
        },
        (sender, target),
    );
    vdom.rebuild_in_place();
}

/// Contract (task 13.22): a linked bar control's press sends its own act —
/// the target it painted and the press gesture — to the core exactly once.
#[test]
fn a_bar_press_sends_the_act_of_the_target_it_painted() {
    let (sender, receiver) = channel();
    let target = RegionTarget::QueuePlayback(QueuePlaybackTargetId::Collapse);

    press_once(sender, target);

    let CoreInput::PointerAct(act) = receiver.try_recv().expect("the press reaches the core")
    else {
        panic!("the press reaches the core as a pointer act");
    };
    assert_eq!(
        act,
        GuiPointerAct {
            target,
            gesture: GuiPointerGesture::Press,
        }
    );
    assert!(
        receiver.try_recv().is_err(),
        "the press reaches the core once"
    );
}
