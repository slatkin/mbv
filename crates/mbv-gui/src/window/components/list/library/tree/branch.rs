//! TREE's branch row (change `tree-list-visual-hierarchy` design D1, D2, D7): a
//! tree list's expandable row inside a well — a Music album, a Shows season. It
//! paints one 30 px line of the well: a strip in the level's own fill, holding
//! the well's segment, and inside the segment the row's button, whose 14 px
//! insets and 10 px gap place the Branch swatch, the title, and the facts on
//! that one line, so a branch reads as one chip in the well.
//!
//! The open state reads from the title alone: an open branch paints
//! `--canvas-heading` at weight 500, a closed one `--canvas-text` at 400, and
//! the row paints no chevron of its own. No rail, no divider, and no line sits
//! anywhere on the row: depth reads from the well the row sits in and the inset
//! it starts at, never from a guide.
//!
//! Every fact the row paints is data: the neutral row the core minted, the
//! window's row state, and the facts of [`TreeExtra::Item`] — the swatch
//! position the row build counts from the frame's branch rows under the row's
//! root, so a filter reaches the paint without a second walk and leaves every
//! swatch where it was, the row's place in its well run, and the inset its root
//! starts at. The fill lives on the hover host as `--row-fill` (gui-row-hover-
//! actions design D2) and the row button carries it too, because the button is
//! the box the shared hover veil is painted on: the fill sits under the veil
//! rather than over the button, so a hovered branch keeps the veil it always
//! had.
//!
//! The tree level paints the row through its sealed `paint_row` hook, so the
//! shared row host carries no tree look.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowCellsFrame, GuiRowKey,
};
use crate::window::components::list::ListRow;
use crate::window::components::list::host::{
    face_class, paints_actions, row_fill, row_host_style, row_markers, trail_class,
};
use crate::window::components::list::row::{LevelRow, WellEdge};
use crate::window::swatch::{swatch_index, swatch_var};
use crate::window::theme::{EfToken, canvas_var, ef_var};
use crate::window::truncate::{TextStyle, Truncate};

use super::geometry::{SWATCH_PX, TREE_BRANCH_ROW_HEIGHT, TREE_INSET_PX};
use super::{TreeExtra, indent_px, well_edge_mark};

/// The row's side padding, in logical pixels (design D2, D7): the well's own
/// 14 px inset, the edge a band's label and a root's content start at.
const SEGMENT_PADDING_PX: f32 = TREE_INSET_PX;

/// The gap between the row's parts, in logical pixels (design D2, D7): the
/// swatch's side of the title, and the title's side of the facts.
const SEGMENT_GAP_PX: f32 = 10.0;

/// The Branch swatch's corner radius, in logical pixels (design D2, D7): the
/// mockup's 3 px rounded square.
const SWATCH_RADIUS_PX: f32 = 3.0;

/// The branch title's font size, in CSS pixels (design D2, D7): the well's own
/// 13 px, one step under the level-1 title.
const TITLE_FONT_PX: f32 = 13.0;

/// The facts line's font size, in CSS pixels (design D2, D7): the tree's mono
/// 11 px, the size a root's meta reads at.
const FACTS_FONT_PX: f32 = 11.0;

/// The facts line's share of the row (design D2, D7): the shared trail class
/// holds the line at its content width, and these properties let it give way
/// instead — it shrinks and stops at half the row's line, so the title keeps the
/// other half and a long facts line is cut with an ellipsis rather than painted
/// past the well's edge.
const FACTS_FLEX_CSS: &str = "flex-shrink: 1; min-width: 0; max-width: 50%;";

/// The open branch title's weight (design D7): the brief's brighter, heavier
/// open title. A closed branch keeps the rest weight.
const OPEN_TITLE_WEIGHT: f32 = 500.0;

/// A closed branch title's weight (design D7).
const REST_TITLE_WEIGHT: f32 = 400.0;

