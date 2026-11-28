//! The shared confirmation modal (`replace-tauri-with-blitz` task 4.2, the
//! port of `ConfirmOverlay`): the message and the button row the frame's
//! `confirm` overlay carries, painted window-modal over every panel in DIALOG's
//! confirm look.
//! The core holds the action; Enter and Esc answer through the core's
//! overlay key rules, and a press on a button forwards like every other
//! pointer event — the core resolves it against the hit map and executes the
//! button's key hint.
//!
//! The buttons report their `confirm` regions under the dialog's own report
//! key, so the core's hit map names them while the modal paints; the
//! contribution retracts on unmount.

use dioxus_native::prelude::*;

use crate::bridge::frame::overlay::{GuiConfirmButton, GuiConfirmButtonTone};
use crate::bridge::layout::{ConfirmTargetId, RegionTarget};
use crate::window::components::popup::dialog::body::{DialogBody, DialogLine, DialogLineTone};
use crate::window::components::popup::dialog::button::{DialogButton, DialogButtonTone};
use crate::window::components::popup::dialog::{Dialog, DialogLook};

/// The modal's props: the message and the button row the `confirm` overlay
/// carries.
#[derive(Props, Clone, PartialEq)]
pub struct ConfirmOverlayProps {
    /// The modal's message.
    pub message: String,
    /// The button row, in the core's order.
    pub buttons: Vec<GuiConfirmButton>,
}

impl std::fmt::Debug for ConfirmOverlayProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfirmOverlayProps")
            .field("message", &self.message)
            .field("buttons", &self.buttons)
            .finish()
    }
}

/// The choices the modal paints: the core's label, key hint, and tone, with the
/// dialog's own button marker.
fn choices(buttons: &[GuiConfirmButton]) -> Vec<DialogButton> {
    buttons
        .iter()
        .enumerate()
        .map(|(index, button)| DialogButton {
            label: button.label.clone(),
            keys: Some(button.keys.clone()),
            tone: match button.tone {
                GuiConfirmButtonTone::Affirmative => DialogButtonTone::Affirmative,
                GuiConfirmButtonTone::Cancel => DialogButtonTone::Cancel,
            },
            icon: None,
            attrs: vec![Attribute::new(
                "data-confirm-button",
                index.to_string(),
                None,
                false,
            )],
        })
        .collect()
}

/// The modal (task 4.2): its message and its choices in DIALOG's confirm look.
/// The core raised it; the dialog paints and reports, and the core resolves a
/// press or chord.
#[component]
pub fn ConfirmOverlay(props: ConfirmOverlayProps) -> Element {
    let targets: Vec<RegionTarget> = (0..props.buttons.len())
        .map(|index| RegionTarget::Confirm(ConfirmTargetId::Button(index)))
        .collect();
    let body = DialogBody::Lines(vec![DialogLine {
        text: props.message.clone(),
        tone: DialogLineTone::Heading,
    }]);

    rsx! {
        Dialog {
            look: DialogLook::Confirm,
            label: "Confirm",
            body,
            buttons: choices(&props.buttons),
            targets,
            attrs: vec![Attribute::new("data-confirm-overlay", "true", None, false)],
        }
    }
}
