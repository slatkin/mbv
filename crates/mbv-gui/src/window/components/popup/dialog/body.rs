//! The dialog's body (`gui-component-architecture` design D1, D10): the text
//! lines a dialog carries, each with the tone that picks its ink, or the wait a
//! screen paints before the first frame. The body is data; DIALOG paints it, and
//! `assets/app.css` sets the line tokens' values at the frame's `data-dialog`
//! root.

use dioxus_native::prelude::*;

use crate::window::icons::LoaderCircle;

/// The wait glyph's box in CSS pixels, an svg attribute rather than a token, as
/// every glyph's box is.
const WAIT_GLYPH_PX: u16 = 20;

/// One dialog body: the lines a raised dialog carries, or the wait a screen
/// paints while the core works toward the attach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogBody {
    /// The dialog's text lines, in paint order.
    Lines(Vec<DialogLine>),
    /// A screen's wait: the spinner above its one line.
    Waiting(String),
}

/// One line of a dialog body: its text and the tone that picks its ink and
/// size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogLine {
    /// The line's text.
    pub text: String,
    /// The line's tone.
    pub tone: DialogLineTone,
}

/// What one body line says (design D10): the raised dialogs' heading, secondary,
/// and failure lines, and the attach screen's plain and error lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogLineTone {
    /// The dialog's heading line.
    Heading,
    /// A supporting line, such as was playing or the log path.
    Secondary,
    /// A failure line, such as a refused restart.
    Destructive,
    /// The attach screen's error line: the service's refusal.
    Error,
    /// The attach screen's ordinary line.
    Plain,
}

impl DialogLineTone {
    /// The tone's `data-dialog-line` value.
    const fn name(self) -> &'static str {
        match self {
            Self::Heading => "heading",
            Self::Secondary => "secondary",
            Self::Destructive => "destructive",
            Self::Error => "error",
            Self::Plain => "plain",
        }
    }
}

/// The body: the wait, or the lines in the card's own gap.
pub(in crate::window::components::popup) fn body_element(body: &DialogBody) -> Element {
    match body {
        DialogBody::Waiting(text) => rsx! {
            div {
                "data-dialog-wait": "",
                style: "display: flex; flex-direction: column; align-items: center; gap: var(--dialog-wait-gap);",
                LoaderCircle {
                    size: WAIT_GLYPH_PX,
                    class: "animate-spin",
                    color: "var(--dialog-wait-glyph-ink)".to_owned(),
                }
                span { "data-dialog-wait-text": "", "{text}" }
            }
        },
        DialogBody::Lines(lines) => rsx! {
            div {
                "data-dialog-body": "",
                style: "display: flex; flex-direction: column; gap: var(--dialog-body-gap);",
                for line in lines {
                    p {
                        "data-dialog-line": line.tone.name(),
                        "{line.text}"
                    }
                }
            }
        },
    }
}
