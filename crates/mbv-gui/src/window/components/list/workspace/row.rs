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
//! fill, and a playing row's title in the rest look, so the bars mark in its
//! number cell alone names the row.
//!
//! The grid follows the table's fit (design D12): a Hero pane too narrow for
//! every column drops the resume run first and the duration next, and keeps the
//! number and the title. The fit is the level's own, carried on the row's
//! cells, so the rows and the column header above them cannot disagree.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiMetaKindFrame, GuiMetaSegmentFrame};
use crate::window::components::list::host::{row_fill, row_host_style};
use crate::window::components::list::role_name;
use crate::window::components::list::row::LevelRow;
use crate::window::components::play_mark::{PlayCluster, RowPlay};
use crate::window::components::play_mark::{UNPLAYED_TITLE_WEIGHT, episode_progress};
use crate::window::components::typed_text::TypedText;
use crate::window::icons::PlayingBars;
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
    rsx! {
        PlayingBars {
            size: 12,
            color: canvas_var("accent"),
        }
    }
}

/// The title colour of a `Seasons` episode row (user direction 2026-12-11): the
/// panel accent's sand, whether the episode is played or not.
const EPISODE_TITLE_COLOR: &str = "#DABC7F";

/// A row's title tone: the playing row's own heading tone — the bars mark in
/// the number cell, which no carried state changes — otherwise the tone
/// [`RowPlay`] derives from the row's carried state, or the text tone on a row
/// that carries none. A `Tracklist` or `Seasons` row's playing mark alone names
/// the row (change `artist-page-album-sections` design D2; change
/// `shows-hero-season-sections` design D4), so its title keeps the rest tone.
fn title_tone(row: &LevelRow<'_, WorkspaceCells>) -> String {
    // A `Seasons` row's title is the sand accent in every state: the played
    // state is the check mark's to show, not the title's.
    if row.row.extra.look() == WorkspaceLook::Seasons {
        return EPISODE_TITLE_COLOR.to_owned();
    }
    if row.row.playing {
        return match row.row.extra.look() {
            WorkspaceLook::Table => canvas_var("heading"),
            WorkspaceLook::Tracklist | WorkspaceLook::Seasons => canvas_var("text"),
        };
    }
    match row.row.play.as_ref() {
        Some(state) => RowPlay::of_row(state).title_tone().to_owned(),
        None => canvas_var("text"),
    }
}

/// A row's title weight: the playing row's 600, otherwise the weight
/// [`RowPlay`] derives from the row's carried state; a row that carries no
/// state keeps 400. A `Tracklist` row keeps the rest weight while it plays
/// (change `artist-page-album-sections` design D2). A `Seasons` row is bold in
/// every state (user direction 2026-12-11).
fn title_weight(row: &LevelRow<'_, WorkspaceCells>) -> f32 {
    // A `Seasons` row's title is bold whether the episode is played or not.
    if row.row.extra.look() == WorkspaceLook::Seasons {
        return UNPLAYED_TITLE_WEIGHT;
    }
    if row.row.playing {
        return match row.row.extra.look() {
            WorkspaceLook::Table => 600.0,
            WorkspaceLook::Tracklist | WorkspaceLook::Seasons => 400.0,
        };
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
    let mut attrs = vec![Attribute::new(
        "data-list-row",
        role_name(row.row.role),
        None,
        false,
    )];
    if row.row.playing {
        attrs.push(Attribute::new("data-list-playing", "", None, false));
    }
    attrs
}

/// The number cell: the row's ordinal, always painted, right-aligned. The
/// playing row's bars mark stands in for the number, and the cell still
/// paints, with the mark as its content.
fn number_cell(row: &LevelRow<'_, WorkspaceCells>) -> Element {
    let number = row.row.cells.number.clone().unwrap_or_default();
    let content: Element = if row.row.playing {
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
    let color = title_tone(row);
    let weight = title_weight(row);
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
fn duration_trail(row: &LevelRow<'_, WorkspaceCells>) -> Element {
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
            let mark = if row.row.playing {
                None
            } else {
                row.row.play.as_ref().and_then(RowPlay::mark_of_row)
            };
            let progress = row
                .row
                .play
                .as_ref()
                .filter(|_| !row.row.playing)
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
pub(super) fn trailing_cell(row: &LevelRow<'_, WorkspaceCells>) -> Element {
    let duration = row
        .row
        .extra
        .fit()
        .shows_duration()
        .then(|| duration_trail(row));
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
    let fill = row_fill(paint.state, false);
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
            ..row_attrs(paint),
            { number_cell(paint) }
            { name_button(paint) }
            { trailing_cell(paint) }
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
