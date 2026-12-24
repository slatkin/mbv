//! WORKSPACE's row painter (design D2, D4, D10): the table's own look, named
//! through [`RowExtra::paint_row`], so the column grid, the playing bars, the
//! resume run, and the trailing cell stay the level's own while the row's
//! mechanics — the fills, the hover controls, the three acts, and the pointer
//! marker the shell paints on the row's `li` — stay the base's.
//!
//! The look is the table every Hero list band painted before the level
//! existed (`library_workspace_table`): a three-column grid of the number, the
//! title, and the duration cell, each row a rounded card on the zebra stripe,
//! the playing row's fill over its whole width with the bars mark in its
//! number cell, and the hover controls over the trailing cell, which rests as
//! the row's duration and hides while they show. A row that carries a play
//! state derives its title's tone and weight and its duration's look through
//! the shared [`RowPlay`] parts, and paints the one trailing cluster — the
//! play mark, or the progress circle on an in-progress row, then the
//! duration — that the controls hide together. No colour, size, or radius is
//! named outside a token or a part constant.
//!
//! The `Table` look is that card, and the `Tracklist` and `Seasons` looks are
//! the same grid flat (change `artist-page-album-sections` design D2; change
//! `shows-hero-season-sections` design D4): no card, no stripe, no playing
//! fill, and a playing row's title in the same bold sand as every other row's
//! title, so the bars mark in its number cell alone names the row.
//!
//! The grid follows the table's fit (design D12): a Hero pane too narrow for
//! every column drops the resume run first and the duration next, and keeps the
//! number and the title. The fit is the level's own, carried on the row's
//! cells, so the rows and the column header above them cannot disagree.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiMetaKindFrame, GuiMetaSegmentFrame};
use crate::window::components::list::host::{row_fill, row_host_style};
use crate::window::components::list::role_name;
use crate::window::components::list::row::{LevelRow, RowFill, RowState};
use crate::window::components::play_mark::{PlayCluster, RowPlay, playing_bars};
use crate::window::components::play_mark::{UNPLAYED_TITLE_WEIGHT, episode_progress};
use crate::window::components::typed_text::TypedText;
use crate::window::playhead::{Playhead, ticks_f64};
use crate::window::theme::canvas_var;
use crate::window::truncate::{TextStyle, Truncate};

use super::source::WorkspaceCells;
use super::view::WorkspaceLook;

/// The card's own tokens (change `artist-page-album-sections` design D2): the
/// corner the level paints and the gap it leaves above the card. The level's row
/// height holds the gap, so the card paints the row's height minus it, as the
/// former table's `ol` gap did. A Hero's list band reads today's card; the
/// artist page's tracklist flattens it to none, at its root.
const CARD_RADIUS: &str = "--workspace-card-radius";
const CARD_GAP: &str = "--workspace-card-gap";

/// The title line's font size, in CSS pixels, painted and measured (user
/// request 2026-12-10): the mono number and duration cells' own size, so one
/// row reads at one size. The Library tree's rows keep their 14 px.
pub(super) const WORKSPACE_ROW_FONT_PX: f32 = 12.0;

/// The playing mark the playing row paints in its number cell: twelve pixels,
/// in the accent.
pub(super) fn playing_mark() -> Element {
    playing_bars()
}

/// Whether `row` is playing: either the frame marked it `playing` directly
/// (tracks, episodes, feed entries), or it carries a timeline span (audiobook
/// chapters) holding the playhead's current position.
fn is_playing(row: &LevelRow<'_, WorkspaceCells>) -> bool {
    if row.row.playing {
        return true;
    }
    let Some(span) = row.row.span else {
        return false;
    };
    if span.end_ticks <= span.start_ticks {
        return false;
    }
    let Some(playhead) = try_consume_context::<Playhead>() else {
        return false;
    };
    let position = playhead.position.cloned();
    position >= ticks_f64(span.start_ticks) && position < ticks_f64(span.end_ticks)
}

/// The title colour of a sectioned body's row (user direction 2026-12-11): the
/// panel accent's sand, shared by a Music track and a Shows episode, whether
/// the row is played or not.
const SECTION_ROW_TITLE_COLOR: &str = "#DABC7F";

/// Whether the row belongs to a sectioned body (the `Tracklist` and `Seasons`
/// looks), whose titles share one style: bold and sand in every state.
fn is_section_row(row: &LevelRow<'_, WorkspaceCells>) -> bool {
    matches!(
        row.row.extra.look(),
        WorkspaceLook::Tracklist | WorkspaceLook::Seasons
    )
}