/// The well's own padding under its last row, in logical pixels (design D2, D7):
/// the 4 px of well fill under the row's line. The strip keeps the next 4 px of
/// its own fill, so the well closes on its lower surface rather than on its
/// last row.
const WELL_FLOOR_PAD_PX: f32 = 4.0;

/// The branch row: the strip, the well's segment, and the row's swatch, title,
/// and facts on one line, in the hover host.
pub(super) fn branch(paint: &LevelRow<'_, TreeExtra>) -> Element {
    let row = paint.row;
    let state = paint.state;
    let handlers = paint.handlers;
    let mut reveal = paint.reveal;
    let actions = paint.actions.clone();
    let open = state.open == Some(true);

    // The row's fill (design D3, D7): the well's fill at rest, the shared fill
    // precedence otherwise. It lives on the host as `--row-fill`, so the row
    // button and the hover controls that cover its trailing end paint the same
    // fill.
    let fill = row_fill(state, true);
    let host_style = row_host_style(&fill, 0.0);

    // The strip (design D7): the level's fill around the well, the well's gaps
    // inside the row's own height, and the row's inset, which is where the well
    // starts. The gaps the well leaves below its last row are the well's, so the
    // strip keeps only the 4 px under them.
    let well = well_edge(row);
    let floor = well_floor_pad(well);
    let strip_style = format!(
        "height: 100%; box-sizing: border-box; padding: {}px 0 {}px {}px; background: {};",
        well.top_gap(),
        well.bottom_gap() - floor,
        indent_px(row),
        ef_var(EfToken::Bg0)
    );

    // The well's segment (design D7): the well's fill and the row's own line,
    // which the padding under the well's last row lengthens.
    let segment_style = format!(
        "height: {}px; box-sizing: border-box; background: {};",
        TREE_BRANCH_ROW_HEIGHT + floor,
        ef_var(EfToken::BgDim)
    );

    // The row button (design D2, D7): the segment's insets and gap on the button
    // itself, so the fill and the veil over it span the whole segment. One line:
    // the swatch, the title, then the facts.
    let button_style = format!(
        "height: 100%; box-sizing: border-box; padding: 0 {SEGMENT_PADDING_PX}px; gap: {SEGMENT_GAP_PX}px; border: 0; border-radius: 0; text-align: left; font-size: {TITLE_FONT_PX}px; cursor: pointer; background: var(--row-fill);"
    );

    // The Branch swatch (design D2, D7): the solid colour square that tells the
    // row apart from its siblings. It carries the `data-tree-swatch` hook with
    // the swatch number and loads nothing.
    let sibling = sibling(row);
    let swatch = swatch_var(sibling);
    let swatch_mark = (swatch_index(sibling) + 1).to_string();

    // The title's look (design D7): the open state is the tone and the weight
    // alone. A branch carries no play state.
    let title_tone = canvas_var(if open { "heading" } else { "text" });
    let title_weight = if open {
        OPEN_TITLE_WEIGHT
    } else {
        REST_TITLE_WEIGHT
    };
    let title_css = format!("color: {title_tone}; font-weight: {title_weight};");

    // The facts (design D2, D7): the row's one facts line at the row's right
    // end, in the well's mono grey, and it steps aside for the row's hover
    // control as every row's trailing text does. The title keeps priority over
    // it, so the line is cut with an ellipsis at the width it is given.
    let facts = facts_line(&row.cells, open);
    let facts_class = trail_class(paints_actions(&row.hover_actions));
    let facts_style = format!(
        "font-size: {FACTS_FONT_PX}px; color: {}; {FACTS_FLEX_CSS}",
        ef_var(EfToken::Grey0)
    );

    let press = handlers.press;
    let double = handlers.double;
    let context = handlers.context;
    let row_class = face_class(row.expandable);
    rsx! {
        div {
            style: "{strip_style}",
            div {
                style: "{segment_style}",
                "data-tree-well": well_edge_mark(well),
                div {
                    class: "row-hover-host row-hover-row",
                    style: "{host_style}",
                    button {
                        "type": "button",
                        class: "{row_class}",
                        style: "{button_style}",
                        onclick: move |event: MouseEvent| press.call(event),
                        ondoubleclick: move |_| double.call(()),
                        oncontextmenu: move |event: MouseEvent| context.call(event),
                        onmounted: move |event: Event<MountedData>| reveal.set(Some(event)),
                        ..row_markers(row, state),
                        span {
                            class: "flex-none",
                            style: "width: {SWATCH_PX}px; height: {SWATCH_PX}px; border-radius: {SWATCH_RADIUS_PX}px; background: {swatch};",
                            "data-tree-swatch": "{swatch_mark}",
                        }
                        Truncate {
                            text: row.cells.title.clone(),
                            class: "min-w-0 flex-1",
                            css: title_css,
                            style: TextStyle::sans(TITLE_FONT_PX, title_weight),
                            attrs: vec![Attribute::new("data-list-title", "", None, false)],
                        }
                        if !facts.is_empty() {
                            Truncate {
                                text: facts.clone(),
                                class: "{facts_class}",
                                css: "{facts_style}",
                                style: TextStyle::mono(FACTS_FONT_PX, 400.0),
                                attrs: vec![Attribute::new(
                                    "data-list-facts",
                                    facts.clone(),
                                    None,
                                    false,
                                )],
                            }
                        }
                    }
                    {actions}
                }
            }
        }
    }
}

