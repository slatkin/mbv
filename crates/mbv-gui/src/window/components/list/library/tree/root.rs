//! TREE's root row (change `tree-list-visual-hierarchy` design D1, D6): a tree
//! list's level-1 row — a series under a Shows section, an artist under a Music
//! collection, a playlist on the Playlists screen. It is the tree's flat
//! surface: the art thumb, the title over its subtitle, the trailing meta at the
//! row's right end, and no line and no rail anywhere on it, so depth reads from
//! the indent above the row and the well below it.
//!
//! It paints the parts of the base's flat row a tree root uses, and none of the
//! ones it does not: the Fact columns and the Large layout's description belong
//! to a list that lays its rows out by column, and a tree names no List layout.
//!
//! The row's left padding is its own [`TreeExtra::Item`] inset (design D1): a
//! root under a band starts at 30 px, one indent in from the band's text, and a
//! depth-0 root keeps the tree's 14 px. Its meta is the tree's mono 11 px in
//! `--ef-grey0` at rest, and the play state's own trail tone on a row that
//! carries one, so a Recent item keeps the played or resume mark beside it.
//!
//! It keeps the base's rule for a row whose only hover control is its toggle:
//! the control sits clear of the meta instead of covering it, through the
//! base's own [`toggle_hover_end`] measurement.
//!
//! The tree level paints the row through its sealed `paint_row` hook, so the
//! shared row host carries no tree look.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiRowKey;
use crate::window::components::list::host::{
    ROW_GAP_PX, cluster, face_class, flat_title_block, row_fill, row_host_style, row_markers,
    title, toggle_hover_end, trail_class, tree_row_thumb,
};
use crate::window::components::list::row::LevelRow;
use crate::window::components::list::{ListRow, RowExtra};
use crate::window::components::play_mark::{RowPlay, episode_progress};
use crate::window::components::tree_row::TREE_ROW_FONT_PX;
use crate::window::library::LIBRARY_ROW_TITLE_WEIGHT;
use crate::window::theme::{EfToken, canvas_var, ef_var};

use super::geometry::TREE_INSET_PX;
use super::{TreeExtra, WellInset};

/// The row's right padding, in logical pixels (design D2, D6): the list's own
/// right inset, the same 14 px the tree starts at.
const ROOT_PADDING_PX: f32 = TREE_INSET_PX;

/// The trailing meta's font size, in CSS pixels (design D2, D3): the tree's
/// mono 11 px, the size its well facts, index, and duration read at.
const META_FONT_PX: f32 = 11.0;

/// A tree root row: the thumb, the title block, the trailing meta, and the
/// row's marks, in the hover host.
pub(super) fn root(paint: &LevelRow<'_, TreeExtra>) -> Element {
    let row = paint.row;
    let state = paint.state;
    let handlers = paint.handlers;
    let mut reveal = paint.reveal;
    let actions = paint.actions.clone();

    // The row's fill (design D3, D6): the level's rest fill, the shared
    // selection fill, and the same precedence every list row has. A root is no
    // well row, so it never takes the nested fill.
    let fill = row_fill(state, false);
    // The host's style (design D6): no divider, and no rail — the tree has
    // neither, and the line under a group belongs to a flat list.
    let host_style = match toggle_hover_end(row) {
        Some(end) => format!("{} --row-hover-end: {end}px;", row_host_style(&fill, 0.0)),
        None => row_host_style(&fill, 0.0),
    };

    // The row box (design D2, D6): the inset's own left padding, the list's
    // right padding, and the tree's one gap between the thumb and the text.
    let indent = indent_px(row);
    let row_style = format!(
        "height: 100%; box-sizing: border-box; padding: 0 {ROOT_PADDING_PX}px 0 {indent}px; gap: {ROW_GAP_PX}px; border: 0; border-radius: 0; text-align: left; font-size: {TREE_ROW_FONT_PX}px; cursor: pointer; background: var(--row-fill);"
    );

    // The row's play look (design D6): the title's tone and weight and the
    // subtitle's tone come from the one play derivation, as the base's flat row
    // takes them.
    let play = row.play.as_ref();
    let row_play = play.map(RowPlay::of_row);
    let (title_css, title_weight) = title(play, &canvas_var("text"), LIBRARY_ROW_TITLE_WEIGHT);
    let subtitle_tone = row_play.map_or_else(
        || canvas_var("muted"),
        |play| play.secondary_tone().to_owned(),
    );
    // A tree offers no List layout (design D6): the title block paints no Fact
    // column and no description line, and takes the row's remaining width.
    let title = flat_title_block(
        &row.cells,
        &title_css,
        title_weight,
        &subtitle_tone,
        None,
        None,
    );

    // The trailing meta (design D2, D3, D6): the root's grey at rest, and the
    // play state's own trail tone on a row that carries one.
    let tone = row_play
        .and_then(RowPlay::trail_tone)
        .map_or_else(|| ef_var(EfToken::Grey0).to_owned(), str::to_owned);
    let covered = !row.hover_actions.actions.is_empty();
    let class = trail_class(covered);
    let text_class = if row_play.is_some() {
        trail_class(false)
    } else {
        class
    };
    let text = trailing_meta(row, &tone, text_class);
    let mark = play.and_then(RowPlay::mark_of_row);
    let trail = cluster(row_play, mark, class, text);

    let thumb = tree_row_thumb(
        row.art.as_ref(),
        play.and_then(episode_progress).map(f32::from),
        row_play.and_then(RowPlay::thumb_opacity),
    );
    let extra = row.extra.paint(&row.cells);
    let row_class = face_class(row.expandable);
    let press = handlers.press;
    let double = handlers.double;
    let context = handlers.context;
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{host_style}",
            button {
                "type": "button",
                class: "{row_class}",
                style: "{row_style}",
                onclick: move |event: MouseEvent| press.call(event),
                ondoubleclick: move |_| double.call(()),
                oncontextmenu: move |event: MouseEvent| context.call(event),
                onmounted: move |event: Event<MountedData>| reveal.set(Some(event)),
                ..row_markers(row, state),
                {thumb}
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

/// The row's left inset (design D1): the fact the walk recorded on it, and the
/// tree's own inset on a row that carries none.
fn indent_px(row: &ListRow<GuiRowKey, TreeExtra>) -> f32 {
    match &row.extra {
        TreeExtra::Item { inset, .. } => inset.indent_px(),
        TreeExtra::None | TreeExtra::Rename { .. } => WellInset::default().indent_px(),
    }
}

/// The row's trailing meta (design D2, D3): the neutral row's trailing text in
/// the tree's mono 11 px at `tone`. `class` carries the hover swap, so the meta
/// steps aside for the row's own controls as every other row's text does.
fn trailing_meta(
    row: &ListRow<GuiRowKey, TreeExtra>,
    tone: &str,
    class: &'static str,
) -> Option<Element> {
    let trailing = row
        .cells
        .trailing
        .as_ref()
        .filter(|trailing| !trailing.text.is_empty())?;
    let text = trailing.text.clone();
    Some(rsx! {
        span {
            class: "{class}",
            style: "font-size: {META_FONT_PX}px; color: {tone};",
            "data-list-trailing": "{text}",
            "{text}"
        }
    })
}
