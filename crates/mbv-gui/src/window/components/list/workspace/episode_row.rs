//! WORKSPACE's detailed episode row (change `shows-hero-season-sections` design
//! D6): the `Seasons` look's leaf painter — one episode under its season's
//! header.
//!
//! The row paints one title line and the episode's description under it. The
//! title line is the episode's name, its trailing runtime, and the playing mark
//! while the row plays, in the mark's own slot at the line's leading edge: the
//! slot exists only while the row plays, so a title carries no indent. Every
//! title is bold, played or not. The playing row keeps the rest look — no
//! playing fill — because the level's `Seasons` root stops the active fill and
//! the shared title derivation keeps the rest tone, so the mark alone names the
//! row (design D4, spec "A season band's
//! playing row shows only the mark").
//!
//! The description wraps under the title line and is cut to two lines: the
//! shared wrapped cut measures it at the box's width and ends the text it hides
//! in `…`, and the box keeps its fixed line height, those lines' height as its
//! `max-height`, and hidden overflow for the frames before it reports its width
//! (see [`crate::window::truncate`]). A row whose Service gave no description
//! paints no box, and the level's row height keeps the same pitch either way
//! ([`super::heights`]).
//!
//! The rest of the row is the table's, reused rather than restated: the name
//! button with its press and double-click ([`super::row::name_button`]), the
//! trailing cell with the shared [`RowPlay`](crate::window::components::play_mark::RowPlay)
//! marks, the runtime it hides, and the hover Play and Enqueue controls
//! ([`super::row::trailing_cell`]), and the role marker the base's rows carry.
//! The row's drag source is the list's, unchanged: the viewport arms it from the
//! frame's `Enqueue` action, not from the painter.
//!
//! No colour, size, or radius is named outside a token or a part constant.

use dioxus_native::prelude::*;

use crate::window::components::list::host::{row_fill, row_host_style};
use crate::window::components::list::row::LevelRow;
use crate::window::components::play_mark::PLAY_MARK_SLOT_PX;
use crate::window::theme::canvas_var;
use crate::window::truncate::{TextStyle, TruncateLines};

use super::heights::{
    DESCRIPTION_CUT_HEIGHT, DESCRIPTION_FONT_PX, DESCRIPTION_LINE_HEIGHT, DESCRIPTION_LINES,
    DESCRIPTION_WEIGHT, DETAILED_ROW_HEIGHT,
};
use super::row::{name_button, playing_mark, row_attrs, trailing_cell};
use super::source::WorkspaceCells;

/// The row's padding, in logical pixels: the table card's own over and under the
/// title line, and its left and right, so a title lines up with the episodes
/// around it.
const ROW_PADDING_TOP_PX: f32 = 8.0;
const ROW_PADDING_LEFT_PX: f32 = 12.0;

/// The title line's height, in logical pixels: the row's height over its
/// padding, gap, and the description's two lines. The line is the hover
/// controls' positioning box, so they stand on the title line and never over the
/// description.
const TITLE_LINE_HEIGHT_PX: f32 =
    DETAILED_ROW_HEIGHT - 2.0 * ROW_PADDING_TOP_PX - ROW_TEXT_GAP_PX - DESCRIPTION_CUT_HEIGHT;

/// The gap between the title line and the description, in logical pixels.
const ROW_TEXT_GAP_PX: f32 = 2.0;

/// One episode row (design D6): the title line over the description, inside the
/// row's box, with the row's own hooks.
pub(super) fn episode_row(paint: &LevelRow<'_, WorkspaceCells>) -> Element {
    let fill = row_fill(paint.state, false);
    // The row fills the box the level's heights gave its `li`, and takes its own
    // padding off that height, so a description's two lines and the title line
    // share it.
    let row_style = format!(
        "box-sizing: border-box; gap: {ROW_TEXT_GAP_PX}px; padding: {ROW_PADDING_TOP_PX}px {ROW_PADDING_LEFT_PX}px; overflow: hidden; background: var(--row-fill); {}",
        row_host_style(&fill, 0.0)
    );
    let context = paint.handlers.context;

    rsx! {
        div {
            class: "row-hover-host row-hover-row flex flex-col justify-center",
            style: "{row_style}",
            oncontextmenu: move |event: MouseEvent| context.call(event),
            ..row_attrs(paint),
            div {
                class: "relative flex w-full min-w-0 items-center",
                style: "height: {TITLE_LINE_HEIGHT_PX}px;",
                {playing_slot(paint)}
                {name_button(paint)}
                {trailing_cell(paint)}
            }
            {description(paint)}
        }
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

/// The episode's description (design D6): the text wrapped under the title line
/// and cut to two lines — the shared wrapped cut ends the text it hides in `…`,
/// and the box's line height, cut height, and hidden overflow clip the frames
/// before it reports its width. A row whose Service gave no description paints
/// no box at all, and the level's row height keeps the same pitch.
fn description(paint: &LevelRow<'_, WorkspaceCells>) -> Element {
    let text = paint
        .row
        .description
        .clone()
        .filter(|text| !text.is_empty());
    let style = format!(
        "font-size: {DESCRIPTION_FONT_PX}px; font-weight: {DESCRIPTION_WEIGHT}; line-height: {DESCRIPTION_LINE_HEIGHT}px; max-height: {DESCRIPTION_CUT_HEIGHT}px; overflow: hidden; color: {};",
        canvas_var("muted")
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