/// A row's title tone: a sectioned body's row is the sand accent in every
/// state (the played state is the check mark's to show, and the playing mark
/// in the number cell alone names the playing row; change
/// `artist-page-album-sections` design D2; change `shows-hero-season-sections`
/// design D4). On a `Table` row the playing row takes its own heading tone,
/// otherwise the tone [`RowPlay`] derives from the row's carried state, or the
/// text tone on a row that carries none.
fn title_tone(row: &LevelRow<'_, WorkspaceCells>, playing: bool) -> String {
    if is_section_row(row) {
        return SECTION_ROW_TITLE_COLOR.to_owned();
    }
    if playing {
        return canvas_var("heading");
    }
    match row.row.play.as_ref() {
        Some(state) => RowPlay::of_row(state).title_tone().to_owned(),
        None => canvas_var("text"),
    }
}

/// A row's title weight: a sectioned body's row is bold in every state, the
/// weight of an unplayed title. On a `Table` row the playing row takes 600,
/// otherwise the weight [`RowPlay`] derives from the row's carried state; a row
/// that carries no state keeps 400.
fn title_weight(row: &LevelRow<'_, WorkspaceCells>, playing: bool) -> f32 {
    if is_section_row(row) {
        return UNPLAYED_TITLE_WEIGHT;
    }
    if playing {
        return 600.0;
    }
    match row.row.play.as_ref() {
        Some(state) => RowPlay::of_row(state).title_weight(),
        None => 400.0,
    }
}

/// The row's resume run percent: the bounded percent the row's play state
/// carries, when it carries one.
fn resume_progress(row: &LevelRow<'_, WorkspaceCells>) -> Option<f32> {
    row.row
        .play
        .as_ref()
        .and_then(episode_progress)
        .map(f32::from)
}

/// The row's own hooks: the role marker the base's rows paint, and the
/// playing mark while it holds.
pub(super) fn row_attrs(row: &LevelRow<'_, WorkspaceCells>) -> Vec<Attribute> {
    row_attrs_for(row, row.row.playing)
}

fn row_attrs_for(row: &LevelRow<'_, WorkspaceCells>, playing: bool) -> Vec<Attribute> {
    let mut attrs = vec![Attribute::new(
        "data-list-row",
        role_name(row.row.role),
        None,
        false,
    )];
    if playing {
        attrs.push(Attribute::new("data-list-playing", "", None, false));
    }
    attrs
}

/// The number cell: the row's ordinal, always painted, right-aligned. The
/// playing row's bars mark stands in for the number, and the cell still
/// paints, with the mark as its content.
fn number_cell(row: &LevelRow<'_, WorkspaceCells>, playing: bool) -> Element {
    let number = row.row.cells.number.clone().unwrap_or_default();
    let content: Element = if playing {
        playing_mark()
    } else {
        rsx! {
            "{number}"
        }
    };
    rsx! {
        span {
            class: "flex flex-none items-center font-mono tabular-nums",
            style: "justify-content: flex-end; font-size: 12px; color: var(--canvas-muted);",
            "data-list-number": "{number}",
            {content}
        }
    }
}

/// The name button: the row's press and double-click target, with the playing
/// row's emphasis.
pub(super) fn name_button(row: &LevelRow<'_, WorkspaceCells>) -> Element {
    name_button_for(row, row.row.playing)
}

fn name_button_for(row: &LevelRow<'_, WorkspaceCells>, playing: bool) -> Element {
    let color = title_tone(row, playing);
    let weight = title_weight(row, playing);
    let press = row.handlers.press;
    let double = row.handlers.double;
    rsx! {
        button {
            "type": "button",
            class: "row-hover-face flex w-full min-w-0 items-center",
            style: "background: none; border: 0; padding: 0; text-align: left; cursor: pointer;",
            "aria-label": "{row.row.cells.title}",
            onclick: move |event: MouseEvent| press.call(event),
            ondoubleclick: move |_| double.call(()),
            span {
                class: "flex min-w-0 flex-1 items-center",
                Truncate {
                    text: row.row.cells.title.clone(),
                    class: "min-w-0 flex-1".to_owned(),
                    css: format!(
                        "font-size: {WORKSPACE_ROW_FONT_PX}px; color: {color}; font-weight: {weight};"
                    ),
                    style: TextStyle::sans(WORKSPACE_ROW_FONT_PX, weight),
                    attrs: vec![Attribute::new("data-list-title", "", None, false)],
                }
            }
        }
    }
}

