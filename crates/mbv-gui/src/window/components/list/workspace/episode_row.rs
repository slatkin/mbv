//! WORKSPACE's detailed episode row (change `shows-hero-season-sections` design
//! D6; change `gui-ui-refresh` design D3): the `Seasons` look's leaf painter —
//! one episode block under its season's header.
//!
//! The block is the canvas's (design D3): `--ef-bg0` with 9 px above and below
//! and 12 px at the sides, `--ef-bg1` under the pointer, and no divider line. It
//! carries two rows, 4 px apart: the title line — the episode's name, its mark,
//! and its duration — and the synopsis under it. The gap the level adds above the
//! block arrives as the row's `extra_height`, and the host paints it as its own
//! top padding, so the block's fill starts below the gap as the season header's
//! bar does (`section_header.rs`).
//!
//! The title line is the table's own name button
//! ([`super::row::name_button`]): the press, the double-click play, and the
//! shared title measure stay the row's, and the title paints at 12 px, weight
//! 600, in the section rows' sand (design D1). The playing row's bars mark keeps
//! its slot at the line's leading edge, so a title carries no indent. The line's
//! trailing end paints the row's mark — the unplayed dot, the shared played
//! check, or the shared resume circle — beside the duration, which reads at
//! `--ef-fg` in tabular figures. The hover controls cover the pair, so the row
//! keeps its Play and Enqueue actions.
//!
//! The synopsis wraps under the title line and is cut to two lines: the shared
//! wrapped cut measures it at the box's width and ends the text it hides in `…`,
//! and the box keeps its fixed line height, those lines' height as its
//! `max-height`, and hidden overflow for the frames before it reports its width
//! (see [`crate::window::truncate`]). A row whose Service gave no synopsis paints
//! no box, and the block's height keeps the same pitch either way
//! ([`super::heights`]).
//!
//! The row's drag source is the list's, unchanged: the viewport arms it from the
//! frame's `Enqueue` action, not from the painter. No colour, size, or radius is
//! named outside a token or a part constant.

use dioxus_native::prelude::*;

use crate::window::components::list::host::{row_fill, row_host_style};
use crate::window::components::list::row::LevelRow;
use crate::window::components::list::{RowFill, RowState};
use crate::window::components::play_mark::{
    PLAY_MARK_GAP_PX, PLAY_MARK_SLOT_PX, PlayMark, RowPlay, episode_progress,
};
use crate::window::theme::{EfToken, ef_var};
use crate::window::truncate::{TextStyle, TruncateLines};

use super::heights::{
    DESCRIPTION_CUT_HEIGHT, DESCRIPTION_FONT_PX, DESCRIPTION_LINE_HEIGHT, DESCRIPTION_LINES,
    DESCRIPTION_WEIGHT, DETAILED_ROW_HEIGHT, EPISODE_BLOCK_PADDING_Y, EPISODE_ROW_GAP,
    EPISODE_TITLE_LINE_HEIGHT,
};
use super::row::{WORKSPACE_ROW_FONT_PX, name_button, playing_mark, row_attrs};
use super::source::WorkspaceCells;

/// The block's left and right padding, in logical pixels (change
/// `gui-ui-refresh` design D3): the canvas's 12 px, so a title lines up with the
/// season's header name above it.
const BLOCK_PADDING_X_PX: f32 = 12.0;

/// The unplayed dot's diameter, in logical pixels (design D3): the canvas's
/// 7 px, a step under the carousel card's 9 px. It sits in the shared mark slot,
/// so the duration keeps its place beside the played check and the resume circle.
const UNPLAYED_DOT_PX: f32 = 7.0;

/// One episode row (design D3): the block's two rows inside the row's box, with
/// the row's own hooks.
pub(super) fn episode_row(paint: &LevelRow<'_, WorkspaceCells>) -> Element {
    let fill = block_fill(paint.state);
    // The row's box, with the gap the level added above the block as its own top
    // padding (design D3): the block's fill starts below the gap, and the row's
    // total height stays the level's (`heights.rs`).
    let gap = paint.row.extra_height;
    let row_style = format!(
        "box-sizing: border-box; padding-top: {gap}px; overflow: hidden; {}",
        row_host_style(&fill, 0.0)
    );
    // The canvas's block (design D3): `--ef-bg0`, the 9 px over and under and
    // the 12 px at the sides, and its two rows 4 px apart. `--ef-bg1` on hover is
    // the stylesheet's (`[data-episode-block]:hover`), which lifts the row's fill
    // the block and the controls' cover both read.
    let block_style = format!(
        "height: {DETAILED_ROW_HEIGHT}px; box-sizing: border-box; gap: {EPISODE_ROW_GAP}px; padding: {EPISODE_BLOCK_PADDING_Y}px {BLOCK_PADDING_X_PX}px; background: var(--row-fill);"
    );
    let title_line_style = format!("height: {EPISODE_TITLE_LINE_HEIGHT}px;");
    let context = paint.handlers.context;

    rsx! {
        div {
            class: "row-hover-host row-hover-row flex flex-col",
            style: "{row_style}",
            oncontextmenu: move |event: MouseEvent| context.call(event),
            ..row_attrs(paint),
            div {
                class: "flex min-w-0 flex-col",
                "data-episode-block": "",
                style: "{block_style}",
                div {
                    class: "relative flex w-full min-w-0 items-center",
                    style: "{title_line_style}",
                    {playing_slot(paint)}
                    {name_button(paint)}
                    {trail(paint)}
                    {paint.actions.clone()}
                }
                {description(paint)}
            }
        }
    }
}

