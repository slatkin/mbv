//! The Settings level's shared paint (`gui-component-architecture` design D10):
//! the inline styles every row, card, well, and notice reads, and the
//! attributes that key its look in the stylesheet. The level's internals are
//! private to the level, so only a Settings part paints them.
//!
//! Every value is one of the stylesheet's `--settings-*` tokens, and
//! `assets/app.css` sets their values per look at the part's own root. A state
//! token — a row's cursor fill, its divider, a read-only look's padding — is set
//! by the attribute the part paints, so the paint names the state and the
//! stylesheet names the value.

use dioxus_native::prelude::*;

use crate::window::components::settings_row::SettingsInk;
use crate::window::tokens::TypeRole;

/// One setting row's inline style, in `ink`.
pub(super) fn row_style(ink: SettingsInk) -> String {
    format!(
        concat!(
            "display: flex; ",
            "align-items: center; ",
            "justify-content: space-between; ",
            "height: var(--settings-row-height); ",
            "gap: var(--settings-row-gap); ",
            "margin: var(--settings-row-margin); ",
            "padding: var(--settings-row-padding); ",
            "border-radius: var(--settings-row-radius); ",
            "background: var(--settings-row-fill); ",
            "border-bottom: var(--settings-row-border); ",
            "color: {}; ",
            "font-size: var(--settings-row-font-size); ",
            "font-weight: var(--settings-row-font-weight); "
        ),
        ink.css()
    )
}

/// The row's trailing group: its slots, at the row's own gap.
pub(super) fn trail_style() -> &'static str {
    "gap: var(--settings-row-gap);"
}

/// One card's inline style.
pub(super) fn card_style() -> &'static str {
    concat!(
        "display: flex; ",
        "flex-direction: column; ",
        "background: var(--settings-card-fill); ",
        "border: var(--settings-card-border); ",
        "border-radius: var(--settings-card-radius); ",
        "padding: var(--settings-card-padding); ",
        "gap: var(--settings-card-gap); "
    )
}

/// The card's heading band: its gap, and the foot a rows card gives it.
pub(super) fn card_head_style() -> &'static str {
    concat!(
        "gap: var(--settings-card-heading-gap); ",
        "padding-bottom: var(--settings-card-heading-foot); "
    )
}

/// The card's heading text.
pub(super) fn card_heading_style() -> &'static str {
    concat!(
        "margin: 0; ",
        "font-size: var(--settings-card-heading-size); ",
        "font-weight: var(--settings-card-heading-weight); ",
        "color: var(--settings-card-heading-ink); "
    )
}

/// The card's trailing count line.
pub(super) fn card_count_style() -> &'static str {
    concat!(
        "font-size: var(--settings-card-count-size); ",
        "color: var(--settings-card-count-ink); "
    )
}

/// A notice line's inline style: its size and ink, and the foot a refusal
/// line gives it.
pub(super) fn notice_style(ink: SettingsInk, foot: bool) -> String {
    let foot = if foot {
        "padding: 0 0 var(--settings-notice-foot); "
    } else {
        ""
    };
    format!(
        "font-size: var(--settings-notice-size); color: {}; {foot}",
        ink.css()
    )
}

/// A run of action buttons: the card's wrapping run, or a well's end-aligned
/// one.
pub(super) fn actions_style(justify: ActionJustify) -> &'static str {
    match justify {
        ActionJustify::Start => "display: flex; flex-wrap: wrap; gap: var(--settings-actions-gap);",
        ActionJustify::End => {
            "display: flex; justify-content: flex-end; gap: var(--settings-actions-gap);"
        }
    }
}

/// Where a run of actions sits in its host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ActionJustify {
    /// The card's run, in wrapping paint order from the leading edge.
    Start,
    /// A form's own actions, at the trailing edge.
    End,
}

/// A card's footer: the rule over it and the room its actions take.
pub(super) fn footer_style() -> &'static str {
    concat!(
        "padding: var(--settings-card-footer-padding); ",
        "border-top: var(--settings-card-footer-rule); ",
        "gap: var(--settings-actions-gap); "
    )
}

/// A field grid: the two columns of a well's field or value pair.
pub(super) fn well_grid_style() -> &'static str {
    concat!(
        "display: grid; ",
        "grid-template-columns: repeat(2, minmax(0, 1fr)); ",
        "gap: var(--settings-well-grid-gap); "
    )
}

