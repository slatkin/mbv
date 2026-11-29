//! LIST BASE's leaf row (design D1, D3, D7; `gui-tree-row-roles`): a tree
//! list's terminal row under a root — a Music track, a Shows episode, a
//! Playlists item. The row paints one segment of its parent's leaf well: an
//! outer strip in the group fill with the muted rail at its left edge, and the
//! recessed well segment inside the strip, whose rounded corners, top shade, and
//! bottom lip are the solid depth cues the brief's inner shadow falls back to
//! (design D3, R1). The well segment is the hover host, so the pointer look
//! lands on the row's own 28 px button.
//!
//! Every fact the row paints is data: the neutral row the core minted, the
//! window's [`RowState`], and the two subtree facts. The leaf's place in its
//! run comes from the row's own [`TreeRowFacts::Leaf`], so the well's gaps, its
//! corners, and its edge lines reach the paint without a second walk. The
//! strip's height is the viewport's: it already holds the well's gaps
//! ([`RowHeights`](super::super::viewport::RowHeights)), and the strip fills it
//! with `box-sizing: border-box`, so the tail divider never changes the row
//! height.
//!
//! A row that carries a play state derives its look from [`RowPlay`] and paints
//! the one trailing cluster the hover controls hide together; a row that
//! carries none paints the bare duration. The group's last row paints the
//! divider its parent gave up (design D2).

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowKey;
use crate::window::components::list::row::{
    RowExtra, TreeRowFacts, WELL_GAP_BOTTOM_PX, WELL_GAP_TOP_PX, WellEdge,
};
use crate::window::components::list::{ListRow, RowFill, RowState};
use crate::window::components::play_mark::RowPlay;
use crate::window::components::tree_row::{LEAF_ROW_FONT_PX, LEAF_ROW_FONT_WEIGHT};
use crate::window::theme::canvas_var;

use super::branch::SWATCH_X;
use super::cells::{leaf_title, number_cell, plain_trail, title, trail_class};
use super::{
    NESTED_GAP_PX, ROW_DIVIDER_PX, ROW_PADDING_PX, RowHandlers, SubtreeFacts, cluster, face_class,
    paints_actions, row_fill, row_host_style, row_markers, trail_tone,
};

/// The leaf well segment's left edge in the strip, in logical pixels (design
/// D3): it aligns with the Branch swatch's left edge, so a branch and its
/// leaves start their content on one line.
pub(super) const WELL_X: f32 = SWATCH_X;

/// The gap the strip keeps between the well segment and its right edge, in
/// logical pixels (design D3): the well stops short of the list's right edge.
pub(super) const WELL_RIGHT_GAP_PX: f32 = 8.0;

/// The leaf well segment's corner radius, in logical pixels (design D6): the
/// brief's 6 px, on the well's first and last rows' outer corners.
pub(super) const WELL_RADIUS_PX: f32 = 6.0;

/// The height of every 1 px line the leaf well paints: the line between two
/// leaf rows of one well (design D6) and the solid 1 px depth cues on the
/// well's top and bottom edges (design D3).
const WELL_RULE_PX: f32 = 1.0;

/// The leaf row button's height, in logical pixels: the tree leaf's 28 px
/// (`TREE_LEAF_ROW_HEIGHT` in `library/heights.rs`), which the button keeps
/// whatever gaps the strip holds around it.
const LEAF_BUTTON_PX: f32 = 28.0;

