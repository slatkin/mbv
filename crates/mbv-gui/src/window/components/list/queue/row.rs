//! QUEUE's row painter (design D2, D4, D9, D10): the queue row's own look,
//! named through
//! [`RowPainter`](crate::window::components::list::private::RowPainter), so the
//! padded ordinal, the title, and the trailing cluster — the progress ring, the
//! play mark, and the duration — stay the level's own while the row's mechanics
//! stay the base's: the fill tokens, the hover controls, the three acts, the
//! pointer marker, the divider, and the drag's ghost and insertion line. The
//! level paints the hover fill, the hovered row's layout, and the ghost's
//! cells, because the queue's own look differs from the base's there.
//!
//! The look is the delineated queue row's: the row leads with its two-digit
//! ordinal, carries one title line, and paints the duration in its right column
//! with the ring and the mark beside it (design D3 of `gui-delineated-rows`;
//! user request 2026-11-23). The now-playing row paints the green title at
//! weight 600 on the active fill, a played row its grey title at 400, and every
//! other row the primary text at 600 — the shared [`RowPlay`] derivation, so no
//! painter restates the rule. The ring follows the playhead on the playing row
//! and the frame's percent on an in-progress one; a music row paints the ring
//! and no played mark.
//!
//! The row's fill is the base's ([`row_fill`]): the active, marked, or rest fill
//! the level's root token values name. The hover is the stylesheet's
//! (`gui-component-architecture` task 10.2): a resting row paints no inline
//! `--row-fill`, so the level root's rest fill holds until the pointer rests on
//! the row, and `assets/app.css` then paints the Queue's hovered fill, releases
//! the right column, and grows the trailing pad for the shared Play control — so
//! the ring sits just before the control. A now-playing row's active fill and a
//! marked row's raised fill are inline, so they win over the hover, as the old
//! queue's one look did. The drag ghost paints the title, the ring, and the
//! percent only, as the old queue's ghost did. No colour, size, or radius is
//! named outside a token or a part constant.

use dioxus_native::prelude::*;

use crate::bridge::frame::queue::GuiSemanticState;
use crate::window::components::cursor_reveal::cursor_reveal;
use crate::window::components::list::host::{row_fill, row_host_style};
use crate::window::components::list::role_name;
use crate::window::components::list::row::{LevelRow, RowFill, RowState};
use crate::window::components::play_mark::{PlayCluster, RowPlay};
use crate::window::components::row_hover_actions::ROW_HOVER_ACTION_PX;
use crate::window::components::tree_row::LEAF_ROW_FONT_PX;
use crate::window::playhead::Playhead;
use crate::window::theme::{EfToken, ef_var};
use crate::window::truncate::{TextStyle, Truncate};

use super::source::QueueCells;

/// The queue ordinal's column width in logical pixels (design D3 of
/// `gui-delineated-rows`): the two-digit number every row leads with.
const ORDINAL_COL_PX: u16 = 28;

/// The row's right column width in logical pixels (design D3): the item's
/// duration, right-aligned, which every row state paints. The level root's
/// `--queue-right-col` value, which the stylesheet's hover releases.
pub(super) const RIGHT_COL_PX: u16 = 96;

/// The gap between a row's cells, in logical pixels (design D3): the ordinal,
/// the title, and the right column.
const CELL_GAP_PX: u16 = 10;

/// The row's inset from its leading and trailing edges, in logical pixels
/// (design D3): the level root's `--queue-row-pad-end` value.
pub(super) const ROW_INSET_PX: u16 = 10;

/// The trailing pad a hovered row takes, in logical pixels: its own inset, the
/// Play control's square, and the cell gap before the control, so the row's
/// cells stop before the control in place of the duration. The level root's
/// `--queue-row-hover-pad-end` value, which the stylesheet's hover takes.
pub(super) const HOVERED_TRAILING_PAD_PX: u16 = ROW_INSET_PX + ROW_HOVER_ACTION_PX + CELL_GAP_PX;

/// The ordinal's and the right column's font size, in CSS pixels (design D3).
const SMALL_FONT_PX: f32 = 11.0;

/// The right column's font size, in CSS pixels (design D3).
const COLUMN_FONT_PX: f32 = 12.0;