/// A well's read-only value: the caption above the box that names a saved
/// fact.
pub(super) fn well_value_style() -> &'static str {
    concat!(
        "display: flex; ",
        "flex-direction: column; ",
        "gap: var(--settings-well-caption-gap); ",
        "font-size: var(--settings-well-caption-size); ",
        "color: var(--settings-well-caption-ink); "
    )
}

/// A read-only value's box: the small number role where the value is a number
/// or an address, and the small prose role otherwise (D1 of `gui-ui-refresh`).
pub(super) fn well_value_box_style(mono: bool) -> String {
    let value = if mono {
        TypeRole::SmallNumber.css()
    } else {
        TypeRole::SmallProse.css()
    };
    format!(
        concat!(
            "display: flex; ",
            "align-items: center; ",
            "height: var(--settings-well-value-height); ",
            "padding: var(--settings-well-value-padding); ",
            "border: var(--settings-well-value-border); ",
            "border-radius: var(--settings-well-value-radius); ",
            "background: var(--settings-well-value-fill); ",
            "color: var(--settings-card-heading-ink); ",
            "{}"
        ),
        value
    )
}

/// An error line's alert chrome: the raised fill, the destructive edge, and the
/// `ERROR` tag before the message (the Sources mockup).
pub(super) fn alert_style() -> &'static str {
    concat!(
        "display: flex; ",
        "align-items: center; ",
        "padding: var(--settings-alert-padding); ",
        "gap: var(--settings-alert-gap); ",
        "border-radius: var(--settings-alert-radius); ",
        "background: var(--settings-alert-fill); ",
        "border: var(--settings-alert-border); ",
        "color: var(--settings-alert-ink); ",
        "font-size: var(--settings-alert-size); "
    )
}

/// The alert's `ERROR` tag: a label, so it paints the label role (D1 of
/// `gui-ui-refresh`) in the destructive ink.
pub(super) fn alert_tag_style() -> String {
    format!(
        "{} color: var(--settings-alert-tag-ink); ",
        TypeRole::Label.css()
    )
}

/// An entry row's host: the row and an optional action beside it.
pub(super) fn entry_host_style() -> &'static str {
    "display: flex; align-items: center; gap: var(--settings-entry-gap);"
}

/// A run of entry rows: one block of rows packed with no space between them.
pub(super) fn entries_style() -> &'static str {
    "display: flex; flex-direction: column;"
}

/// The choice grid: three equal columns at the level's grid gap.
pub(super) fn choice_grid_style() -> &'static str {
    "display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--settings-grid-gap);"
}

/// The recessed well a form paints in.
pub(super) fn well_style() -> &'static str {
    concat!(
        "display: flex; ",
        "flex-direction: column; ",
        "padding: var(--settings-well-padding); ",
        "gap: var(--settings-well-gap); ",
        "background: var(--settings-well-fill); ",
        "border-radius: var(--settings-well-radius); "
    )
}

/// A well's captioned choice: the caption above the pick, at the form's own
/// type.
pub(super) fn well_caption_style() -> &'static str {
    concat!(
        "display: flex; ",
        "flex-direction: column; ",
        "gap: var(--settings-well-caption-gap); ",
        "font-size: var(--settings-well-caption-size); ",
        "color: var(--settings-well-caption-ink); "
    )
}

/// A well's note: the edit's identity line.
pub(super) fn well_note_style() -> &'static str {
    "font-size: var(--settings-well-note-size);"
}

/// The row's own attributes: its look, its cursor, and its divider, before the
/// consumer's markers.
pub(super) fn row_attrs(row: RowAttrs) -> Vec<Attribute> {
    let mut attrs = vec![
        Attribute::new("data-settings-row", row.look, None, false),
        Attribute::new(
            "data-settings-cursor",
            row.cursor.then_some(""),
            None,
            false,
        ),
        Attribute::new(
            "data-settings-divider",
            row.divider.then_some(""),
            None,
            false,
        ),
    ];
    attrs.extend(row.extra);
    attrs
}

/// The facts [`row_attrs`] paints.
pub(super) struct RowAttrs {
    /// The row's look name.
    pub look: &'static str,
    /// Whether the row paints the keyboard cursor.
    pub cursor: bool,
    /// Whether the row paints its divider.
    pub divider: bool,
    /// The consumer's markers.
    pub extra: Vec<Attribute>,
}
