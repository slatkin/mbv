//! LIST BASE's cell layout (design D3): the row's primary and secondary labels,
//! its typed facts, and its trailing text. The row host paints
//! one of the two shared layouts by role: the top-level layout (a title over its
//! subtitle and facts) and the nested leaf layout (a leaf title and a runtime).
//! The branch row's own cells live in [`super::branch`], and a tree leaf's index
//! in its own painter.
//!
//! The type looks are the one type scale (D1 of `gui-ui-refresh`): a title
//! paints a body role, its subtitle, its facts, and its description the small
//! prose role, and its trailing text the small number role. Each one measures
//! with the role it paints, so the paint and the measure stay one value.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{
    GuiFactColumn, GuiHomeRowStateFrame, GuiMetaSegmentFrame, GuiRowCellsFrame,
};
use crate::window::components::list::row::FactColumnCell;
use crate::window::components::play_mark::RowPlay;
use crate::window::components::tree_row::leaf_label_css;
use crate::window::components::typed_text::{TypedText, kind_name, segment_style};
use crate::window::theme::{EfToken, ef_var};
use crate::window::tokens::TypeRole;
use crate::window::truncate::{Truncate, text_width};

/// A row's text tone (design D3 of `gui-ui-refresh`): the row's own tone at
/// rest, and the primary text on a selected row, whose blue fill drops grey2 and
/// every data-type hue under 4.5:1.
pub(in crate::window::components::list) fn row_ink(selected: bool, rest: &str) -> &str {
    if selected { ef_var(EfToken::Fg) } else { rest }
}

/// The title's tone and weight: the play state's look on a row that carries
/// one, the level's own tone and weight otherwise, and the primary text on a
/// selected row (design D3 of `gui-ui-refresh`).
pub(in crate::window::components::list) fn title(
    play: Option<&GuiHomeRowStateFrame>,
    level_tone: &str,
    level_weight: f32,
    selected: bool,
) -> (String, f32) {
    let (tone, weight) = match play {
        Some(play) => {
            let play = RowPlay::of_row(play);
            (play.title_tone(), play.title_weight())
        }
        None => (level_tone, level_weight),
    };
    (row_ink(selected, tone).to_owned(), weight)
}

/// The role a row's title paints (D1 of `gui-ui-refresh`): the scale's semibold
/// body at the unplayed weight, its medium body at a row's own weight, and its
/// plain body at the played one. The paint and the measure both take it, so a
/// cut lands where the paint shows it.
pub(in crate::window::components::list) fn title_role(weight: f32) -> TypeRole {
    if weight >= 600.0 {
        TypeRole::BodyStrong
    } else if weight >= 500.0 {
        TypeRole::BodyMedium
    } else {
        TypeRole::Body
    }
}

/// The top-level row's title block: the title, its subtitle while it carries
/// one, its typed facts while it carries any, and the Large layout's description
/// line under them. `basis` names the width the block keeps while a Description
/// column takes the row's remaining width (gui-library-first-layout design D8),
/// and `None` keeps its equal share of the row. `description` is the one line
/// the Large layout paints under the block's content (design D9), cut by
/// [`Truncate`] like the title; `None` paints no node at all. `selected` is the
/// window's selection of the row, which paints its secondary text and its typed
/// facts in the primary text (design D3 of `gui-ui-refresh`).
pub(in crate::window::components::list) fn flat_title_block(
    cells: &GuiRowCellsFrame,
    tone: &str,
    weight: f32,
    subtitle_tone: &str,
    basis: Option<f32>,
    description: Option<&str>,
    selected: bool,
) -> Element {
    let role = title_role(weight);
    let title_css = format!("{} color: {tone};", role.css());
    let subtitle_css = format!(
        "{} color: {};",
        TypeRole::SmallProse.css(),
        row_ink(selected, subtitle_tone)
    );
    let description_css = format!(
        "{} color: {};",
        TypeRole::SmallProse.css(),
        row_ink(selected, "var(--canvas-muted)")
    );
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
                style: role.text_style(),
                attrs: vec![Attribute::new("data-list-title", "", None, false)],
            }
            if let Some(subtitle) = subtitle {
                Truncate {
                    text: subtitle,
                    css: subtitle_css,
                    style: TypeRole::SmallProse.text_style(),
                    attrs: vec![Attribute::new("data-list-subtitle", "", None, false)],
                }
            }
            if !cells.facts.is_empty() {
                span {
                    "data-list-facts": "",
                    TypedText { segments: cells.facts.clone(), repeat: true, selected }
                }
            }
            if let Some(description) = description {
                Truncate {
                    text: description.to_owned(),
                    css: description_css,
                    style: TypeRole::SmallProse.text_style(),
                    attrs: vec![Attribute::new("data-list-description", "", None, false)],
                }
            }
        }
    }
}

/// The leaf row's title: the label in its wrapper, which carries the label inset
/// and the role the `Truncate` box inside it inherits. A row that carries a play
/// state paints and measures its own role; a row that carries none keeps the
/// leaf label's role.
pub(in crate::window::components::list) fn leaf_title(
    cells: &GuiRowCellsFrame,
    tone: &str,
    weight: f32,
    carried: bool,
) -> Element {
    let role = title_role(weight);
    let css = if carried {
        format!("{} color: {tone};", role.css())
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
                style: role.text_style(),
                attrs: vec![Attribute::new("data-list-title", "", None, false)],
            }
        }
    }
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

/// A plain trailing text: the value at the row's tone, in the small number role.
pub(in crate::window::components::list) fn plain_trail(
    trailing: Option<&GuiMetaSegmentFrame>,
    tone: &str,
    class: &'static str,
) -> Option<Element> {
    let trailing = trailing.filter(|trailing| !trailing.text.is_empty())?;
    let text = trailing.text.clone();
    let style = format!("{} color: {tone};", TypeRole::SmallNumber.css());
    Some(rsx! {
        span {
            class: "{class}",
            style: "{style}",
            "data-list-trailing": "{text}",
            "{text}"
        }
    })
}

/// The width of a trailing text in CSS pixels, at the style [`plain_trail`]
/// paints it in: a row that keeps its trailing text beside its hover controls
/// reads it to place them clear of the text.
pub(in crate::window::components::list) fn trail_width(text: &str) -> f32 {
    text_width(text, &TypeRole::SmallNumber.text_style())
}

/// One visible Fact column's cell (gui-library-first-layout design D8): the box
/// the column paints at its width, with the row's typed value when it carries
/// one. An empty cell paints the same box, so a list's columns align down the
/// rows. The description column takes the row's remaining width at its minimum,
/// and every other column keeps its fixed width; the value paints through
/// [`Truncate`], so a value too long for its column ends in `…` instead of
/// bleeding into the next one. A selected row paints the value and the empty box
/// in the primary text (design D3 of `gui-ui-refresh`).
pub(in crate::window::components::list) fn fact_cell(
    cell: &FactColumnCell,
    selected: bool,
) -> Element {
    let column = cell.column;
    let width = column.width;
    let sizing = if column.is_flexible() {
        format!("flex: 1 1 {width}px; min-width: {width}px;")
    } else {
        format!("flex: 0 0 {width}px; width: {width}px; min-width: {width}px;")
    };
    let style = format!(
        "{} color: {}; white-space: nowrap; {sizing}",
        TypeRole::SmallProse.css(),
        row_ink(selected, "var(--canvas-muted)")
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
                    css: segment_style(value, true, selected),
                    style: TypeRole::SmallProse.text_style(),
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
