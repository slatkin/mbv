//! Headless tests of core-driven `GuiListReveal` on a visited tree
//! (Invariant 45): clearing a hiding filter, accordion opening of ancestors,
//! expanding expandable targets when `expand` is set, single-shot delivery per
//! reveal id, and repeat reveals on a bumped id.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListFrame, GuiListReveal, GuiRowKey};
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::list_states::ListStates;

use super::super::key_activate;
use super::super::rows::{parent_index, row_ancestors};
use super::collection::{collection_frame, publish_key_facts};
use super::key;

/// Invariant 45: a core-driven `GuiListReveal` on an already-visited tree
/// clears any hiding `/` filter, closes another open collection (accordion),
/// opens every ancestor (plus the target when `expand` is true), never reopens
/// on the same id after a manual close, and re-reveals when a new id arrives.
#[test]
fn a_list_reveal_reopens_and_clears_filter_on_a_visited_tree() {
    type Outcome = Rc<RefCell<(Vec<GuiRowKey>, String, Vec<GuiRowKey>, Vec<GuiRowKey>)>>;
    let frame = collection_frame();
    let (tx, _rx) = mpsc::channel::<CoreInput>();
    let observed: Outcome = Rc::new(RefCell::new((
        Vec::new(),
        String::new(),
        Vec::new(),
        Vec::new(),
    )));
    let captured = Rc::clone(&observed);
    let mut vdom = VirtualDom::new_with_props(
        |(tx, frame, captured): (mpsc::Sender<CoreInput>, GuiListFrame, Outcome)| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(tx));
            let id = frame.id.clone();
            // Simulate an already-visited tree: Soul open, hiding filter active.
            states.select(&id, Some(key("Soul")));
            states.set_open(&id, &key("Soul"), true);
            states.set_filter(&id, "unmatched".to_owned());
            let parents = parent_index(&frame);
            let reveal_1 = GuiListReveal {
                id: 1,
                key: key("Blue"),
                expand: false,
            };
            let (ancestors, expandable) =
                row_ancestors(&frame, &reveal_1.key).expect("Blue exists in frame");
            states.apply_list_reveal(&id, &reveal_1, &ancestors, expandable, Some(&parents));
            let after_first = states.state(&id).open;
            let filter_after = states.state(&id).filter;
            // User manually collapses Alice; re-applying reveal 1 must not reopen it.
            let opened = states.state(&id);
            publish_key_facts(&states, &frame, &opened);
            key_activate(&states, &id, &key("Alice"), &frame, &link);
            states.apply_list_reveal(&id, &reveal_1, &ancestors, expandable, Some(&parents));
            let after_same_id = states.state(&id).open;
            // A second Find in Library bumps the id and expands Blue as well.
            let reveal_2 = GuiListReveal {
                id: 2,
                key: key("Blue"),
                expand: true,
            };
            states.apply_list_reveal(&id, &reveal_2, &ancestors, expandable, Some(&parents));
            let after_second_id = states.state(&id).open;
            *captured.borrow_mut() = (after_first, filter_after, after_same_id, after_second_id);
            rsx! {}
        },
        (tx, frame, captured),
    );
    vdom.rebuild_in_place();
    let (after_first, filter_after, after_same_id, after_second_id) = observed.borrow().clone();
    assert_eq!(after_first, vec![key("Jazz"), key("Alice")]);
    assert!(filter_after.is_empty(), "reveal clears a hiding filter");
    assert_eq!(after_same_id, vec![key("Jazz")]);
    assert_eq!(
        after_second_id,
        vec![key("Jazz"), key("Alice"), key("Blue")]
    );
}
