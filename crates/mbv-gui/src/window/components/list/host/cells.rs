//! LIST BASE's cell layout (design D3): the row's primary and secondary labels,
//! its typed facts, its number cell, and its trailing text. The row host paints
//! one of the two shared layouts by role: the top-level layout (a title over its
//! subtitle and facts) and the nested leaf layout (a number, a mono title, a
//! runtime). The branch row's own cells live in [`super::branch`].
//!
//! The type looks are the window's one tree-row look (`tree_row`): a top-level
//! and parent title paint the sans face at [`TREE_ROW_FONT_PX`], a leaf title
//! the mono face at [`LEAF_ROW_FONT_PX`], and a leaf label measures inside the
//! same wrapper. The paint and the measure stay one number.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{
    GuiFactColumn, GuiHomeRowStateFrame, GuiMetaSegmentFrame, GuiRowCellsFrame,
};
use crate::window::components::list::row::FactColumnCell;
use crate::window::components::play_mark::RowPlay;
use crate::window::components::tree_row::{LEAF_ROW_FONT_PX, TREE_ROW_FONT_PX, leaf_label_css};
use crate::window::components::typed_text::{TypedText, kind_name, segment_style};
use crate::window::truncate::{TextStyle, Truncate, text_width};

/// The subtitle's and the facts' font size, in CSS pixels.
const SMALL_TEXT_PX: f32 = 12.0;

/// The number cell's and the trailing text's font size, in CSS pixels.
const TRAIL_FONT_PX: f32 = 12.0;

/// The number cell's width on a leaf row, in logical pixels.
const NUMBER_CELL_PX: f32 = 18.0;

/// The title's tone and weight: the play state's look on a row that carries
/// one, the level's own tone and weight otherwise.
pub(in crate::window::components::list) fn title(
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
/// one, its typed facts while it carries any, and the Large layout's description
/// line under them. `basis` names the width the block keeps while a Description
/// column takes the row's remaining width (gui-library-first-layout design D8),
/// and `None` keeps its equal share of the row. `description` is the one line
/// the Large layout paints under the block's content (design D9), cut by
/// [`Truncate`] like the title; `None` paints no node at all.
pub(in crate::window::components::list) fn flat_title_block(
    cells: &GuiRowCellsFrame,
    tone: &str,
    weight: f32,
    subtitle_tone: &str,
    basis: Option<f32>,
    description: Option<&str>,
) -> Element {
    let title_css = format!("color: {tone}; font-weight: {weight};");
    let subtitle_css = format!("font-size: {SMALL_TEXT_PX}px; color: {subtitle_tone};");
    let description_css = format!("font-size: {SMALL_TEXT_PX}px; color: var(--canvas-muted);");
    let subtitle = cells.subtitle.clone().filter(|text| !text.is_empty());
    let (class, basis) = match basis {
        Some(basis) => ("flex min-w-0 flex-col", format!(" flex: 0 1 {basis}px;")),
        None => ("flex min-w-0 flex-1 flex-col", String::new()),
    };
    rsx! {
        span {
            class: "{class}",
            style: "gap: 2px;{basis}",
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
            if let Some(description) = description {
                Truncate {
                    text: description.to_owned(),
                    css: description_css,
                    style: TextStyle::sans(SMALL_TEXT_PX, 400.0),
                    attrs: vec![Attribute::new("data-list-description", "", None, false)],
                }
            }
        }
    }
}

/// The leaf row's title: the mono label in its wrapper, which carries the label
/// inset and the mono type the `Truncate` box inside it inherits. A row that
/// carries a play state paints and measures its weight; a row that carries none
/// keeps the leaf label's weight.
pub(in crate::window::components::list) fn leaf_title(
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
            class: "flex min-w-0 flex-1",
            style: leaf_label_css(),
            Truncate {
                text: cells.title.clone(),
                class: "min-w-0 flex-1",
                css,
                style: TextStyle::mono(LEAF_ROW_FONT_PX, weight),
                attrs: vec![Attribute::new("data-list-title", "", None, false)],
            }
        }
    }
}

/// A leaf row's number cell: the right-aligned ordinal before the title.
pub(in crate::window::components::list) fn number_cell(
    cells: &GuiRowCellsFrame,
) -> Option<Element> {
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
pub(in crate::window::components::list) fn trail_class(paints_actions: bool) -> &'static str {
    if paints_actions {
        "row-hover-trail flex-none font-mono tabular-nums"
    } else {
        "flex-none font-mono tabular-nums"
    }
}

/// A plain trailing text: the value at the row's tone.
pub(in crate::window::components::list) fn plain_trail(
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

/// The width of a trailing text in CSS pixels, at the style [`plain_trail`]
/// paints it in: a row that keeps its trailing text beside its hover controls
/// reads it to place them clear of the text.
pub(in crate::window::components::list) fn trail_width(text: &str) -> f32 {
    text_width(text, &TextStyle::mono(TRAIL_FONT_PX, 400.0))
}

/// One visible Fact column's cell (gui-library-first-layout design D8): the box
/// the column paints at its width, with the row's typed value when it carries
/// one. An empty cell paints the same box, so a list's columns align down the
/// rows. The description column takes the row's remaining width at its minimum,
/// and every other column keeps its fixed width; the value paints through
/// [`Truncate`], so a value too long for its column ends in `…` instead of
/// bleeding into the next one.
pub(in crate::window::components::list) fn fact_cell(cell: &FactColumnCell) -> Element {
    let column = cell.column;
    let width = column.width;
    let sizing = if column.is_flexible() {
        format!("flex: 1 1 {width}px; min-width: {width}px;")
    } else {
        format!("flex: 0 0 {width}px; width: {width}px; min-width: {width}px;")
    };
    let style = format!(
        "font-size: {SMALL_TEXT_PX}px; color: var(--canvas-muted); white-space: nowrap; {sizing}"
    );
    let name = fact_column_name(column.kind);
    rsx! {
        span {
            class: "flex items-center overflow-hidden",
            style: "{style}",
            "data-list-fact-column": name,
            if let Some(value) = cell.value.as_ref() {
                Truncate {
                    text: value.text.clone(),
                    class: "min-w-0 flex-1".to_owned(),
                    css: segment_style(value, true),
                    style: TextStyle::sans(SMALL_TEXT_PX, 400.0),
                    attrs: vec![Attribute::new(
                        "data-meta-kind",
                        kind_name(value.kind),
                        None,
                        false,
                    )],
                }
            }
        }
    }
}

/// A Fact column's name in the painted structure (design D8): the marker the
/// structure tests and the stylesheet read.
fn fact_column_name(kind: GuiFactColumn) -> &'static str {
    match kind {
        GuiFactColumn::Year => "year",
        GuiFactColumn::Date => "date",
        GuiFactColumn::Runtime => "runtime",
        GuiFactColumn::Duration => "duration",
        GuiFactColumn::Genre => "genre",
        GuiFactColumn::Narrator => "narrator",
        GuiFactColumn::Description => "description",
        GuiFactColumn::Trailing => "trailing",
    }
}