/// The duration the controls hide, in the row's own look. A row that carries a
/// play state paints the one trailing cluster — the play mark, then the
/// duration — and the cluster carries the hover swap, so the mark and the text
/// hide together. An in-progress row paints the progress circle the other lists
/// paint, at its own fraction, in the mark slot (user direction 2026-12-07); the
/// playing row paints the mark's empty slot, so its duration stays aligned with
/// the other rows. A played row's duration is a plain span in the played trail
/// tone, because [`TypedText`] paints each segment in its kind's colour and
/// cannot dim; an unplayed row keeps `TypedText`. A row that carries no play
/// state keeps the bare duration at the repeat opacity.
fn duration_trail(row: &LevelRow<'_, WorkspaceCells>, playing: bool) -> Element {
    let duration = row
        .row
        .cells
        .trailing
        .clone()
        .map(|trailing| trailing.text)
        .unwrap_or_default();
    let segments = vec![GuiMetaSegmentFrame {
        text: duration.clone(),
        kind: GuiMetaKindFrame::Time,
    }];
    match row.row.play.as_ref().map(RowPlay::of_row) {
        Some(row_play) => {
            // An in-progress row keeps the empty mark slot and paints the
            // progress circle in its place, because its own resume run carries
            // the state and the circle names the fraction (user direction
            // 2026-12-07). The playing row paints neither: its bars mark in the
            // number cell is the state.
            let mark = if playing {
                None
            } else {
                row.row.play.as_ref().and_then(RowPlay::mark_of_row)
            };
            let progress = row
                .row
                .play
                .as_ref()
                .filter(|_| !playing)
                .and_then(episode_progress);
            let tone = row_play
                .trail_tone()
                .map_or_else(String::new, |tone| format!(" color: {tone};"));
            let duration_style = format!("font-size: 12px; text-align: right;{tone}");
            let duration_text: Element = match row_play {
                RowPlay::Played => rsx! {
                    "{duration}"
                },
                RowPlay::Unplayed => rsx! {
                    TypedText { segments, repeat: true }
                },
            };
            rsx! {
                PlayCluster { class: "row-hover-trail", play: mark, progress,
                    span {
                        class: "flex-none font-mono tabular-nums",
                        style: "{duration_style}",
                        "data-list-trailing": "{duration}",
                        {duration_text}
                    }
                }
            }
        }
        None => rsx! {
            span {
                class: "row-hover-trail font-mono tabular-nums",
                style: "font-size: 12px; text-align: right;",
                "data-list-trailing": "{duration}",
                TypedText { segments, repeat: true }
            }
        },
    }
}

/// The trailing cell: the duration the controls hide, and the hover controls
/// over it. The cell paints the controls alone once the table's fit drops the
/// duration (design D12); the fit's own grid then collapses the cell to their
/// width, and the stylesheet still overlays them on the row's trailing end, so
/// the controls work at every width.
pub(super) fn trailing_cell(row: &LevelRow<'_, WorkspaceCells>, playing: bool) -> Element {
    let duration = row
        .row
        .extra
        .fit()
        .shows_duration()
        .then(|| duration_trail(row, playing));
    rsx! {
        span {
            class: "flex items-center justify-end",
            {duration}
            {row.actions.clone()}
        }
    }
}

/// One row of the table: the grid over the card, the resume run, and the row's
/// own hooks. The card paints the gap above itself as its own top margin and
/// takes it off the row's height, so the painted rows read apart as the former
/// table's did; the level's tokens decide how much of each a look paints.
pub(super) fn workspace_row(paint: &LevelRow<'_, WorkspaceCells>) -> Element {
    let playing = is_playing(paint);
    let state = if playing {
        RowState {
            fill: RowFill::Active,
            ..paint.state
        }
    } else {
        paint.state
    };
    let fill = row_fill(state, false);
    let fit = paint.row.extra.fit();
    let height = paint.height;
    let row_style = format!(
        "{} height: calc({height}px - var({CARD_GAP})); margin-top: var({CARD_GAP}); padding: 8px 12px; border-radius: var({CARD_RADIUS}); overflow: hidden; background: var(--row-fill); {}",
        fit.grid(),
        row_host_style(&fill, 0.0)
    );
    let resume = resume_progress(paint).filter(|_| fit.shows_run());
    let context = paint.handlers.context;

    rsx! {
        div {
            class: "row-hover-host row-hover-row grid items-center",
            style: "{row_style}",
            oncontextmenu: move |event: MouseEvent| context.call(event),
            ..row_attrs_for(paint, playing),
            { number_cell(paint, playing) }
            { name_button_for(paint, playing) }
            { trailing_cell(paint, playing) }
            if let Some(progress) = resume {
                // The resume position: a thin accent run under the row's
                // bottom edge, at the frame's bounded percent.
                span {
                    class: "absolute",
                    style: "left: 0; bottom: 0; height: 2px; width: {progress}%; background: var(--canvas-accent);",
                    "data-list-progress": "",
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CARD_GAP, CARD_RADIUS};

    /// The stylesheet the app loads, read so a token the row paints with must
    /// exist there.
    const APP_CSS: &str = include_str!("../../../../../assets/app.css");

    /// Contract (change `artist-page-album-sections` design D2): every token the
    /// row names is a property `assets/app.css` defines, so the painter cannot
    /// name a token that compiles and paints nothing.
    #[test]
    fn every_token_names_a_stylesheet_property() {
        for token in [CARD_RADIUS, CARD_GAP] {
            assert!(
                APP_CSS.contains(&format!("{token}:")),
                "{token} is not a property in app.css"
            );
        }
    }
}
