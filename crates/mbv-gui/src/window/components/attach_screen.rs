//! The Owner attach screen (`replace-tauri-with-blitz` task 4.2, the port of
//! `AttachScreen`): the state the window shows while the core thread's
//! attach campaign has no slice to paint — one body per `GuiAttachState`,
//! with the text the campaign carries. Every state answers nothing and paints
//! no buttons.
//!
//! The screen paints through DIALOG's screen look, so the window's one dialog
//! level owns its card and body. The component interprets no key and no
//! pointer event: it paints and reports.

use dioxus_native::prelude::*;

use crate::bridge::frame::GuiAttachState;
use crate::window::components::popup::dialog::body::{DialogBody, DialogLine, DialogLineTone};
use crate::window::components::popup::dialog::{Dialog, DialogLook};
use crate::window::sections::Sections;

/// The attach section's value the screen paints: the state the campaign
/// carries, `None` while the core has sent no batch or once the attach
/// succeeds.
fn waiting(attach: Option<&GuiAttachState>) -> bool {
    matches!(attach, None | Some(GuiAttachState::Waiting))
}

/// The detail text the carried state paints, `None` for the wait states.
fn detail_of(attach: Option<&GuiAttachState>) -> Option<String> {
    match attach {
        Some(
            GuiAttachState::Refusal(detail)
            | GuiAttachState::ExclusiveRefusal(detail)
            | GuiAttachState::Failed(detail),
        ) => Some(detail.clone()),
        _ => None,
    }
}

/// The line's tone: the error tone for the two refusals, the plain tone for the
/// rest — the former client `style:color` conditional.
fn detail_tone(attach: Option<&GuiAttachState>) -> DialogLineTone {
    match attach {
        Some(GuiAttachState::Refusal(_) | GuiAttachState::ExclusiveRefusal(_)) => {
            DialogLineTone::Error
        }
        _ => DialogLineTone::Plain,
    }
}

/// The attach screen (task 4.2). The screen reads the `attach` section
/// itself; each paint that moved a region reports, and the mount report asks
/// the core to emit its frame — the campaign answers a report by re-showing
/// the state with its theme.
#[component]
pub fn AttachScreen() -> Element {
    let sections = consume_context::<Sections>();

    let attach = sections.attach.cloned();

    let waiting = waiting(attach.as_ref());
    let body = if waiting {
        DialogBody::Waiting("Attaching to the Owner process…".to_owned())
    } else {
        DialogBody::Lines(vec![DialogLine {
            text: detail_of(attach.as_ref()).unwrap_or_default(),
            tone: detail_tone(attach.as_ref()),
        }])
    };

    rsx! {
        Dialog {
            look: DialogLook::Screen,
            label: "Attaching to the Owner process",
            body,
            buttons: Vec::new(),
            targets: Vec::new(),
        }
    }
}
