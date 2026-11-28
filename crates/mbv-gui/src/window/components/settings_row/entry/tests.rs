//! Headless tests of the entry row's press (`gui-component-architecture` design
//! D1): a press reports the row's own id to the section's press handler, once.
//! The row's look and its disabled look are the stylesheet's and the CONTROL
//! BASE row's work, so no test here paints a row, opens a window, or waits.

use std::sync::mpsc::{Sender, channel};

use dioxus_native::prelude::*;

use super::entry_press;

/// Call the row's press once inside a mounted scope — `Callback::new` needs one
/// — and report the ids the consumer's act received.
fn press_once(id: &str) -> Vec<String> {
    let (sender, receiver) = channel();
    let mut vdom = VirtualDom::new_with_props(
        |(id, sender): (String, Sender<String>)| {
            let onpress = Callback::new(move |pressed: String| {
                sender.send(pressed).expect("the press reaches the section");
            });
            entry_press(id, onpress).call(());
            rsx! {}
        },
        (id.to_owned(), sender),
    );
    vdom.rebuild_in_place();
    receiver.try_iter().collect()
}

/// Contract (task 13.23): a press on an entry row reports that row's own id, so
/// the section resolves the entry the user activated and not another.
#[test]
fn an_entry_press_reports_the_rows_own_id() {
    assert_eq!(press_once("sessions:alpha"), ["sessions:alpha"]);
}
