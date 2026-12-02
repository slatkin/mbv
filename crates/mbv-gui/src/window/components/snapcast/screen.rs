//! The Snapcast screen's mount (`add-snapcast-service` design D8, task 7.5): it
//! reads the screen's section from the core and hands its frame, the section's
//! `None` while the screen is closed, and the window's row controls to the
//! level that paints it. The screen owns the open stream pick, the marked
//! Snapclients, and the open rename draft (design D8, D11 of the GUI client
//! design); the level owns the pick of the rows.
//!
//! The controls are the window's one store, built in the window root and
//! provided as context (task 7.8): the window router writes them from the
//! screen's local keys, so a key and a press must write the same signals. The
//! screen builds none of its own.

use dioxus_native::prelude::*;

use crate::window::components::list::SnapcastView;
use crate::window::sections::Sections;

use super::controls::SnapcastControls;

/// The Snapcast screen: the section's rows on LIST BASE, or nothing while the
/// screen is closed.
#[component]
pub fn SnapcastScreen(#[props(default = 900.0)] library_column: f32) -> Element {
    let sections = consume_context::<Sections>();
    let controls = consume_context::<SnapcastControls>();
    let Some(frame) = sections.snapcast.cloned() else {
        return rsx! {};
    };
    rsx! {
        div {
            class: "relative flex h-full min-h-0 min-w-0 flex-1 flex-col",
            style: "background: var(--canvas-library-column);",
            "data-snapcast-screen": "",
            SnapcastView { frame, controls, library_column }
        }
    }
}
