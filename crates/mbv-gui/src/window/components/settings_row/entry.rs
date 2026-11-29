//! The Settings entry row (`gui-component-architecture` design D1, D2, D10): one
//! activatable row of a Settings section — the label, an optional choice mark or
//! leading glyph, and an optional trailing value, in the one row look every
//! section paints: 36 px inside the card that holds it, with no side padding of
//! its own. A press reports its entry's id, which the section's press handler
//! resolves.
//!
//! The row paints through CONTROL BASE's row control, so the entry shares the
//! window's one press, hover, focus, and disabled look. Its disabled fact paints
//! the unavailable look and takes no press: a device with no endpoint is not
//! routable, so its row activates nothing.
//!
//! A row that paints the cursor reveals itself, the port of the screen's
//! `scrollIntoView` (D15).

use dioxus_native::prelude::*;

use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::row::{Row, RowLead, RowLook, RowState};

/// A leading glyph on an entry row: the Sessions Refresh icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsEntryLead {
    /// The glyph.
    pub glyph: ControlGlyph,
    /// Whether the glyph spins: a refresh in flight.
    pub spin: bool,
}

/// One entry row, as data.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsEntryData {
    /// The entry's id, which the press handler and the cursor fact read.
    pub id: String,
    /// The row's label.
    pub label: String,
    /// The right-side value text, if any.
    pub trailing: Option<String>,
    /// A choice mark: checked, unchecked, or absent.
    pub marked: Option<bool>,
    /// A glyph painted before the label, if any.
    pub leading: Option<SettingsEntryLead>,
    /// Whether the row activates nothing (a device with no endpoint).
    pub disabled: bool,
    /// Whether the row indents under its group header.
    pub indent: bool,
    /// Whether the content cursor rests on this row while the content pane holds
    /// the keyboard.
    pub cursor: bool,
    /// A press on the row: the entry's id.
    pub onpress: Callback<String>,
}

impl SettingsEntryData {
    /// The row for entry `id`, in every other way the card's own.
    pub fn new(id: impl Into<String>, label: impl Into<String>, onpress: Callback<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            trailing: None,
            marked: None,
            leading: None,
            disabled: false,
            indent: false,
            cursor: false,
            onpress,
        }
    }

    /// The row with its trailing value.
    #[must_use]
    pub fn trailing(mut self, trailing: impl Into<String>) -> Self {
        self.trailing = Some(trailing.into());
        self
    }

    /// The row with its choice mark.
    #[must_use]
    pub fn marked(mut self, marked: bool) -> Self {
        self.marked = Some(marked);
        self
    }

    /// The row with its leading glyph.
    #[must_use]
    pub fn leading(mut self, leading: SettingsEntryLead) -> Self {
        self.leading = Some(leading);
        self
    }

    /// The row with its disabled fact.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The row with its indent fact.
    #[must_use]
    pub fn indent(mut self, indent: bool) -> Self {
        self.indent = indent;
        self
    }

    /// The row with its cursor fact.
    #[must_use]
    pub fn cursor(mut self, cursor: bool) -> Self {
        self.cursor = cursor;
        self
    }
}

/// The row's press: the consumer's act, at the row's own id.
fn entry_press(id: String, onpress: Callback<String>) -> Callback<()> {
    Callback::new(move |()| onpress.call(id.clone()))
}

/// The props of the entry row.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct SettingsEntryRowProps {
    /// The row's content.
    pub data: SettingsEntryData,
}

/// The one entry row.
#[component]
pub fn SettingsEntryRow(props: SettingsEntryRowProps) -> Element {
    let data = props.data;
    let onpress = entry_press(data.id.clone(), data.onpress);
    let lead = match (data.marked, data.leading) {
        (Some(checked), _) => Some(RowLead::Mark { checked }),
        (None, Some(leading)) => Some(RowLead::Glyph {
            glyph: leading.glyph,
            spin: leading.spin,
        }),
        (None, None) => None,
    };
    let mut attrs = vec![Attribute::new("data-settings-entry", data.id, None, false)];
    if data.cursor {
        attrs.push(Attribute::new("data-settings-cursor", "", None, false));
    }
    rsx! {
        Row {
            label: data.label,
            look: RowLook::Entry,
            lead,
            trailing: data.trailing,
            state: RowState {
                current: data.marked == Some(true),
                cursor: data.cursor,
            },
            disabled: data.disabled,
            indent: data.indent,
            onpress: Some(onpress),
            attrs,
        }
    }
}

#[cfg(test)]
mod tests;