/// The progress ring's box in logical pixels (design D3).
const RING_SIZE_PX: u16 = 14;

/// The ring's radius in logical pixels (design D3): the box's half, less the
/// stroke's outward half.
const RING_RADIUS_PX: u16 = 6;

/// The ring's stroke width in logical pixels (design D3).
const RING_STROKE_PX: f32 = 2.5;

/// The ring's circumference in logical pixels: `2π × 6`.
const RING_CIRCUMFERENCE_PX: f32 = 37.7;

/// The drag ghost's percent in logical pixels of type.
const GHOST_PERCENT_PX: f32 = 12.0;

/// The colour set one queue row paints in (design D3): the now-playing row's
/// green title and green ring on the active fill, a played row's grey title at
/// weight 400, and every other row the primary text at 600. The ordinal and the
/// ring's track are shared.
struct RowLook {
    title: &'static str,
    weight: f32,
    ordinal: &'static str,
    track: &'static str,
    fill: &'static str,
}

/// The row's one look, so the title and the ring read one state: the
/// now-playing row's look is the playback fact, and every other row derives
/// through [`RowPlay`] (design D4 of `gui-played-row-marks`). The stylesheet's
/// hover repaints a hovered row's title in the primary text, so the pointer
/// outranks the watched row's grey.
fn row_look(cells: &QueueCells) -> RowLook {
    if matches!(cells.state, GuiSemanticState::NowPlaying { .. }) {
        return RowLook {
            title: ef_var(EfToken::Green),
            weight: 600.0,
            ordinal: ef_var(EfToken::Grey1),
            track: ef_var(EfToken::Bg2),
            fill: ef_var(EfToken::Green),
        };
    }
    // The now-playing branch returns above, so every row here carries a play
    // state (design D4 of `gui-played-row-marks`).
    let play = RowPlay::of_queue(&cells.state).filter(|_| !cells.music);
    let title = play.map_or(ef_var(EfToken::Fg), RowPlay::title_tone);
    RowLook {
        title,
        weight: play.map_or(400.0, RowPlay::title_weight),
        ordinal: ef_var(EfToken::Grey1),
        track: ef_var(EfToken::Bg2),
        fill: ef_var(EfToken::Orange),
    }
}

/// The playhead's played fraction as the row's ring paints it: the whole
/// percent, so the store's per-frame prediction re-renders the one row only
/// when its painted percent moves (design D5 of `gui-queue-panel-redesign`).
fn playhead_percent(playhead: &Playhead) -> i64 {
    mbv_emby_model::saturating_i64_from_f64((playhead.fraction.cloned() * 100.0).round())
}

/// The row's progress percentage, where its state carries one: an active row
/// keeps the frame's percent, and the playing row paints the playhead's
/// predicted percent (design D5 of `gui-queue-panel-redesign`) while its slot
/// is the active slot.
fn row_progress(cells: &QueueCells, playhead: &Playhead) -> Option<i64> {
    match &cells.state {
        GuiSemanticState::NowPlaying { tracks_progress } => {
            // A playing music row shows the ring too: its frame state carries
            // no percentage, but the playhead does.
            if !tracks_progress && !cells.music {
                return None;
            }
            let active_slot = playhead
                .anchor
                .cloned()
                .and_then(|anchor| anchor.active_slot)?;
            (cells.slot.raw() == active_slot).then(|| playhead_percent(playhead))
        }
        GuiSemanticState::Active { progress } => progress.map(i64::from),
        GuiSemanticState::Ordinary | GuiSemanticState::Played => None,
    }
}

/// The ring's played arc in logical pixels: the percent of the circumference,
/// clamped to the circle (design D3).
fn ring_arc(percent: i64) -> f32 {
    let clamped = percent.clamp(0, 100);
    let percent = f32::from(u16::try_from(clamped).unwrap_or(0));
    RING_CIRCUMFERENCE_PX * percent / 100.0
}

