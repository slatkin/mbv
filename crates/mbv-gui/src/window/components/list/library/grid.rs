//! LIBRARY LIST's Thumbnails grid (gui-library-first-layout design D9): the
//! display rows a Thumbnails list windows, and the pixels they paint at.
//!
//! A Thumbnails list paints the rows its filter kept as display rows: a run of
//! up to `cols` item rows is one tile row, and every other row — a heading, a
//! spacer, a draft field row — is a display row of its own that ends the run
//! before it, so a letter bucket or a Home section always starts a new tile
//! row. Tiles are row-major, so the display rows hold the items in the frame's
//! paint order, and a list with no row paints no display row.
//!
//! The geometry is explicit pixels from the measured row width, never CSS:
//! `cols` is `max(1, floor((width + 16) / (160 + 16)))` and a tile is
//! `(width - (cols - 1) * 16) / cols` wide. A tile's art box takes its item's
//! media shape — a video item's box is 2:3 and an audio item's is square — and
//! a tile row is as tall as its tallest art box plus the 36 px title band under
//! it and the 16 px gap below it. A mixed row of video and audio tiles
//! therefore keeps the video height, and its audio tiles top-align with a
//! square box and their own title directly beneath it. A width of zero or less
//! — a scroller the list has not measured yet — is one column of no width, so
//! nothing divides by zero, no size goes negative, and no column count is zero.
//!
//! The width is the width a row has inside the scroller's padding, which is
//! [`row_width`](super::view::row_width)'s answer, so the grid and the Fact
//! column fit of the other layouts read one number.
//!
//! ## The painted tile rows
//!
//! A tile row reaches the viewport as the rows of the base's model
//! ([`viewport_rows`]): one row per tile, in row-major order, each carrying the
//! box it paints in ([`TileBox`]) — the tile that opens the row carries the
//! display row's height, and the tiles after it paint inside that box. Every
//! tile is therefore still one row of the level's model: its own key, cells,
//! fill, art state, play state, hover actions, and layout, so the viewport
//! windows one tile row as one display row while every tile keeps its own
//! identity, its own art, and its own acts. [`Tile`] keeps the item's whole row
//! beside the media kind its box is shaped for, so the paint reads no projection
//! again.

use mbv_emby_model::saturating_i64_from_f64;

use crate::bridge::frame::list::{GuiListFrame, GuiRowKey, GuiRowMediaKind, GuiRowThumbFrame};
use crate::gui_core::GuiListLayout;
use crate::window::components::list::host::media_of;
use crate::window::components::list::{ListRow, TileBox, role_takes_press};

use super::rows::painted_rows;

#[cfg(test)]
mod tests;

/// The gap between two tiles of a tile row, in logical pixels (design D9).
const TILE_GAP_PX: f32 = 16.0;

/// The narrowest tile a tile row holds, in logical pixels: the divisor the
/// column count comes from (design D9).
const TILE_MIN_WIDTH_PX: f32 = 160.0;

/// The band a tile's title paints in, under its art box, in logical pixels
/// (design D9).
const TILE_TITLE_BAND_PX: f32 = 36.0;

/// The gap below a tile row, in logical pixels (design D9).
const TILE_ROW_GAP_PX: f32 = 16.0;

/// A video tile's art box height as a multiple of its width: the 2:3 box the
/// Emby poster and the portrait cover fill (design D9). An audio tile's box is
/// square, so its multiple is one and needs no constant.
const VIDEO_ART_RATIO: f32 = 1.5;

/// The grid one measured row width holds (design D9): the tiles in a tile row
/// and the width each one paints at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct GridHeights {
    /// The number of tiles in one tile row, at least one.
    pub cols: usize,
    /// A tile's width, in logical pixels.
    pub tile_width: f32,
}

impl GridHeights {
    /// The height `media`'s art box takes at this column width, in logical
    /// pixels (design D9): 2:3 for a video item and square for an audio one.
    #[must_use]
    pub fn art_height(self, media: GuiRowMediaKind) -> f32 {
        match media {
            GuiRowMediaKind::Video => self.tile_width * VIDEO_ART_RATIO,
            GuiRowMediaKind::Audio | GuiRowMediaKind::Book => self.tile_width,
        }
    }
}

/// The height a tile row whose tallest art box is `art_height` paints at, in
/// logical pixels (design D9): that art box, the title band under it, and the
/// row's gap.
#[must_use]
fn tile_row_height(art_height: f32) -> f32 {
    art_height + TILE_TITLE_BAND_PX + TILE_ROW_GAP_PX
}