/// A nested leaf row: the strip, the well segment, and the row's button inside
/// it. A row that closes an open subtree paints the divider its parent gave up;
/// the group rail follows the row's depth.
pub(super) fn leaf<Extra: RowExtra>(
    row: &ListRow<GuiRowKey, Extra>,
    state: RowState,
    subtree: SubtreeFacts,
    reveal: Signal<Option<Event<MountedData>>>,
    handlers: &RowHandlers,
    actions: Option<Element>,
) -> Element {
    let well = well_edge(row);

    // The strip (design D3): the group's fill, the well's gaps as padding so
    // the row's height holds them, the well's insets, and the 1 px divider
    // under the group's last row, which the open root gave up (design D2).
    let top_gap = match well {
        WellEdge::Only | WellEdge::First => WELL_GAP_TOP_PX,
        WellEdge::Middle | WellEdge::Last => 0.0,
    };
    let bottom_gap = match well {
        WellEdge::Only | WellEdge::Last => WELL_GAP_BOTTOM_PX,
        WellEdge::First | WellEdge::Middle => 0.0,
    };
    let border = if subtree.tail {
        format!("border-bottom: {ROW_DIVIDER_PX}px solid var(--list-row-divider);")
    } else {
        String::new()
    };
    let strip_style = format!(
        "height: 100%; box-sizing: border-box; padding: {top_gap}px {WELL_RIGHT_GAP_PX}px {bottom_gap}px {WELL_X}px; background: var(--list-row-fill-nested); {border}"
    );

    // The well segment (design D3, D6): the well's fill and the rounded
    // corners of the edges the row sits on, square on the inner seams. The
    // edge segments clip their content, so the selection fill and the hover
    // cover take the well's corners too.
    let radii = well_radii(well);
    let clips = well != WellEdge::Middle;
    let segment_style = format!(
        "height: {LEAF_BUTTON_PX}px; box-sizing: border-box; border-radius: {radii}; background: {}; {}{}",
        canvas_var("tree-well"),
        well_shade(well),
        well_lip(well)
    );

    // The row's fill (design D7): the well's fill at rest, the shared fill
    // precedence otherwise. It lives on the host as `--row-fill`, so the row
    // button and the hover controls that cover its trailing end paint the same
    // fill, and the segment's clip rounds both. The tail divider is the
    // strip's, below the segment, so the cover never reaches it.
    let fill = if state.fill == RowFill::Rest {
        canvas_var("tree-well")
    } else {
        row_fill(state, true)
    };
    let host_style = row_host_style(&fill, 0.0);

    // The row's play look (design D7): one derivation decides the title's tone
    // and weight and the trail's tone. A row that carries no play state paints
    // the text tone at the leaf label's own weight.
    let play = row.play.as_ref();
    let row_play = play.map(RowPlay::of_row);
    let (title_css, title_weight) = title(play, &canvas_var("text"), LEAF_ROW_FONT_WEIGHT);
    let class = trail_class(paints_actions(&row.hover_actions));
    let text_class = if row_play.is_some() {
        trail_class(false)
    } else {
        class
    };
    let tone = trail_tone(row_play);
    let trail = plain_trail(row.cells.trailing.as_ref(), &tone, text_class)
        .map(|text| cluster(row_play, row_play, class, text));

    // The row button (design D3): the 28 px face, with the 1 px separator
    // inside its height on the well's inner rows, so the line never blanks a
    // rounded corner.
    let separator = match well {
        WellEdge::Middle | WellEdge::Last => {
            format!("{WELL_RULE_PX}px solid {}", canvas_var("tree-well-rule"))
        }
        WellEdge::Only | WellEdge::First => "0".to_owned(),
    };
    let button_style = format!(
        "height: {LEAF_BUTTON_PX}px; box-sizing: border-box; padding: 0 {ROW_PADDING_PX}px; gap: {NESTED_GAP_PX}px; border: 0; border-top: {separator}; border-radius: 0; text-align: left; font-size: {LEAF_ROW_FONT_PX}px; cursor: pointer; background: var(--row-fill);"
    );

    let number = number_cell(&row.cells);
    let title = leaf_title(&row.cells, &title_css, title_weight, play.is_some());
    let rail = super::rails::row_rails(row.role, row.depth, subtree.shows_children);
    let extra = row.extra.paint(&row.cells);
    let row_class = face_class(row.expandable);
    let mut reveal = reveal;
    let press = handlers.press;
    let double = handlers.double;
    let context = handlers.context;
    rsx! {
        div {
            class: "relative",
            style: "{strip_style}",
            {rail}
            div {
                class: if clips { "relative overflow-hidden" } else { "relative" },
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
                        {number}
                        {title}
                        if let Some(trail) = trail {
                            {trail}
                        }
                        {extra}
                    }
                    {actions}
                }
            }
        }
    }
}

/// The leaf's place in its painted run (design D3): the row's own tree facts,
/// or `Only` on a leaf that carries none — a run of the row alone.
fn well_edge<Extra: RowExtra>(row: &ListRow<GuiRowKey, Extra>) -> WellEdge {
    match row.extra.tree_facts() {
        Some(TreeRowFacts::Leaf { well }) => well,
        Some(TreeRowFacts::Branch { .. }) | None => WellEdge::Only,
    }
}

/// The mark a well segment carries in `data-tree-well` (design D9).
fn well_edge_mark(edge: WellEdge) -> &'static str {
    match edge {
        WellEdge::Only => "only",
        WellEdge::First => "first",
        WellEdge::Middle => "middle",
        WellEdge::Last => "last",
    }
}

/// The well segment's corner radii (design D3): the well's radius on the outer
/// corners of the edges the row sits on, square on the inner seams.
fn well_radii(edge: WellEdge) -> String {
    let r = WELL_RADIUS_PX;
    match edge {
        WellEdge::Only => format!("{r}px {r}px {r}px {r}px"),
        WellEdge::First => format!("{r}px {r}px 0px 0px"),
        WellEdge::Middle => "0px".to_owned(),
        WellEdge::Last => format!("0px 0px {r}px {r}px"),
    }
}

/// The well's top-edge line (design D3, D6): the 1 px darker shade on the
/// well's first row, inside the segment's height so the row's height holds it.
fn well_shade(edge: WellEdge) -> String {
    if matches!(edge, WellEdge::Only | WellEdge::First) {
        format!(
            "border-top: {WELL_RULE_PX}px solid {};",
            canvas_var("tree-well-shade")
        )
    } else {
        String::new()
    }
}

/// The well's bottom-edge line (design D3, D6): the root divider's 1 px
/// lighter line on the well's last row, inside the segment's height.
fn well_lip(edge: WellEdge) -> String {
    if matches!(edge, WellEdge::Only | WellEdge::Last) {
        format!(
            "border-bottom: {WELL_RULE_PX}px solid {};",
            canvas_var("border")
        )
    } else {
        String::new()
    }
}
