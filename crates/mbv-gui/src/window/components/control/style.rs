//! The control's shared paint (`gui-component-architecture` design D10): the
//! inline style every variant reads, the attributes that key its look in the
//! stylesheet, and the press every pressable variant runs. The level's
//! internals are private to the level, so only a control paints them.

use dioxus_native::prelude::*;

/// The control's inline style: every value is one of the stylesheet's control
/// tokens, and `assets/app.css` sets their values per variant, kind, look, and
/// state at the control's own root.
pub(super) fn control_style() -> &'static str {
    concat!(
        "width: var(--control-width); ",
        "min-width: var(--control-min-width); ",
        "height: var(--control-height); ",
        "padding: var(--control-padding); ",
        "gap: var(--control-gap); ",
        "justify-content: var(--control-justify); ",
        "flex: var(--control-flex); ",
        "background: var(--control-fill); ",
        "border: var(--control-border); ",
        "border-radius: var(--control-radius); ",
        "color: var(--control-ink); ",
        "font-family: var(--control-font-family); ",
        "font-size: var(--control-font-size); ",
        "font-weight: var(--control-font-weight); ",
        "letter-spacing: var(--control-tracking); ",
        "text-transform: var(--control-transform); ",
    )
}

/// The face a control paints: its variant, its kind or look, its tone, and
/// whether the keyboard cursor rests on it. The stylesheet keys the look rules
/// on these three attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ControlFace {
    /// The variant, as the `data-control` attribute names it.
    pub variant: &'static str,
    /// The variant's kind or look, as `data-control-kind` names it.
    pub kind: Option<&'static str>,
    /// The variant's tone, as `data-control-tone` names it.
    pub tone: Option<&'static str>,
    /// Whether the control is the picked one of its set.
    pub current: bool,
    /// Whether the keyboard cursor rests on the control.
    pub cursor: bool,
}

impl ControlFace {
    /// The face's attributes, followed by the consumer's own hooks.
    pub(super) fn attrs(self, extra: Vec<Attribute>) -> Vec<Attribute> {
        let mut attrs = vec![Attribute::new("data-control", self.variant, None, false)];
        if let Some(kind) = self.kind {
            attrs.push(Attribute::new("data-control-kind", kind, None, false));
        }
        if let Some(tone) = self.tone {
            attrs.push(Attribute::new("data-control-tone", tone, None, false));
        }
        if self.current {
            attrs.push(Attribute::new("data-control-current", "", None, false));
        }
        if self.cursor {
            attrs.push(Attribute::new("data-control-cursor", "", None, false));
        }
        attrs.extend(extra);
        attrs
    }
}

/// A control's press (`onclick`): a disabled control takes none — blitz-dom
/// dispatches Click on a disabled target, so the handler returns before the
/// activation — and an enabled one runs `onpress`.
pub(super) fn press(disabled: bool, onpress: Option<Callback<()>>) {
    if disabled {
        return;
    }
    press_now(onpress);
}

/// A press that reports the Shift state it was made with: a stepper's press
/// steps by ten when Shift is held. A disabled control takes none.
pub(super) fn press_shifted(disabled: bool, onpress: Callback<bool>, shift: bool) {
    if disabled {
        return;
    }
    onpress.call(shift);
}

/// A press on a control that has no disabled state.
pub(super) fn press_now(onpress: Option<Callback<()>>) {
    if let Some(onpress) = onpress {
        onpress.call(());
    }
}

#[cfg(test)]
mod tests;
