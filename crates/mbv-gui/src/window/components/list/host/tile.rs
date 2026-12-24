//! LIST BASE's Thumbnails tile (gui-library-first-layout design D9): one tile
//! of a tile row, painted through the row host.
//!
//! A tile is a column: the item's art box at the pixels the level's grid gave
//! it, then the title band beneath it inside the tile's own height. The art box
//! is the item's media shape on every thumb state — 2:3 for a video item and
//! square for an audio one — so a tile whose image is still loading, missing,
//! or absent keeps its item's shape, and a mixed row's audio tiles top-align
//! square with their own titles directly beneath them. The bottom of the tile
//! row stays empty: the row's gap is the tile row's own height, above the tiles.
//!
//! Everything else is the row's own, because every tile is a row of the level's
//! model: the fill the base's [`row_fill`] picks, the three acts the host built
//! for the tile's key, the hover controls the host built for it, the played look
//! and the art's opacity through [`RowPlay`], the played or unplayed mark, and
//! the resume run the art box paints along its bottom edge. A tile starts no
//! drag: a level that paints tile rows passes no sink to its row build, so no
//! row box exists to resolve a drop against.

use dioxus_native::prelude::*;

use crate::window::components::list::TileBox;
use crate::window::components::play_mark::{
    PLAY_MARK_GAP_PX, PlayMark, RowPlay, episode_progress, playing_bars,
};
use crate::window::components::tree_row::TREE_ROW_FONT_PX;
use crate::window::library::LIBRARY_ROW_TITLE_WEIGHT;
use crate::window::theme::canvas_var;
use crate::window::truncate::{TextStyle, Truncate};

use super::cells;
use super::thumb;
use super::{LevelRow, RowExtra, row_fill, row_host_style, row_markers};

/// One tile's inset inside its box, in logical pixels: the title's inset from
/// the art box's edges, so a title never touches its neighbour's.
const TILE_TITLE_INSET_PX: f32 = 2.0;

/// One tile of a Thumbnails tile row (design D9), painted from the box the
/// level's grid gave it: the art box in the item's shape, the title band under
/// it, the row's mark, and the row's own fills, hover controls, and acts.
pub(super) fn tile<Extra: RowExtra>(paint: &LevelRow<'_, Extra>, tile_box: TileBox) -> Element {
    let row = paint.row;
    let play = row.play.as_ref();
    let row_play = play.map(RowPlay::of_row);
    // The title's played look: the tone and weight `RowPlay` derives, as the
    // flat row's title block paints them.
    let (title_tone, title_weight) =
        cells::title(play, &canvas_var("text"), LIBRARY_ROW_TITLE_WEIGHT);
    let title_css = format!("color: {title_tone}; font-weight: {title_weight};");
    let fill = row_fill(paint.state, false);
    let face_style = format!(
        "height: 100%; box-sizing: border-box; border: 0; padding: 0; background: var(--row-fill); text-align: left; cursor: pointer; display: flex; flex-direction: column; align-items: stretch; overflow: hidden; font-size: {TREE_ROW_FONT_PX}px;"
    );
    // The title band: the rest of the tile's height under its art box, holding
    // the title and the row's mark at the trailing end.
    let band_height = tile_box.height - tile_box.art_height;
    let band_style = format!(
        "height: {band_height}px; box-sizing: border-box; display: flex; align-items: center; gap: {PLAY_MARK_GAP_PX}px; padding: 0 {TILE_TITLE_INSET_PX}px; overflow: hidden;"
    );
    let art = thumb::tile_thumb(
        row.art.as_ref(),
        tile_box.width,
        tile_box.art_height,
        play.and_then(episode_progress).map(f32::from),
        row_play.and_then(RowPlay::thumb_opacity),
    );
    let mark = play.and_then(RowPlay::mark_of_row);
    let actions = paint.actions.clone();
    let press = paint.handlers.press;
    let double = paint.handlers.double;
    let context = paint.handlers.context;
    let mut reveal = paint.reveal;
    rsx! {
        div {
            class: "row-hover-host row-hover-row",
            style: "{row_host_style(&fill, 0.0)}",
            "data-list-tile": "",
            button {
                "type": "button",
                class: "row-hover-face w-full",
                style: "{face_style}",
                onclick: move |event: MouseEvent| press.call(event),
                ondoubleclick: move |_| double.call(()),
                oncontextmenu: move |event: MouseEvent| context.call(event),
                onmounted: move |event: Event<MountedData>| reveal.set(Some(event)),
                ..row_markers(row, paint.state),
                {art}
                span {
                    style: "{band_style}",
                    if row.playing {
                        span {
                            class: "flex flex-none items-center",
                            {playing_bars()}
                        }
                    }
                    Truncate {
                        text: row.cells.title.clone(),
                        class: "min-w-0 flex-1",
                        css: title_css,
                        style: TextStyle::sans(TREE_ROW_FONT_PX, title_weight),
                        attrs: vec![Attribute::new("data-list-title", "", None, false)],
                    }
                    PlayMark { play: mark }
                }
            }
            {actions}
        }
    }
}