/// The row's progress ring (design D3): the track circle in the row's track
/// token under the played arc in the row's fill token, turned so the arc starts
/// at the top. Each circle names `currentColor` and carries its token in its
/// own computed `color`: Blitz serialises the inline svg to usvg for painting,
/// and usvg cannot parse a `var()` in a `stroke` attribute (it drops the
/// stroke), while the serialiser resolves `currentColor` per element — the
/// collapsed rail's proven ring form.
fn progress_ring(look: &RowLook, percent: i64) -> Element {
    let arc = ring_arc(percent);
    let centre = f32::from(RING_SIZE_PX) / 2.0;
    rsx! {
        span {
            class: "relative shrink-0",
            style: "width: {RING_SIZE_PX}px; height: {RING_SIZE_PX}px;",
            "data-progress": "{percent}",
            svg {
                class: "absolute inset-0 -rotate-90",
                view_box: "0 0 {RING_SIZE_PX} {RING_SIZE_PX}",
                width: "{RING_SIZE_PX}",
                height: "{RING_SIZE_PX}",
                "aria-hidden": "true",
                circle {
                    cx: "{centre}",
                    cy: "{centre}",
                    r: "{RING_RADIUS_PX}",
                    fill: "none",
                    stroke: "currentColor",
                    style: "color: {look.track};",
                    "stroke-width": "{RING_STROKE_PX}",
                }
                circle {
                    cx: "{centre}",
                    cy: "{centre}",
                    r: "{RING_RADIUS_PX}",
                    fill: "none",
                    stroke: "currentColor",
                    style: "color: {look.fill};",
                    "stroke-width": "{RING_STROKE_PX}",
                    "stroke-linecap": "round",
                    "stroke-dasharray": "{arc} {RING_CIRCUMFERENCE_PX}",
                }
            }
        }
    }
}

/// The row's own hooks: the role marker the base's rows paint, and the playing
/// marker while the row carries the now-playing fact.
fn row_attrs(paint: &LevelRow<'_, QueueCells>) -> Vec<Attribute> {
    let mut attrs = vec![Attribute::new(
        "data-list-row",
        role_name(paint.row.role),
        None,
        false,
    )];
    if paint.row.playing {
        attrs.push(Attribute::new("data-list-playing", "", None, false));
    }
    attrs
}

/// The row host's style: the row's fill as `--row-fill` unless the row rests,
/// its divider's width, and the title's tone as `--queue-title-tone` (the
/// stylesheet's hover repaints it). A resting row names no fill, so the level
/// root's rest fill holds and the stylesheet's hover can replace it; a
/// now-playing or marked row's fill is inline and wins over the hover.
fn queue_host_style(state: RowState, tone: &str) -> String {
    let fill = if state.fill == RowFill::Rest {
        String::new()
    } else {
        format!("--row-fill: {};", row_fill(state, false))
    };
    format!("height: 100%; {fill} --row-divider: 1px; --queue-title-tone: {tone};")
}

/// The row button's style: the row's own insets, whose trailing pad the
/// stylesheet's hover grows for the Play control, and the right column's
/// width, which the hover releases.
fn queue_button_style() -> String {
    format!(
        "height: 100%; box-sizing: border-box; padding: 0 var(--queue-row-pad-end) 0 {ROW_INSET_PX}px; gap: {CELL_GAP_PX}px; border: 0; border-bottom: 1px solid var(--list-row-divider); border-radius: 0; text-align: left; font-size: {LEAF_ROW_FONT_PX}px; cursor: pointer; background: var(--row-fill);"
    )
}