/// The block's fill (design D3): the canvas's `--ef-bg0`, and the level's marked
/// or selected fill where the row's state names one. The rest fill, the active
/// fill, and the stripe are the block's ground, and the block paints `--ef-bg0`
/// for all three: the season split has no playing fill, and the bars mark already
/// names the playing row.
fn block_fill(state: RowState) -> String {
    match state.fill {
        RowFill::Marked | RowFill::Selected => row_fill(state, false),
        RowFill::Rest | RowFill::Active | RowFill::Striped => ef_var(EfToken::Bg0).to_owned(),
    }
}

/// The playing mark's place on the title line (design D6, spec "A season band's
/// playing row shows only the mark"): the bars mark while the row plays, and
/// nothing otherwise, so a title carries no indent (user direction 2026-12-11).
fn playing_slot(paint: &LevelRow<'_, WorkspaceCells>) -> Element {
    rsx! {
        if paint.row.playing {
            span {
                class: "flex flex-none items-center",
                style: "width: {PLAY_MARK_SLOT_PX}px;",
                {playing_mark()}
            }
        }
    }
}

/// The title line's trailing end (design D3): the episode's mark and its
/// duration, at the mark's shared gap. The cluster carries the hover swap, so the
/// mark and the duration hide together while the controls cover them.
fn trail(paint: &LevelRow<'_, WorkspaceCells>) -> Element {
    let duration = paint
        .row
        .cells
        .trailing
        .as_ref()
        .map(|trailing| trailing.text.clone())
        .unwrap_or_default();
    // The canvas's duration (design D3): the row's own size, tabular so a value
    // never shifts, in the primary text.
    let duration_style = format!(
        "font-size: {WORKSPACE_ROW_FONT_PX}px; font-variant-numeric: tabular-nums; color: {};",
        ef_var(EfToken::Fg)
    );
    let shown = paint.row.extra.fit().shows_duration();
    rsx! {
        span {
            class: "row-hover-trail flex flex-none items-center",
            style: "gap: {PLAY_MARK_GAP_PX}px;",
            {mark(paint)}
            if shown {
                span {
                    class: "flex-none",
                    style: "{duration_style}",
                    "data-list-trailing": "{duration}",
                    "{duration}"
                }
            }
        }
    }
}

/// The row's mark (design D3): the unplayed dot, the shared played check, and
/// the shared resume circle. The playing row's bars mark stands in its slot at
/// the title's leading edge, so the trailing slot stays empty and the duration
/// keeps its place.
fn mark(paint: &LevelRow<'_, WorkspaceCells>) -> Element {
    let state = paint.row.play.as_ref();
    if paint.row.playing {
        return rsx! {
            PlayMark { play: None }
        };
    }
    if let Some(percent) = state.and_then(episode_progress) {
        return rsx! {
            PlayMark { progress: Some(percent) }
        };
    }
    match state.map(RowPlay::of_row) {
        Some(RowPlay::Played) => rsx! {
            PlayMark { play: Some(RowPlay::Played) }
        },
        Some(RowPlay::Unplayed) => unplayed_dot(),
        None => rsx! {
            PlayMark { play: None }
        },
    }
}

/// The unplayed dot (design D3): 7 px of `--ef-green` centred in the shared mark
/// slot, so the duration rests in one place whatever the row's state.
fn unplayed_dot() -> Element {
    let dot_style = format!(
        "width: {UNPLAYED_DOT_PX}px; height: {UNPLAYED_DOT_PX}px; border-radius: 50%; background: {};",
        ef_var(EfToken::Green)
    );
    rsx! {
        span {
            class: "flex flex-none items-center justify-center",
            style: "width: {PLAY_MARK_SLOT_PX}px; height: {PLAY_MARK_SLOT_PX}px;",
            "data-episode-dot": "",
            span { style: "{dot_style}" }
        }
    }
}

/// The episode's synopsis (design D3): the text wrapped under the title line and
/// cut to two lines — the shared wrapped cut ends the text it hides in `…`, and
/// the box's line height, cut height, and hidden overflow clip the frames before
/// it reports its width. A row whose Service gave no synopsis paints no box at
/// all, and the block's height keeps the same pitch.
fn description(paint: &LevelRow<'_, WorkspaceCells>) -> Element {
    let text = paint
        .row
        .description
        .clone()
        .filter(|text| !text.is_empty());
    let style = format!(
        "font-size: {DESCRIPTION_FONT_PX}px; font-weight: {DESCRIPTION_WEIGHT}; line-height: {DESCRIPTION_LINE_HEIGHT}px; max-height: {DESCRIPTION_CUT_HEIGHT}px; overflow: hidden; color: {};",
        ef_var(EfToken::Grey2)
    );
    rsx! {
        if let Some(text) = text {
            TruncateLines {
                text: text.clone(),
                lines: usize::from(DESCRIPTION_LINES),
                class: "min-w-0".to_owned(),
                css: style,
                style: TextStyle::sans(DESCRIPTION_FONT_PX, DESCRIPTION_WEIGHT),
                attrs: vec![Attribute::new("data-list-description", text, None, false)],
            }
        }
    }
}
