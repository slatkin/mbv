//! The Snapcast screen's mount (`add-snapcast-service` design D8, task 7.5): it
//! reads the screen's section from the core and hands its frame, the section's
//! `None` while the screen is closed, and the window's row controls to the
//! level that paints it. The screen owns the open stream pick, the marked
//! Snapclients, and the open rename draft (design D8, D11 of the GUI client
//! design); the level owns the pick of the rows.

use dioxus_native::prelude::*;

use crate::gui_core::GuiSnapcastCommand;
use crate::window::channel::CoreLink;
use crate::window::components::list::SnapcastView;
use crate::window::list_states::RenameDraft;
use crate::window::sections::Sections;

use super::controls::{RowMenu, SnapcastControls, StreamPicker};

/// The Snapcast screen: the section's rows on LIST BASE, or nothing while the
/// screen is closed.
#[component]
pub fn SnapcastScreen() -> Element {
    let sections = consume_context::<Sections>();
    let link = consume_context::<CoreLink>();
    let picker = use_signal(|| None::<StreamPicker>);
    let offline_open = use_signal(|| false);
    let row_menu = use_signal(|| None::<RowMenu>);
    let latency_draft = use_signal(|| None::<String>);
    let marked = use_signal(Vec::<String>::new);
    let rename = use_signal(|| None::<RenameDraft>);
    let command_link = CoreLink::clone(&link);
    let command = use_callback(move |command: GuiSnapcastCommand| {
        command_link.snapcast(command);
    });
    let Some(frame) = sections.snapcast.cloned() else {
        return rsx! {};
    };
    let controls = SnapcastControls {
        command,
        picker,
        offline_open,
        row_menu,
        latency_draft,
        marked,
        rename,
    };
    rsx! {
        div {
            class: "relative flex h-full min-h-0 min-w-0 flex-1 flex-col",
            style: "background: var(--canvas-library-column);",
            "data-snapcast-screen": "",
            SnapcastView { frame, controls }
        }
    }
}
