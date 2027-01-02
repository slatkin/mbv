//! TREE's leaf row (change `tree-list-visual-hierarchy` design D1, D2, D7): a
//! tree list's terminal row inside a well — a Shows episode, a Music track, a
//! Playlists item. It paints one 30 px line of the well: a strip in the level's
//! own fill, the well's segment inside it, and inside the segment the row's
//! button, whose 14 px insets, 10 px gap, 18 px index, title, and duration sit
//! on that one line.
//!
//! Depth reads from the well and the inset alone. A leaf whose parent is a branch
//! starts one swatch step further in — the 14 px the branch's swatch takes and
//! the 10 px gap after it — because the branch above it starts its title after
//! that swatch. No rail, no line, no radius, no shade, and no lip sits anywhere
//! on the row: the well's fill and the row's inset are the whole depth cue.
//!
//! Every fact the row paints is data: the neutral row the core minted, the
//! window's row state, and the facts of [`TreeExtra::Item`] — the row's place in
//! its well run, the inset its root starts at, and whether its parent is a
//! branch. The fill lives on the hover host as `--row-fill` (gui-row-hover-
//! actions design D2) and the row button carries it too, because the button is
//! the box the shared hover veil is painted on: the fill sits under the veil
//! rather than over the button, so a hovered leaf keeps the veil it always had.
//!
//! The row's play look comes from [`RowPlay`]: a row that carries a play state
//! leads with its play mark, and its trailing text stands alone at the end. A
//! row that carries none paints the bare duration in the foreground token.
//!
//! The tree level paints the row through its sealed `paint_row` hook, so the
//! shared row host carries no tree look.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiRowCellsFrame, GuiRowKey};
use crate::window::components::list::host::{
    face_class, leaf_title, paints_actions, plain_trail, row_fill, row_host_style, row_markers,
    title, trail_class,
};
use crate::window::components::list::row::LevelRow;
use crate::window::components::list::{ListRow, RowExtra};
use crate::window::components::play_mark::{PlayMark, RowPlay, episode_progress, playing_bars};
use crate::window::components::tree_row::{LEAF_ROW_FONT_PX, LEAF_ROW_FONT_WEIGHT};
use crate::window::theme::{EfToken, canvas_var, ef_var};

use crate::window::components::list::geometry::TREE_GAP_PX;

use super::geometry::{SWATCH_PX, TREE_INSET_PX, TREE_LEAF_ROW_HEIGHT};
use super::{
    TreeExtra, indent_px, row_icon, tree_row_icon_element, well_edge, well_edge_mark,
    well_floor_pad,
};

/// The indent a leaf under a branch adds to its left padding, in logical pixels
/// (design D2, D7): the branch's swatch and the gap after it, so the leaf's title
/// starts where its parent's title does.
const UNDER_BRANCH_INDENT_PX: f32 = SWATCH_PX + TREE_GAP_PX;

/// The index cell's width, in logical pixels (design D2, D7): the well's own
/// place for the row's number, wide enough for three digits.
const INDEX_CELL_PX: f32 = 18.0;

/// The index cell's font size, in CSS pixels (design D2, D3, D7): the tree's
/// mono 11 px, the size the well's facts and a root's meta read at.
const INDEX_FONT_PX: f32 = 11.0;

/// A leaf row: the strip, the well's segment, and the row's index, title, and
/// duration on one line, in the hover host.
pub(super) fn leaf(paint: &LevelRow<'_, TreeExtra>) -> Element {
    let row = paint.row;
    let state = paint.state;
    let handlers = paint.handlers;
    let mut reveal = paint.reveal;
    let actions = paint.actions.clone();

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
    // which the padding under the well's last row lengthens. It carries no
    // radius, no shade, and no lip.
    let segment_style = format!(
        "height: {}px; box-sizing: border-box; background: {};",
        TREE_LEAF_ROW_HEIGHT + floor,
        ef_var(EfToken::BgDim)
    );

    // The row button (design D2, D7): the segment's insets and gap on the button
    // itself, so the fill and the veil over it span the whole segment. A leaf
    // under a branch indents one swatch step further in, on the left side alone.
    let left_pad = if under_branch(row) {
        TREE_INSET_PX + UNDER_BRANCH_INDENT_PX
    } else {
        TREE_INSET_PX
    };
    let button_style = format!(
        "height: 100%; box-sizing: border-box; padding: 0 {TREE_INSET_PX}px 0 {left_pad}px; gap: {TREE_GAP_PX}px; border: 0; border-radius: 0; text-align: left; font-size: {LEAF_ROW_FONT_PX}px; cursor: pointer; background: var(--row-fill);"
    );

    // The row's play look (design D7): one derivation decides the title's tone
    // and weight and the cluster's class. A row that carries no play state
    // paints the text tone at the leaf label's own weight.
    let play = row.play.as_ref();
    let (title_css, title_weight) = title(play, &canvas_var("text"), LEAF_ROW_FONT_WEIGHT);
    let class = trail_class(paints_actions(&row.hover_actions));

    // The play mark (design D7): a row that carries a play state leads with its
    // mark, before the index. An in-progress episode shows its progress as the
    // mark's ring, because a leaf paints no art thumb to carry it.
    let lead = play.is_some().then(|| {
        let mark = play.and_then(RowPlay::mark_of_row);
        let progress = play.and_then(episode_progress);
        rsx! { PlayMark { play: mark, progress } }
    });

    // The duration (design D2, D3, D7): the foreground tone on every row. On a
    // row with a play state it stands alone at the end, since the mark leads.
    let tone = ef_var(EfToken::Fg);
    let trail = plain_trail(row.cells.trailing.as_ref(), tone, class);

    let index = index_cell(&row.cells, row.playing);
    let title = leaf_title(&row.cells, &title_css, title_weight, play.is_some());
    let extra = row.extra.paint(&row.cells);
    let row_class = face_class(row.expandable);
    let press = handlers.press;
    let double = handlers.double;
    let context = handlers.context;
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
                        if let Some(lead) = lead {
                            {lead}
                        }
                        if let Some(icon) = row_icon(row) {
                            {tree_row_icon_element(icon, false)}
                        }
                        {index}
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

/// The leaf's own index cell (design D2, D7): the row's number in the foreground
/// token, at the well's 18 px place and left-aligned, or the animated playing
/// mark in its place while the row is playing. A leaf without a number (such as
/// a playlist item) paints the playing mark at the title's leading edge while
/// playing and no cell otherwise.
fn index_cell(cells: &GuiRowCellsFrame, playing: bool) -> Option<Element> {
    if let Some(number) = cells.number.as_ref().filter(|number| !number.is_empty()) {
        let style = format!(
            "width: {INDEX_CELL_PX}px; font-size: {INDEX_FONT_PX}px; color: {};",
            ef_var(EfToken::Fg)
        );
        let content = if playing {
            playing_bars()
        } else {
            rsx! { "{number}" }
        };
        return Some(rsx! {
            span {
                class: "flex flex-none items-center justify-start font-mono tabular-nums",
                style: "{style}",
                "data-list-number": "{number}",
                {content}
            }
        });
    }
    playing.then(|| {
        rsx! {
            span {
                class: "flex flex-none items-center",
                {playing_bars()}
            }
        }
    })
}

/// Whether the leaf sits directly under a branch (design D5, D7): the walk's
/// fact, and `false` on a row that carries none.
fn under_branch(row: &ListRow<GuiRowKey, TreeExtra>) -> bool {
    match &row.extra {
        TreeExtra::Item { under_branch, .. } => *under_branch,
        TreeExtra::None | TreeExtra::Rename { .. } => false,
    }
}
