//! Headless tests of BAR BASE's press contract (`gui-component-architecture`
//! design D8): a bar control's press sends the act of the target it painted,
//! once, and no point is resolved for it, and a mark slot's painted name. The
//! band's slots are data, so no test here opens a window or waits.

use crate::core_thread::test_input_channel;

use dioxus_native::prelude::*;

use crate::bridge::intent::{GuiPointerAct, GuiPointerGesture};
use crate::bridge::layout::{QueuePlaybackTargetId, RegionTarget};
use crate::core_thread::{CoreInput, CoreInputSender};
use crate::window::channel::{CoreLink, press_act};
use crate::window::components::bar::{Bar, BarLook, BarMark, BarSlot};
use crate::window::service_mark::ServiceMark;

/// Build the bar's press in a mounted scope — `Callback::new` needs one — and
/// call it once. A control that reports no press sends nothing.
fn press_once(sender: CoreInputSender, target: RegionTarget) {
    let mut vdom = VirtualDom::new_with_props(
        |(sender, target): (CoreInputSender, RegionTarget)| {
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
    let (sender, receiver) = test_input_channel();
    let target = RegionTarget::QueuePlayback(QueuePlaybackTargetId::Collapse);

    press_once(sender, target.clone());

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

/// A document whose root mounts a list-header bar titled with the Emby mark.
fn mounted_mark_bar() -> dioxus_native::DioxusDocument {
    let mut doc = dioxus_native::DioxusDocument::new(
        VirtualDom::new(|| {
            rsx! {
                Bar {
                    look: BarLook::ListHeader,
                    title: Some(BarSlot::Mark(BarMark::new(ServiceMark::Emby))),
                }
            }
        }),
        dioxus_native::DocumentConfig::default(),
    );
    doc.initial_build();
    doc
}

/// Contract (user request 2026-12-06): a Library header's mark paints the
/// Service's name beside its icon; the stylesheet-free text is the plain name
/// and the heading look upper-cases it.
#[test]
fn a_mark_slot_paints_the_service_name_beside_the_icon() {
    use blitz_dom::Document as _;

    let doc = mounted_mark_bar();
    let dom = doc.inner();
    let names = dom
        .query_selector_all("[data-library-list-mark-name]")
        .expect("the selector is valid");
    assert_eq!(names.len(), 1, "the mark did not paint exactly one name");
    let name = dom.get_node(names[0]).expect("the name is in the document");
    assert_eq!(name.text_content().trim(), "Emby");
}
