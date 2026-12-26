//! TREE's root row (change `tree-list-visual-hierarchy` design D1, D6): a tree
//! list's level-1 row — a series under a Shows section, an artist under a Music
//! collection, a playlist on the Playlists screen. It is the tree's flat
//! surface: the art thumb, the title over its subtitle, the trailing meta at the
//! row's right end, and no line and no rail anywhere on it, so depth reads from
//! the indent above the row and the well below it.
//!
//! It paints the parts of the base's flat row a tree root uses, and none of the
//! ones it does not: the Large layout's description belongs to a list that lays
//! its rows out by column, and a tree names no List layout. The Fact columns
//! paint only where the frame's header names them, so a tree that names none
//! (Music, Shows, Playlists) paints none.
//!
//! The row's left padding is its own [`TreeExtra::Item`] inset (design D1): a
//! root under a band starts at 30 px, one indent in from the band's text, and a
//! depth-0 root keeps the tree's 14 px. Its meta is the tree's mono 11 px in the
//! foreground token.
//!
//! A tray row is a banded root that carries a play state, such as an episode
//! under a show. It sits on the well's darker fill and leads with its play
//! mark, which starts at [`TREE_TRAY_INSET_PX`]. Its trailing text stands alone
//! at the right end, with no cluster.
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
    ROW_GAP_PX, cluster, face_class, fact_cell, flat_title_block, plain_trail, row_fill,
    row_host_style, row_markers, title, toggle_hover_end, trail_class, tree_row_thumb,
};
use crate::window::components::list::row::LevelRow;
use crate::window::components::list::{ListRow, RowExtra};
use crate::window::components::play_mark::{PlayMark, RowPlay, episode_progress};
use crate::window::components::tree_row::TREE_ROW_FONT_PX;
use crate::window::library::LIBRARY_ROW_TITLE_WEIGHT;
use crate::window::theme::{EfToken, canvas_var, ef_var};

use super::geometry::{TREE_INSET_PX, TREE_TRAY_INSET_PX};
use super::{TreeExtra, WellInset, indent_px};

/// Whether `row` is a tray row (design D1): a banded root that carries a play
/// state, such as an episode under a show.
fn is_tray_row(row: &ListRow<GuiRowKey, TreeExtra>) -> bool {
    matches!(
        row.extra,
        TreeExtra::Item {
            inset: WellInset::Banded,
            ..
        }
    ) && row.play.is_some()
}

/// A tree root row: the thumb, the title block, the trailing meta, and the
/// row's marks, in the hover host.
pub(super) fn root(paint: &LevelRow<'_, TreeExtra>) -> Element {
    let row = paint.row;
    let state = paint.state;
    let handlers = paint.handlers;
    let mut reveal = paint.reveal;
    let actions = paint.actions.clone();
    let tray = is_tray_row(row);

    // The row's fill (design D3, D6): the level's rest fill, the shared
    // selection fill, and the same precedence every list row has. A tray row
    // takes the nested fill, the well's darker tone; every other root takes
    // the level's rest fill.
    let fill = row_fill(state, tray);
    // The host's style (design D6): no divider, and no rail — the tree has
    // neither, and the line under a group belongs to a flat list.
    let host_style = match toggle_hover_end(row) {
        Some(end) => format!("{} --row-hover-end: {end}px;", row_host_style(&fill, 0.0)),
        None => row_host_style(&fill, 0.0),
    };

    // The row box (design D2, D6): the inset's own left padding, the list's
    // right padding, and the tree's one gap between the thumb and the text.
    let indent = if tray {
        TREE_TRAY_INSET_PX
    } else {
        indent_px(row)
    };
    let row_style = format!(
        "height: 100%; box-sizing: border-box; padding: 0 {TREE_INSET_PX}px 0 {indent}px; gap: {ROW_GAP_PX}px; border: 0; border-radius: 0; text-align: left; font-size: {TREE_ROW_FONT_PX}px; cursor: pointer; background: var(--row-fill);"
    );

    // The row's play look (design D6): the title's tone and weight and the
    // subtitle's tone come from the one play derivation, as the base's flat row
    // takes them.
    let play = row.play.as_ref();
    let row_play = play.map(RowPlay::of_row);
    let (title_css, title_weight) = title(play, &canvas_var("text"), LIBRARY_ROW_TITLE_WEIGHT);
    let subtitle_tone = row_play.map_or_else(
        || ef_var(EfToken::Fg).to_owned(),
        |play| play.secondary_tone().to_owned(),
    );
    // A tree offers no List layout (design D6): the title block paints no
    // description line, and takes the row's remaining width.
    let title = flat_title_block(
        &row.cells,
        &title_css,
        title_weight,
        &subtitle_tone,
        None,
        None,
        row.playing,
    );

    // The trailing meta (design D2, D3, D6): the foreground tone on every row.
    let tone = ef_var(EfToken::Fg);
    let covered = !row.hover_actions.actions.is_empty();
    let class = trail_class(covered);
    let mark = play.and_then(RowPlay::mark_of_row);
    // A tray row paints its trailing text alone, with no mark beside it: the
    // mark leads the row instead.
    let trail = if tray {
        plain_trail(row.cells.trailing.as_ref(), tone, class)
    } else {
        let text_class = if row_play.is_some() {
            trail_class(false)
        } else {
            class
        };
        let text = plain_trail(row.cells.trailing.as_ref(), tone, text_class);
        cluster(row_play, mark, class, text)
    };

    // The progress run (design D6): the thumb paints it when the row has art.
    // A tray row with no art paints it as the mark's ring instead, so an
    // in-progress episode keeps its progress in view.
    let progress = play.and_then(episode_progress);
    let thumb = tree_row_thumb(row.art.as_ref(), progress.map(f32::from));
    let lead = tray.then(|| {
        let ring = if row.art.is_some() { None } else { progress };
        rsx! { PlayMark { play: mark, progress: ring } }
    });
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
                if let Some(lead) = lead {
                    {lead}
                }
                {thumb}
                {title}
                // The Fact columns the row's width holds, between the title and
                // the trail (change `movies-grouped-tree-view` design D5).
                for cell in row.fact_columns.iter() {
                    {fact_cell(cell)}
                }
                if let Some(trail) = trail {
                    {trail}
                }
                {extra}
            }
            {actions}
        }
    }
}
