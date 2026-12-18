//! QUEUE's row painter (design D2, D4, D9, D10): the queue row's own look,
//! named through
//! [`RowPainter`](crate::window::components::list::private::RowPainter), so the
//! padded ordinal, the title, and the trailing cluster — the progress ring, the
//! play mark, and the duration — stay the level's own while the row's mechanics
//! stay the base's: the fill tokens, the hover controls, the three acts, the
//! pointer marker, the divider, and the carried state a reorder's rows paint
//! while the drag runs. The level paints the hover fill and the hovered row's
//! layout, because the queue's own look differs from the base's there.
//!
//! The look is the delineated queue row's: the row leads with its two-digit
//! ordinal, carries one title line, and paints the duration in its right column
//! with the ring and the mark beside it (design D3 of `gui-delineated-rows`;
//! user request 2026-11-23). The type is the one scale (D1 of
//! `gui-ui-refresh`): the ordinal and the duration are numbers, so they paint
//! the small number role, and the title is a name, so it paints the sans face —
//! the medium body role at rest and the plain body role once the row is played
//! through (design D7's queue column). The now-playing row paints the green
//! title on the active fill and every other row the primary text or the grey
//! the shared [`RowPlay`] derivation gives it, so no painter restates the rule.
//! The ring follows the playhead on the playing row and the frame's percent on
//! an in-progress one; a music row paints the ring and no played mark.
//!
//! The row's fill is the base's ([`row_fill`]): the active, marked, or rest fill
//! the level's root token values name. The hover is the stylesheet's
//! (`gui-component-architecture` task 10.2): a resting row paints no inline
//! `--row-fill`, so the level root's rest fill holds until the pointer rests on
//! the row, and `assets/app.css` then paints the Queue's hovered fill, releases
//! the right column, and grows the trailing pad for the shared Play control — so
//! the ring sits just before the control. A now-playing row's active fill and a
//! marked row's raised fill are inline, so they win over the hover, as the old
//! queue's one look did. No colour, size, or radius is
//! named outside a token or a part constant.

use dioxus_native::prelude::*;

use crate::bridge::frame::queue::GuiSemanticState;
use crate::window::components::cursor_reveal::cursor_reveal;
use crate::window::components::list::host::row_fill;
use crate::window::components::list::role_name;
use crate::window::components::list::row::{LevelRow, RowFill, RowState};
use crate::window::components::play_mark::{PlayCluster, RowPlay};
use crate::window::components::progress_ring::{RingGeometry, ring_svg};
use crate::window::components::row_hover_actions::ROW_HOVER_ACTION_PX;
use crate::window::playhead::Playhead;
use crate::window::theme::{EfToken, ef_var};
use crate::window::tokens::TypeRole;
use crate::window::truncate::Truncate;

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

/// The progress ring's geometry in logical pixels (design D3): a 14 px box, a
/// 6 px radius, and a 2.5 px stroke.
const RING: RingGeometry = RingGeometry {
    size: 14.0,
    radius: 6.0,
    stroke: 2.5,
};

/// The colour set one queue row paints in (design D3): the now-playing row's
/// green title and green ring on the active fill, a played row's grey title at
/// the plain body role, and every other row the primary text at the medium body
/// role. The ordinal and the ring's track are shared.
struct RowLook {
    title: &'static str,
    title_role: TypeRole,
    ordinal: &'static str,
    track: &'static str,
    fill: &'static str,
}

/// The title's role (D1 of `gui-ui-refresh`, design D7's queue column): a queue
/// title is a name, so it never paints the mono face. A row that carries no play
/// state — the now-playing row, and a music row the played look is exempt from —
/// and an unplayed one paint the medium body role, and a played row the plain
/// body role, so a played title stays the lighter one it has always been.
fn title_role(play: Option<RowPlay>) -> TypeRole {
    match play {
        Some(RowPlay::Played) => TypeRole::Body,
        Some(RowPlay::Unplayed) | None => TypeRole::BodyMedium,
    }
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
            title_role: title_role(None),
            ordinal: ef_var(EfToken::Grey2),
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
        title_role: title_role(play),
        ordinal: ef_var(EfToken::Grey2),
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

/// The row's progress ring (design D3): the shared ring in the row's track and
/// fill tokens. The percent clamps to the circle.
fn progress_ring(look: &RowLook, percent: i64) -> Element {
    let fraction = f32::from(u8::try_from(percent.clamp(0, 100)).unwrap_or(0)) / 100.0;
    let size = RING.size;
    rsx! {
        span {
            class: "relative shrink-0",
            style: "width: {size}px; height: {size}px;",
            "data-progress": "{percent}",
            {ring_svg(RING, fraction, look.track, look.fill, "absolute inset-0 -rotate-90")}
        }
    }
}

/// The row's own hooks: the role marker the base's rows paint, the playing
/// marker while the row carries the now-playing fact, and the carried marker
/// while the armed drag carries the row (gui-native-drag-and-drop design D7).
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
    if paint.state.carried {
        attrs.push(Attribute::new("data-list-carried", "", None, false));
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
/// stylesheet's hover grows for the Play control, the row's rest role (D1 of
/// `gui-ui-refresh`), which the cells' own roles paint over, and the right
/// column's width, which the hover releases.
fn queue_button_style() -> String {
    format!(
        "height: 100%; box-sizing: border-box; padding: 0 var(--queue-row-pad-end) 0 {ROW_INSET_PX}px; gap: {CELL_GAP_PX}px; border: 0; border-bottom: 1px solid var(--list-row-divider); border-radius: 0; text-align: left; {} cursor: pointer; background: var(--row-fill);",
        TypeRole::BodyMedium.css()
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
    // hover can repaint a played row's grey in the primary text. The title
    // paints and measures the one role (D1 of `gui-ui-refresh`), so its cut
    // lands where the paint shows it.
    let title_css = format!("{} color: var(--queue-title-tone);", look.title_role.css());
    // The right column: the duration and its mark, and the ring before them, in
    // the small number role — a time is a number (D1 of `gui-ui-refresh`). The
    // stylesheet's hover releases the column's width and hides the trail, so
    // the ring sits just before the Play control, and the column paints only
    // the ring that remains.
    let column_style = format!(
        "width: var(--queue-right-col); gap: 6px; {} color: {};",
        TypeRole::SmallNumber.css(),
        look.ordinal
    );
    // The ordinal's column: the padded two-digit number, at its own width.
    let ordinal_style = format!(
        "width: {ORDINAL_COL_PX}px; {} color: {};",
        TypeRole::SmallNumber.css(),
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
                    class: "shrink-0 text-right tabular-nums",
                    style: "{ordinal_style}",
                    "data-ordinal": "",
                    {ordinal}
                }
                Truncate {
                    text: cells.title.clone(),
                    class: "min-w-0 flex-1",
                    css: title_css,
                    style: look.title_role.text_style(),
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
                            class: "text-right tabular-nums",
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
