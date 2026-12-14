//! TREE's branch row (design D1, D5, D7; `gui-tree-row-roles`): a tree list's
//! expandable row under a root — a Music album, a Shows season. The row paints
//! the group fill it sits on, the muted rail segment at its left edge, its
//! Branch swatch, the title over its facts line, and the state mark that says
//! whether the row is open. It is the hover host with the shared controls,
//! whose Expand control is the row's own toggle.
//!
//! Every fact the row paints is data: the neutral row the core minted, the
//! window's row state, and the two subtree facts. The swatch position comes
//! from the row's own [`TreeExtra::Item`], which the row build counts from the
//! frame's branch rows under the row's root, so a filter reaches the paint
//! without a second walk and leaves every swatch where it was. The row's fill
//! lives on the hover host as
//! `--row-fill` (gui-row-hover-actions design D2), so the row button and the
//! controls that cover its trailing end paint the same fill, with the shared
//! fill precedence; an open row paints no fill of its own (design D7). The group's last row paints
//! the divider its parent gave up (design D2).
//!
//! The tree level paints the row through its sealed `paint_row` hook, so the
//! shared row host carries no tree look.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowCellsFrame, GuiRowKey,
};
use crate::window::components::list::ListRow;
use crate::window::components::list::host::{
    ROW_DIVIDER_PX, ROW_PADDING_PX, face_class, paints_actions, row_fill, row_host_style,
    row_markers, tail_border,
};
use crate::window::components::list::row::LevelRow;
use crate::window::components::tree_rail::{RailTone, TreeRail};
use crate::window::components::tree_row::TREE_ROW_FONT_PX;
use crate::window::icons::{ChevronDown, ChevronRight};
use crate::window::swatch::{swatch_index, swatch_var};
use crate::window::theme::{EfToken, canvas_var, ef_var};
use crate::window::truncate::{TextStyle, Truncate};

use super::TreeExtra;
use super::geometry::SWATCH_PX;

/// The Branch swatch's left edge in the row box, in logical pixels (design D5):
/// the mockup's 20 px inset, which clears the 3 px group rail the row paints at
/// its left edge.
pub(super) const SWATCH_X: f32 = 20.0;

/// The Branch swatch's corner radius, in logical pixels (design D4): the
/// brief's 4 px rounded square.
const SWATCH_RADIUS_PX: f32 = 4.0;

/// The gap between the Branch swatch and the text column, in logical pixels
/// (design D5): the mockup's 12 px.
const SWATCH_TEXT_GAP_PX: f32 = 12.0;

/// The facts line's font size, in CSS pixels (design D5): the brief's mono
/// 11 px secondary line.
const FACTS_FONT_PX: f32 = 11.0;

/// The state mark's glyph size, in CSS pixels (design D5): the brief's 14 px
/// chevron.
const MARK_PX: u16 = 14;

/// The open branch title's weight (design D7): the brief's brighter, heavier
/// open title. A closed branch keeps the rest weight.
const OPEN_TITLE_WEIGHT: f32 = 500.0;

/// A closed branch title's weight (design D7).
const REST_TITLE_WEIGHT: f32 = 400.0;

/// The branch row: the group's fill and rail, the Branch swatch, the title over
/// its facts line, and the state mark, in the hover host.
pub(super) fn branch(paint: &LevelRow<'_, TreeExtra>) -> Element {
    let row = paint.row;
    let state = paint.state;
    let subtree = paint.subtree;
    let handlers = paint.handlers;
    let mut reveal = paint.reveal;
    let actions = paint.actions.clone();
    let open = state.open == Some(true);

    // The row's fill (design D7): the shared nested fill's own precedence; an
    // open row takes none of its own. The fill lives on the host as
    // `--row-fill` (gui-row-hover-actions design D2), so the row button and the
    // hover controls that cover its trailing end paint the same fill.
    let fill = row_fill(state, true);

    // The row box (design D5): the swatch's left inset over the rail, the 12 px
    // text gap, the square corners, and the 1 px divider under the group's last
    // row, which the open root gave up (design D2).
    let divider = if subtree.tail { ROW_DIVIDER_PX } else { 0.0 };
    let border = tail_border(subtree);
    let row_style = format!(
        "height: 100%; box-sizing: border-box; padding: 0 {ROW_PADDING_PX}px; padding-left: {SWATCH_X}px; gap: {SWATCH_TEXT_GAP_PX}px; border: 0; {border} border-radius: 0; text-align: left; font-size: {TREE_ROW_FONT_PX}px; cursor: pointer; background: var(--row-fill);"
    );

    // The Branch swatch (design D4): the flat colour square that tells the row
    // apart from its siblings. It carries the `data-tree-swatch` hook with the
    // swatch number and loads nothing.
    let sibling = sibling(row);
    let swatch = swatch_var(sibling);
    let swatch_mark = (swatch_index(sibling) + 1).to_string();

    // The title's look (design D7): an open row paints the brighter heading
    // tone at the open weight. A branch carries no play state.
    let title_tone = canvas_var(if open { "heading" } else { "text" });
    let title_weight = if open {
        OPEN_TITLE_WEIGHT
    } else {
        REST_TITLE_WEIGHT
    };
    let title_css = format!("color: {title_tone}; font-weight: {title_weight};");
    let facts = facts_line(&row.cells, open);
    let facts_style = format!(
        "font-size: {FACTS_FONT_PX}px; color: {};",
        ef_var(EfToken::Grey0)
    );
    let mark = row
        .expandable
        .then(|| state_mark(open, paints_actions(&row.hover_actions)));

    let press = handlers.press;
    let double = handlers.double;
    let context = handlers.context;
    let row_class = face_class(row.expandable);
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{row_host_style(&fill, divider)}",
            button {
                "type": "button",
                class: "{row_class}",
                style: "{row_style}",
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
                div {
                    class: "flex min-w-0 flex-1 flex-col",
                    style: "gap: 2px;",
                    Truncate {
                        text: row.cells.title.clone(),
                        class: "min-w-0 flex-1",
                        css: title_css,
                        style: TextStyle::sans(TREE_ROW_FONT_PX, title_weight),
                        attrs: vec![Attribute::new("data-list-title", "", None, false)],
                    }
                    if !facts.is_empty() {
                        Truncate {
                            text: facts.clone(),
                            css: facts_style,
                            style: TextStyle::mono(FACTS_FONT_PX, REST_TITLE_WEIGHT),
                            attrs: vec![Attribute::new(
                                "data-list-facts",
                                facts.clone(),
                                None,
                                false,
                            )],
                        }
                    }
                }
                if let Some(mark) = mark {
                    {mark}
                }
                TreeRail { tone: RailTone::Group }
            }
            {actions}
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

/// The state mark (design D5): the chevron that names the row's open state, in
/// the mark tone of that state. It carries `row-hover-trail` while the hover
/// controls cover the trailing end, so it hides with the trail, and it is never
/// a press target.
fn state_mark(open: bool, paints_controls: bool) -> Element {
    let (glyph, tone) = if open {
        (
            rsx! { ChevronDown { size: MARK_PX, color: canvas_var("tree-rail") } },
            canvas_var("tree-rail"),
        )
    } else {
        (
            rsx! { ChevronRight { size: MARK_PX, color: canvas_var("muted") } },
            canvas_var("muted"),
        )
    };
    let class = if paints_controls {
        "pointer-events-none row-hover-trail flex-none"
    } else {
        "pointer-events-none flex-none"
    };
    rsx! {
        span {
            class: "{class}",
            style: "display: flex; align-items: center; color: {tone};",
            {glyph}
        }
    }
}
