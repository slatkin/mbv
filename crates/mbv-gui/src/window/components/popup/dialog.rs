//! DIALOG (`gui-component-architecture` design D1, D2, D10; invariant 38): the
//! window's one dialog. Every raised dialog — the shared confirmation modal, the
//! daemon-lost recovery dialog, and the Owner attach screen — paints through
//! this level, so one frame, one card, one body, and one button row serve them
//! all.
//!
//! A dialog takes data: its look as a [`DialogLook`], its accessible name, its
//! body as a [`DialogBody`], its choices as [`DialogButton`] values with the
//! region target each reports, and its own hooks as [`Attribute`]s. It takes no
//! `Element`, no children, and no closure that returns one (design D2), so no
//! consumer hands its own body or button to a dialog.
//!
//! The frame is POPUP BASE's card ([`card_style`]), so the window-modal scrim and
//! the attach screen share the window's one floating layer; the card inside it,
//! the line sizes, and the button chrome are the dialog's own tokens at the
//! frame's `data-dialog` root (design D10). No value here names a colour, size,
//! or radius.
//!
//! The window holds no dialog state: the core raises the dialog and resolves a
//! press or chord (design D11), and the dialog paints what the frame carries. A
//! press on a choice sends its own act (design D8, task 10.4): the choice names
//! the target the dialog gave it and the core runs the per-target handling, so
//! the dialog reports no region and no point is resolved for it.

use dioxus_native::prelude::*;

use crate::bridge::intent::{GuiPointerAct, GuiPointerGesture};
use crate::bridge::layout::RegionTarget;
use crate::window::channel::CoreLink;
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::look::PopupLook;
use crate::window::components::popup::style::card_style;

pub mod body;
pub mod button;

use body::{DialogBody, body_element};
use button::{DialogButton, paint_button};

/// One dialog's look: the frame, the card's sizes, and the button chrome the
/// stylesheet sets at the frame's `data-dialog` root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogLook {
    /// The shared confirmation modal: the 398 px card at 19 px padding and its
    /// 14 px choices.
    Confirm,
    /// The daemon-lost recovery dialog: the 420 px card at 16 px padding and its
    /// 12 px choices.
    Daemon,
    /// The Owner attach screen: the window's own surface, with no scrim and no
    /// card chrome, and its pill choices.
    Screen,
}

impl DialogLook {
    /// The look's `data-dialog` value.
    const fn name(self) -> &'static str {
        match self {
            Self::Confirm => "confirm",
            Self::Daemon => "daemon",
            Self::Screen => "screen",
        }
    }

    /// The popup card the dialog's frame paints: a scrim for a modal, and the
    /// window's own surface for the attach screen.
    const fn popup(self) -> PopupLook {
        match self {
            Self::Confirm | Self::Daemon => PopupLook::Modal,
            Self::Screen => PopupLook::Screen,
        }
    }

    /// Whether the dialog blocks every other input: the two raised modals do,
    /// and the attach screen does not (it paints in place of the panels).
    const fn modal(self) -> bool {
        match self {
            Self::Confirm | Self::Daemon => true,
            Self::Screen => false,
        }
    }
}

/// The card's inline style: the dialog card's tokens.
const CARD_STYLE: &str = concat!(
    "width: var(--dialog-card-width); ",
    "height: var(--dialog-card-height); ",
    "padding: var(--dialog-card-padding); ",
    "gap: var(--dialog-card-gap); ",
    "max-width: var(--dialog-card-max-width); ",
    "display: flex; ",
    "flex-direction: column; ",
    "align-items: var(--dialog-card-align); ",
    "justify-content: var(--dialog-card-justify); ",
    "background: var(--dialog-card-fill); ",
    "border: var(--dialog-card-border); ",
    "border-radius: var(--dialog-card-radius); ",
    "box-shadow: var(--dialog-card-shadow); ",
);

/// The button row's inline style.
const ACTIONS_STYLE: &str = concat!(
    "display: flex; ",
    "justify-content: var(--dialog-actions-justify); ",
    "gap: var(--dialog-actions-gap); ",
);

/// The props of the dialog.
#[derive(Props, Clone, PartialEq)]
pub struct DialogProps {
    /// The dialog's look.
    pub look: DialogLook,
    /// The frame's accessible name.
    pub label: &'static str,
    /// The dialog's body: its text lines, or the wait a screen paints before the
    /// first frame.
    pub body: DialogBody,
    /// The choices, in the core's order.
    #[props(default)]
    pub buttons: Vec<DialogButton>,
    /// The target the choice at each index sends its press as, in the core's
    /// order (design D8). A choice with no target sends nothing.
    #[props(default)]
    pub targets: Vec<RegionTarget>,
    /// The consumer's own attributes on the frame: its hooks.
    #[props(default)]
    pub attrs: Vec<Attribute>,
}

impl std::fmt::Debug for DialogProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DialogProps")
            .field("look", &self.look)
            .field("label", &self.label)
            .field("body", &self.body)
            .field("buttons", &self.buttons)
            .field("targets", &self.targets)
            .finish_non_exhaustive()
    }
}

/// The press one choice sends (design D8, task 10.4): the choice names the
/// target it painted and the core runs the per-target handling the hit map
/// reaches today. A tree with no link — a headless test paints none — sends
/// nothing.
fn press_act(link: Option<CoreLink>, target: RegionTarget) -> Option<Callback<()>> {
    let link = link?;
    Some(Callback::new(move |()| {
        link.pointer_act(GuiPointerAct {
            target,
            gesture: GuiPointerGesture::Press,
        });
    }))
}

/// The dialog: the frame, the card, the body, and the button row whose choices
/// send the dialog's own acts. The core raised the dialog; the frame paints, a
/// press sends its choice's act, and the core resolves a press or chord.
#[component]
pub fn Dialog(props: DialogProps) -> Element {
    // The window's link, the edge a choice's press leaves through (design D8).
    let link = try_consume_context::<CoreLink>();
    // One press per painted choice, under the target the dialog named for its
    // index. A choice the frame paints without a target sends nothing.
    let presses: Vec<Option<Callback<()>>> = (0..props.buttons.len())
        .map(|index| {
            props
                .targets
                .get(index)
                .and_then(|target| press_act(link.clone(), *target))
        })
        .collect();
    let look = props.look;
    let mut attrs = vec![
        Attribute::new("data-popup", look.popup().name(), None, false),
        Attribute::new("data-dialog", look.name(), None, false),
    ];
    // A raised dialog is a modal: it names itself and blocks the rest. The
    // attach screen paints in place of the panels, so it is no dialog at all.
    if look.modal() {
        attrs.push(Attribute::new("role", "dialog", None, false));
        attrs.push(Attribute::new("aria-modal", "true", None, false));
        attrs.push(Attribute::new("aria-label", props.label, None, false));
    }
    attrs.extend(props.attrs.iter().cloned());
    let style = card_style(&PopupPlacement::default());
    rsx! {
        div {
            style: "{style}",
            ..attrs,
            div {
                "data-dialog-card": "",
                style: "{CARD_STYLE}",
                { body_element(&props.body) }
                div {
                    "data-dialog-actions": "",
                    style: "{ACTIONS_STYLE}",
                    for (index, button) in props.buttons.iter().enumerate() {
                        { paint_button(button, presses.get(index).copied().flatten()) }
                    }
                }
            }
        }
    }
}