/// One queue row: the host box, the row button with its ordinal, title, and
/// trailing cluster, and the hover controls beside the button. The row's fill,
/// its divider, its three acts, and its cursor reveal are the base's facts.
pub(super) fn queue_row(paint: &LevelRow<'_, QueueCells>) -> Element {
    let reveal = cursor_reveal(paint.state.cursor);
    let row = paint.row;
    let cells = &row.cells;
    let look = row_look(&row.extra);
    let playhead = consume_context::<Playhead>();
    let progress = row_progress(&row.extra, &playhead);
    if paint.ghost {
        return queue_ghost(paint, &look, progress);
    }
    let host_style = queue_host_style(paint.state, look.title);
    let button_style = queue_button_style();
    let ordinal = cells.number.clone().unwrap_or_default();
    let duration = cells
        .trailing
        .as_ref()
        .map(|trailing| trailing.text.clone())
        .unwrap_or_default();
    let mark = RowPlay::mark_of_queue(&row.extra.state).filter(|_| !row.extra.music);
    // The title's tone is the host's `--queue-title-tone`, so the stylesheet's
    // hover can repaint a played row's grey in the primary text.
    let title_css = format!(
        "font-family: var(--font-mono); font-size: {LEAF_ROW_FONT_PX}px; font-weight: {}; color: var(--queue-title-tone);",
        look.weight
    );
    // The right column: the duration and its mark, and the ring before them.
    // The stylesheet's hover releases the column's width and hides the trail,
    // so the ring sits just before the Play control, and the column paints
    // only the ring that remains.
    let column_style = format!(
        "width: var(--queue-right-col); gap: 6px; font-size: {COLUMN_FONT_PX}px; color: {};",
        look.ordinal
    );
    let press = paint.handlers.press;
    let double = paint.handlers.double;
    let context = paint.handlers.context;
    let actions = paint.actions.clone();
    let mut reveal = reveal;
    rsx! {
        div {
            class: "row-hover-host",
            style: "{host_style}",
            oncontextmenu: move |event: MouseEvent| context.call(event),
            ..row_attrs(paint),
            button {
                "type": "button",
                class: "row-hover-face relative flex w-full items-center overflow-hidden text-left whitespace-nowrap",
                style: "{button_style}",
                onclick: move |event: MouseEvent| press.call(event),
                ondoubleclick: move |_| double.call(()),
                onmounted: move |event: Event<MountedData>| reveal.set(Some(event)),
                span {
                    class: "shrink-0 text-right font-mono tabular-nums",
                    style: "width: {ORDINAL_COL_PX}px; font-size: {SMALL_FONT_PX}px; color: {look.ordinal};",
                    "data-ordinal": "",
                    {ordinal}
                }
                Truncate {
                    text: cells.title.clone(),
                    class: "min-w-0 flex-1",
                    css: title_css,
                    style: TextStyle::mono(LEAF_ROW_FONT_PX, look.weight),
                    attrs: vec![Attribute::new("data-list-title", "", None, false)],
                }
                span {
                    class: "shrink-0 flex items-center justify-end",
                    style: "{column_style}",
                    if let Some(percent) = progress {
                        // The row's only progress mark (design D3).
                        {progress_ring(&look, percent)}
                    }
                    PlayCluster { class: "row-hover-trail", play: mark,
                        span {
                            class: "text-right font-mono tabular-nums",
                            "data-duration": "",
                            {duration}
                        }
                    }
                }
            }
            {actions}
        }
    }
}

/// One drag ghost's card: the title with the ring after it and the percent, as
/// the old queue's ghost painted them. The ghost names no ordinal and no right
/// column, and it paints no hover control: it is the card the drop would leave,
/// not a row under the pointer.
fn queue_ghost(paint: &LevelRow<'_, QueueCells>, look: &RowLook, progress: Option<i64>) -> Element {
    let cells = &paint.row.cells;
    let host_style = row_host_style(&row_fill(paint.state, false), 1.0);
    let button_style = queue_button_style();
    let title_css = format!(
        "font-family: var(--font-mono); font-size: {LEAF_ROW_FONT_PX}px; font-weight: {}; color: {};",
        look.weight,
        ef_var(EfToken::Fg)
    );
    rsx! {
        div {
            class: "row-hover-host",
            style: "{host_style}",
            button {
                "type": "button",
                class: "row-hover-face relative flex w-full items-center overflow-hidden text-left whitespace-nowrap",
                style: "{button_style}",
                span {
                    class: "flex min-w-0 flex-1 items-center",
                    style: "gap: 6px;",
                    Truncate {
                        text: cells.title.clone(),
                        class: "min-w-0 flex-1",
                        css: title_css,
                        style: TextStyle::mono(LEAF_ROW_FONT_PX, look.weight),
                        attrs: vec![Attribute::new("data-list-title", "", None, false)],
                    }
                    if let Some(percent) = progress {
                        {progress_ring(look, percent)}
                    }
                }
                if let Some(percent) = progress {
                    span {
                        class: "shrink-0 font-mono tabular-nums",
                        style: "font-size: {GHOST_PERCENT_PX}px; color: {ef_var(EfToken::Orange)};",
                        "data-ghost-percent": "",
                        "{percent}%"
                    }
                }
            }
        }
    }
}