/// The row's swatch position (design D4): the frame count the row build wrote,
/// or 0 on a row that carries none.
fn sibling(row: &ListRow<GuiRowKey, TreeExtra>) -> usize {
    match &row.extra {
        TreeExtra::Item {
            sibling: Some(sibling),
            ..
        } => *sibling,
        TreeExtra::None | TreeExtra::Item { .. } | TreeExtra::Rename { .. } => 0,
    }
}

/// The row's place in its painted well run (design D7, D8): the row's own edge
/// fact, or `Only` on a row that carries none — a run of the row alone.
fn well_edge(row: &ListRow<GuiRowKey, TreeExtra>) -> WellEdge {
    match &row.extra {
        TreeExtra::Item {
            well: Some(well), ..
        } => *well,
        TreeExtra::None | TreeExtra::Item { .. } | TreeExtra::Rename { .. } => WellEdge::Only,
    }
}

/// The well's padding under the row, in logical pixels (design D2, D7): the
/// floor padding on the last row of a run, and nothing on the rows above it.
fn well_floor_pad(edge: WellEdge) -> f32 {
    match edge {
        WellEdge::Only | WellEdge::Last => WELL_FLOOR_PAD_PX,
        WellEdge::First | WellEdge::Middle => 0.0,
    }
}

/// The row's facts line (design D5): the subtitle, then the typed facts joined
/// into one plain line, whose time shows only while the row is open. The frame's count and time
/// segments touch — the count's text ends where the time begins — so a time
/// segment that follows text directly takes the line's ` · ` separator.
fn facts_line(cells: &GuiRowCellsFrame, open: bool) -> String {
    let mut parts: Vec<String> = cells
        .subtitle
        .iter()
        .filter(|text| !text.is_empty())
        .cloned()
        .collect();
    let facts = facts_text(
        cells
            .facts
            .iter()
            .filter(|segment| open || segment.kind != GuiMetaKindFrame::Time),
    );
    if !facts.is_empty() {
        parts.push(facts);
    }
    parts.join(" · ")
}

/// The typed facts as one string: each segment's text in order, with the line's
/// ` · ` separator before a time segment that touches the text before it.
fn facts_text<'a>(segments: impl Iterator<Item = &'a GuiMetaSegmentFrame>) -> String {
    let mut line = String::new();
    for segment in segments {
        if segment.text.is_empty() {
            continue;
        }
        if segment.kind == GuiMetaKindFrame::Time && !line.is_empty() && !line.ends_with(' ') {
            line.push_str(" · ");
        }
        line.push_str(&segment.text);
    }
    line
}
