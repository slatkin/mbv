//! LIST BASE's cell layout (design D3): the row's primary and secondary labels,
//! its typed facts, its number cell, and its trailing text. The row host paints
//! one of the three layouts by role: the top-level layout (a title over its
//! subtitle and facts), the nested parent layout (one title), and the nested leaf
//! layout (a number, a mono title, a runtime).
//!
//! The type looks are the window's one tree-row look (`tree_row`): a top-level
//! and parent title paint the sans face at [`TREE_ROW_FONT_PX`], a leaf title
//! the mono face at [`LEAF_ROW_FONT_PX`], and a leaf label measures inside the
//! same wrapper. The paint and the measure stay one number.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiHomeRowStateFrame, GuiMetaSegmentFrame, GuiRowCellsFrame};
use crate::window::components::play_mark::RowPlay;
use crate::window::components::tree_row::{LEAF_ROW_FONT_PX, TREE_ROW_FONT_PX, leaf_label_css};
use crate::window::components::typed_text::TypedText;
use crate::window::theme::canvas_var;
use crate::window::truncate::{TextStyle, Truncate};

/// The subtitle's and the facts' font size, in CSS pixels.
const SMALL_TEXT_PX: f32 = 12.0;

/// The number cell's and the trailing text's font size, in CSS pixels.
const TRAIL_FONT_PX: f32 = 12.0;

/// The number cell's width on a leaf row, in logical pixels.
const NUMBER_CELL_PX: f32 = 18.0;

/// The title's tone and weight: the play state's look on a row that carries
/// one, the level's own tone and weight otherwise.
pub(super) fn title(
    play: Option<&GuiHomeRowStateFrame>,
    level_tone: &str,
    level_weight: f32,
) -> (String, f32) {
    match play {
        Some(play) => {
            let play = RowPlay::of_row(play);
            (play.title_tone().to_owned(), play.title_weight())
        }
        None => (level_tone.to_owned(), level_weight),
    }
}

/// The top-level row's title block: the title, its subtitle while it carries
/// one, and its typed facts while it carries any.
pub(super) fn flat_title_block(
    cells: &GuiRowCellsFrame,
    tone: &str,
    weight: f32,
    subtitle_tone: &str,
) -> Element {
    let title_css = format!("color: {tone}; font-weight: {weight};");
    let subtitle_css = format!("font-size: {SMALL_TEXT_PX}px; color: {subtitle_tone};");
    let subtitle = cells.subtitle.clone().filter(|text| !text.is_empty());
    rsx! {
        span {
            class: "flex min-w-0 flex-1 flex-col",
            style: "gap: 2px;",
            Truncate {
                text: cells.title.clone(),
                css: title_css,
                style: TextStyle::sans(TREE_ROW_FONT_PX, weight),
                attrs: vec![Attribute::new("data-list-title", "", None, false)],
            }
            if let Some(subtitle) = subtitle {
                Truncate {
                    text: subtitle,
                    css: subtitle_css,
                    style: TextStyle::sans(SMALL_TEXT_PX, 400.0),
                    attrs: vec![Attribute::new("data-list-subtitle", "", None, false)],
                }
            }
            if !cells.facts.is_empty() {
                span {
                    "data-list-facts": "",
                    TypedText { segments: cells.facts.clone(), repeat: true }
                }
            }
        }
    }
}

/// The parent row's title: one sans label that takes the row's remaining width.
pub(super) fn parent_title(cells: &GuiRowCellsFrame, tone: &str, weight: f32) -> Element {
    let css = format!("color: {tone}; font-weight: {weight};");
    rsx! {
        Truncate {
            text: cells.title.clone(),
            class: "min-w-0 flex-1",
            css,
            style: TextStyle::sans(TREE_ROW_FONT_PX, weight),
            attrs: vec![Attribute::new("data-list-title", "", None, false)],
        }
    }
}

/// The leaf row's title: the mono label in its wrapper, which carries the label
/// inset and the mono type the `Truncate` box inside it inherits. A row that
/// carries a play state paints and measures its weight; a row that carries none
/// keeps the leaf label's weight.
pub(super) fn leaf_title(
    cells: &GuiRowCellsFrame,
    tone: &str,
    weight: f32,
    carried: bool,
) -> Element {
    let css = if carried {
        format!("color: {tone}; font-weight: {weight};")
    } else {
        format!("color: {tone};")
    };
    rsx! {
        div {
            class: "min-w-0 flex-1",
            style: leaf_label_css(),
            Truncate {
                text: cells.title.clone(),
                css,
                style: TextStyle::mono(LEAF_ROW_FONT_PX, weight),
                attrs: vec![Attribute::new("data-list-title", "", None, false)],
            }
        }
    }
}

/// A leaf row's number cell: the right-aligned ordinal before the title.
pub(super) fn number_cell(cells: &GuiRowCellsFrame) -> Option<Element> {
    let number = cells.number.as_ref().filter(|number| !number.is_empty())?;
    Some(rsx! {
        span {
            class: "flex flex-none items-center justify-end font-mono tabular-nums",
            style: "width: {NUMBER_CELL_PX}px; font-size: {TRAIL_FONT_PX}px; color: var(--canvas-ordinal);",
            "data-list-number": "{number}",
            "{number}"
        }
    })
}

/// The trailing text's class (design D3): the mono face, plus the trail marker
/// the stylesheet hides while the hover controls cover the text. A row that
/// offers no control keeps the trail visible, so its text never steps aside for
/// nothing.
pub(super) fn trail_class(paints_actions: bool) -> &'static str {
    if paints_actions {
        "row-hover-trail flex-none font-mono tabular-nums"
    } else {
        "flex-none font-mono tabular-nums"
    }
}

/// A plain trailing text: the value at the row's tone.
pub(super) fn plain_trail(
    trailing: Option<&GuiMetaSegmentFrame>,
    tone: &str,
    class: &'static str,
) -> Option<Element> {
    let trailing = trailing.filter(|trailing| !trailing.text.is_empty())?;
    let text = trailing.text.clone();
    Some(rsx! {
        span {
            class: "{class}",
            style: "font-size: {TRAIL_FONT_PX}px; color: {tone};",
            "data-list-trailing": "{text}",
            "{text}"
        }
    })
}

/// A parent row's trailing date: the typed text in its kind's token, at the
/// repeat opacity unless the selection marks the row, and in the muted tone
/// while it does. A play state's trail tone paints the date as plain text in
/// that tone, because a typed segment paints its own kind's colour over any tone
/// the span sets.
pub(super) fn parent_trail(
    trailing: Option<&GuiMetaSegmentFrame>,
    selected: bool,
    class: &'static str,
    tone: Option<&'static str>,
) -> Option<Element> {
    let trailing = trailing.filter(|trailing| !trailing.text.is_empty())?;
    let text = trailing.text.clone();
    if let Some(tone) = tone {
        return Some(rsx! {
            span {
                class: "{class}",
                style: "font-size: {TRAIL_FONT_PX}px; color: {tone};",
                "data-list-trailing": "{text}",
                "{text}"
            }
        });
    }
    let style = if selected {
        format!(
            "font-size: {TRAIL_FONT_PX}px; color: {};",
            canvas_var("muted")
        )
    } else {
        format!("font-size: {TRAIL_FONT_PX}px;")
    };
    let segments = vec![trailing.clone()];
    Some(rsx! {
        span {
            class: "{class}",
            style: "{style}",
            "data-list-trailing": "{text}",
            TypedText { segments, repeat: !selected }
        }
    })
}
