//! One dialog choice (`gui-component-architecture` design D1, D10): the label,
//! the key hint beside it, the tone that picks its ink, the leading icon the
//! attach screen paints, and the consumer's hooks. The choice is data; DIALOG
//! paints it, and `assets/app.css` sets the button tokens' values at the frame's
//! `data-dialog` root.

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint};
use crate::window::layout::region_set::MarkHandler;

/// The icon's box and stroke in CSS pixels, svg attributes rather than tokens,
/// as every glyph's box is.
const ICON_PAINT: GlyphPaint = GlyphPaint {
    size: 14,
    stroke: 2.0,
};

/// How one dialog choice paints, mirroring the raised dialogs' two tones and the
/// attach screen's two control tones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogButtonTone {
    /// The dialog's affirmative choice: the accent ink.
    Affirmative,
    /// The dialog's cancel choice: the destructive ink.
    Cancel,
    /// The attach screen's Restart control: the primary ink, an accent mark.
    Restart,
    /// The attach screen's Quit control: the primary ink, an error mark.
    Quit,
}

impl DialogButtonTone {
    /// The tone's `data-dialog-tone` value.
    const fn name(self) -> &'static str {
        match self {
            Self::Affirmative => "affirmative",
            Self::Cancel => "cancel",
            Self::Restart => "restart",
            Self::Quit => "quit",
        }
    }
}

/// One dialog choice: the label, the key hint inside it, its tone, its leading
/// icon, and the consumer's own hooks on the button (its region marker).
#[derive(Debug, Clone, PartialEq)]
pub struct DialogButton {
    /// The choice's visible label.
    pub label: String,
    /// The key hint the choice paints after its label, when it has one.
    pub keys: Option<String>,
    /// How the choice paints.
    pub tone: DialogButtonTone,
    /// The choice's leading icon, which the attach screen's two controls paint.
    pub icon: Option<ControlGlyph>,
    /// The consumer's own attributes on the button: its hooks.
    pub attrs: Vec<Attribute>,
}

/// The button's inline style: the dialog button's tokens.
const BUTTON_STYLE: &str = concat!(
    "display: inline-flex; ",
    "align-items: center; ",
    "width: var(--dialog-button-width); ",
    "height: var(--dialog-button-height); ",
    "padding: var(--dialog-button-padding); ",
    "gap: var(--dialog-button-gap); ",
    "border: var(--dialog-button-border); ",
    "border-radius: var(--dialog-button-radius); ",
    "background: var(--dialog-button-fill); ",
    "color: var(--dialog-button-ink); ",
    "font-family: var(--dialog-button-font-family); ",
    "font-size: var(--dialog-button-font-size); ",
    "font-weight: var(--dialog-button-font-weight); ",
);

/// One choice: its icon, its label, and its key hint, with the consumer's
/// attributes and the region mark its owner reports.
pub(in crate::window::components::popup) fn paint_button(
    button: &DialogButton,
    mark: Option<MarkHandler>,
) -> Element {
    let mut attrs = vec![Attribute::new(
        "data-dialog-tone",
        button.tone.name(),
        None,
        false,
    )];
    attrs.extend(button.attrs.iter().cloned());
    let icon = button.icon;
    rsx! {
        button {
            "type": "button",
            "data-dialog-button": "",
            style: BUTTON_STYLE,
            onmounted: move |event: Event<MountedData>| {
                if let Some(mark) = mark {
                    mark.call(event);
                }
            },
            ..attrs,
            if let Some(icon) = icon {
                span { "data-dialog-icon": "", { icon.paint(ICON_PAINT, "") } }
            }
            span { "data-dialog-label": "", "{button.label}" }
            if let Some(keys) = button.keys.as_ref() {
                span { "data-dialog-keys": "", "{keys}" }
            }
        }
    }
}