/// The grid the measured row width `width` holds (design D9).
///
/// `width` is [`row_width`](super::view::row_width)'s answer — the width inside
/// the scroller's padding, not the scroller's border box. A width of zero or
/// less is a list that has not been measured yet: one column of no width, so
/// the grid paints no art and no row goes negative. The column count takes the
/// gaps out of the width before it divides, so a measured width leaves every
/// tile at least [`TILE_MIN_WIDTH_PX`] wide; the clamp only absorbs a width
/// narrower than one tile, where a single column takes the width it has.
#[must_use]
pub(super) fn grid_heights(width: f32) -> GridHeights {
    let width = width.max(0.0);
    let cols = column_count(width);
    let slots = f32::from(u16::try_from(cols).unwrap_or(u16::MAX));
    let tile_width = ((width - (slots - 1.0) * TILE_GAP_PX) / slots).max(0.0);
    GridHeights { cols, tile_width }
}

/// The number of tiles a tile row of `width` logical pixels holds (design D9):
/// `max(1, floor((width + TILE_GAP_PX) / (TILE_MIN_WIDTH_PX + TILE_GAP_PX)))`,
/// so a list narrower than one tile, and a list with no measured width, still
/// holds one column.
fn column_count(width: f32) -> usize {
    let fit = ((width + TILE_GAP_PX) / (TILE_MIN_WIDTH_PX + TILE_GAP_PX)).floor();
    usize::try_from(saturating_i64_from_f64(f64::from(fit)))
        .unwrap_or(1)
        .max(1)
}

/// One tile of a tile row (design D9): the item's own row, and the media kind
/// its art box is shaped for beside it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Tile {
    /// The item's painted row: its key, its cells and Fact columns, its
    /// description, its play state and span, its art, its hover actions, and
    /// its layout.
    pub row: ListRow<GuiRowKey, ()>,
    /// The media kind the tile's art box is shaped for (design D9): the row's
    /// art carries it on every state, so a tile whose image is still loading
    /// keeps its item's shape.
    pub media: GuiRowMediaKind,
}

impl Tile {
    /// The height the tile's art box takes at `grid`, in logical pixels (design
    /// D9): the tile's width in the item's media shape, so a video tile is 2:3
    /// and an audio one is square. The box's width is the grid's own
    /// [`tile_width`](GridHeights::tile_width).
    #[must_use]
    fn art_height(&self, grid: GridHeights) -> f32 {
        grid.art_height(self.media)
    }
}

/// One tile row (design D9): its tiles in row-major order, and the height the
/// row paints at.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct TileRow {
    /// The row's tiles, in row-major order; a tile row holds at least one.
    pub tiles: Vec<Tile>,
    /// The row's height, in logical pixels: its tallest art box, the title band
    /// under it, and the gap below it.
    pub height: f32,
}

impl TileRow {
    /// The tile row `tiles` paint as (design D9): the tallest art box in the
    /// row decides its height, so a mixed row of video and audio tiles keeps
    /// the video height and its audio tiles top-align.
    fn new(tiles: Vec<Tile>, grid: GridHeights) -> Self {
        let tallest = tiles
            .iter()
            .map(|tile| tile.art_height(grid))
            .fold(0.0_f32, f32::max);
        Self {
            height: tile_row_height(tallest),
            tiles,
        }
    }
}

/// One display row of a Thumbnails list (design D9): a run of item tiles, or
/// the structural row that ends the run before it and paints as the row is.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum DisplayRow {
    /// A heading, a spacer, or a draft field row, painted as it is. Boxed
    /// because a display row is a tile row far more often than a structural
    /// row, and a [`ListRow`] is several times its size.
    Structural(Box<ListRow<GuiRowKey, ()>>),
    /// A row-major run of at most `cols` item tiles.
    Tiles(TileRow),
}

/// The rows a Library list paints at the measured row width `width` (design D6,
/// D8, D9): the frame's rows narrowed by `filter`, as the grid's display rows
/// when the frame names the Thumbnails layout, and as the rows themselves
/// otherwise. Compact, Large, and a list with no layout paint the rows they
/// always painted, so the grid is the one place a layout changes the row model.
#[must_use]
pub(super) fn library_rows(
    frame: &GuiListFrame,
    filter: &str,
    width: f32,
) -> Vec<ListRow<GuiRowKey, ()>> {
    let rows = painted_rows(frame, filter, width);
    if frame.header.layout != Some(GuiListLayout::Thumbnails) {
        return rows;
    }
    let grid = grid_heights(width);
    viewport_rows(display_rows(&rows, grid), grid)
}

