//! The Owner attach screen (`replace-tauri-with-blitz` task 4.2, the port of
//! `AttachScreen`): the state the window shows while the core thread's
//! attach campaign has no slice to paint — one body per `GuiAttachState`,
//! with the text the campaign carries. The mismatch state paints the Restart
//! and Quit buttons and reports their regions through the shared layout
//! reporter — before attach the core thread resolves them itself against the
//! hit map. Every other state answers nothing and paints no regions.
//!
//! The screen paints through DIALOG's screen look, so the window's one dialog
//! level owns its card, body, and button row. The component interprets no key
//! and no pointer event: it paints and reports, and the core resolves a press
//! or chord.

use dioxus_native::prelude::*;

use crate::bridge::frame::GuiAttachState;
use crate::bridge::layout::{AttachTargetId, RegionTarget};
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::popup::dialog::body::{DialogBody, DialogLine, DialogLineTone};
use crate::window::components::popup::dialog::button::{DialogButton, DialogButtonTone};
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
            | GuiAttachState::Mismatch(detail)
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

/// One mismatch choice: its label, its key hint, its tone, its leading icon, and
/// the press target it reports.
fn mismatch_button(
    label: &str,
    keys: &str,
    tone: DialogButtonTone,
    icon: ControlGlyph,
    target: AttachTargetId,
) -> DialogButton {
    let marker = match target {
        AttachTargetId::Restart => "restart",
        AttachTargetId::Quit => "quit",
    };
    DialogButton {
        label: label.to_owned(),
        keys: Some(keys.to_owned()),
        tone,
        icon: Some(icon),
        attrs: vec![Attribute::new("data-target", marker, None, false)],
    }
}

/// The mismatch prompt's two choices, in paint order: Restart and Quit, each
/// with the chord that answers it.
fn mismatch_buttons() -> Vec<DialogButton> {
    vec![
        mismatch_button(
            "Restart",
            "[R]",
            DialogButtonTone::Restart,
            ControlGlyph::Restart,
            AttachTargetId::Restart,
        ),
        mismatch_button(
            "Quit",
            "[Q]",
            DialogButtonTone::Quit,
            ControlGlyph::Close,
            AttachTargetId::Quit,
        ),
    ]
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
    let mismatch = matches!(attach.as_ref(), Some(GuiAttachState::Mismatch(_)));
    let (body, buttons, targets) = if waiting {
        (
            DialogBody::Waiting("Attaching to the Owner process…".to_owned()),
            Vec::new(),
            Vec::new(),
        )
    } else {
        let body = DialogBody::Lines(vec![DialogLine {
            text: detail_of(attach.as_ref()).unwrap_or_default(),
            tone: detail_tone(attach.as_ref()),
        }]);
        let (buttons, targets) = if mismatch {
            (
                mismatch_buttons(),
                vec![
                    RegionTarget::Attach(AttachTargetId::Restart),
                    RegionTarget::Attach(AttachTargetId::Quit),
                ],
            )
        } else {
            (Vec::new(), Vec::new())
        };
        (body, buttons, targets)
    };

    rsx! {
        Dialog {
            look: DialogLook::Screen,
            label: "Attaching to the Owner process",
            body,
            buttons,
            targets,
        }
    }
}