/// The display rows `rows` paint as, at `grid` (design D9): the item rows in
/// row-major runs of at most `grid.cols`, and every other row as a display row
/// of its own, which ends the run before it. An item row is one that takes a
/// press, so a heading, a spacer, and a draft field row are structural.
///
/// A run of exactly `cols` tiles closes where it reaches the column count, and
/// a trailing run of fewer tiles stays a tile row of the tiles it holds, so no
/// item row is dropped and the item order is the frame's own.
#[must_use]
pub(super) fn display_rows(rows: &[ListRow<GuiRowKey, ()>], grid: GridHeights) -> Vec<DisplayRow> {
    let mut built = Vec::with_capacity(rows.len());
    let mut run: Vec<Tile> = Vec::with_capacity(grid.cols);
    for row in rows {
        if !role_takes_press(row.role) {
            push_run(&mut built, &mut run, grid);
            built.push(DisplayRow::Structural(Box::new(row.clone())));
            continue;
        }
        run.push(tile(row.clone()));
        if run.len() >= grid.cols {
            push_run(&mut built, &mut run, grid);
        }
    }
    push_run(&mut built, &mut run, grid);
    built
}

/// One item row as a tile (design D9): its media kind comes from the row's own
/// art, and its box from the grid at paint time.
fn tile(row: ListRow<GuiRowKey, ()>) -> Tile {
    let media = media_kind(row.art.as_ref());
    Tile { row, media }
}

/// The media kind a tile's art box is shaped for, from the row's own art
/// (design D9): every thumb state carries it, so the box is known before the
/// image arrives and for an image shaped unlike its item. A row with no art
/// thumb — a nested row — takes the square box, the smaller of the two shapes.
fn media_kind(art: Option<&GuiRowThumbFrame>) -> GuiRowMediaKind {
    art.map_or(GuiRowMediaKind::Audio, media_of)
}

/// Close the tile run `run` into a tile row and start the next one (design D9):
/// an empty run adds no display row, so two adjacent structural rows paint
/// nothing between them and a trailing partial run still paints.
fn push_run(built: &mut Vec<DisplayRow>, run: &mut Vec<Tile>, grid: GridHeights) {
    if run.is_empty() {
        return;
    }
    built.push(DisplayRow::Tiles(TileRow::new(std::mem::take(run), grid)));
}

/// The rows the viewport paints for `rows` at `grid` (design D9): a structural
/// display row is the row it is, and a tile row is its tiles in row-major order,
/// each with the box it paints in. The tile that opens a tile row carries the
/// display row's height as its extra height — a Thumbnails list's role heights
/// are zero ([`library_heights`](super::heights::library_heights)) — and every
/// tile of the run carries its own art box, so the viewport windows the run as
/// one display row while the row host paints each tile.
#[must_use]
pub(super) fn viewport_rows(
    rows: Vec<DisplayRow>,
    grid: GridHeights,
) -> Vec<ListRow<GuiRowKey, ()>> {
    let mut built = Vec::with_capacity(rows.len());
    for display in rows {
        match display {
            DisplayRow::Structural(row) => built.push(*row),
            DisplayRow::Tiles(tile_row) => push_tiles(&mut built, tile_row, grid),
        }
    }
    built
}

/// One tile row's tiles as the rows the viewport paints (design D9): the first
/// tile carries the tile row's height and the rest carry none, and each tile
/// carries its box — its width, its art box in its own media shape, and the
/// gap after it, which is zero on the row's last tile.
fn push_tiles(built: &mut Vec<ListRow<GuiRowKey, ()>>, tile_row: TileRow, grid: GridHeights) {
    let count = tile_row.tiles.len();
    let row_height = tile_row.height;
    for (index, tile) in tile_row.tiles.into_iter().enumerate() {
        let art_height = tile.art_height(grid);
        built.push(ListRow {
            extra_height: if index == 0 { row_height } else { 0.0 },
            tile: Some(TileBox {
                head: index == 0,
                width: grid.tile_width,
                height: art_height + TILE_TITLE_BAND_PX,
                art_height,
                gap: if index + 1 == count { 0.0 } else { TILE_GAP_PX },
            }),
            ..tile.row
        });
    }
}
