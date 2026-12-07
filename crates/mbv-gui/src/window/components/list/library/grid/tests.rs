//! Headless tests of LIBRARY LIST's Thumbnails grid (gui-library-first-layout
//! design D9, task 6.1): the column count and the tile row height a measured
//! row width produces, and the display rows a heading or a spacer ends.
//!
//! The grid is arithmetic over the widths design D9 names, so no test paints a
//! tile, opens a window, or waits. A tile row's height is a division of logical
//! pixels, so the height assertion allows a hundredth of a pixel.

use rstest::rstest;

use crate::bridge::frame::list::{
    GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowMediaKind, GuiRowRole,
    GuiRowThumbFrame,
};
use crate::window::components::list::ListRow;

use super::{DisplayRow, display_rows, grid_heights, tile_row_height};

/// Contract (design D9, task 6.1): the measured row width sets the column count
/// in whole tiles and the tile row height in explicit pixels — the row's
/// tallest art box, the 36 px title band under it, and the 16 px gap below it.
/// The cases differ in their answer: a width no scroller has measured (one
/// column of no art, the shortest row), a width narrower than one tile (one
/// column at the width it has), a width two tiles fit, and a five-tile width
/// whose row is audio alone — the square box, so the shorter row. A row that
/// mixes video and audio tiles answers the five-tile video case, because its
/// tallest art box decides its height.
#[rstest]
#[case::unmeasured(0.0, GuiRowMediaKind::Video, 1, 52.0)]
#[case::narrower_than_one_tile(100.0, GuiRowMediaKind::Video, 1, 202.0)]
#[case::two_tiles(352.0, GuiRowMediaKind::Video, 2, 304.0)]
#[case::five_tiles_of_audio(1000.0, GuiRowMediaKind::Audio, 5, 239.2)]
fn a_measured_width_sets_the_columns_and_the_tile_row_height(
    #[case] width: f32,
    #[case] media: GuiRowMediaKind,
    #[case] expected_cols: usize,
    #[case] expected_height: f32,
) {
    let grid = grid_heights(width);

    assert_eq!(
        grid.cols, expected_cols,
        "a {width} px row holds the wrong number of tiles"
    );
    let height = tile_row_height(grid.art_height(media));
    assert!(
        (height - expected_height).abs() < 0.01,
        "a {media:?} tile row of a {width} px row is {height} px tall, not {expected_height} px"
    );
}

/// Contract (design D9, task 6.1): a heading ends the tile row it follows, so
/// the items after it start a new tile row even where the run before it was
/// short of the column count; a spacer ends its run the same way. The item
/// order stays the frame's, row by row.
#[test]
fn a_heading_starts_a_new_tile_row() {
    let rows = vec![
        item("a-1"),
        item("a-2"),
        structural("letter:B", GuiRowRole::Heading),
        item("b-1"),
        structural("section:spacer", GuiRowRole::Spacer),
        item("b-2"),
        item("b-3"),
    ];

    let display = display_rows(&rows, grid_heights(1000.0));

    assert_eq!(
        display_keys(&display),
        vec![
            vec!["a-1", "a-2"],
            vec!["letter:B"],
            vec!["b-1"],
            vec!["section:spacer"],
            vec!["b-2", "b-3"],
        ],
        "a heading or a spacer did not end the tile row before it"
    );
}

/// The key of every row in each display row, in paint order: one key for a
/// structural row, and a tile row's keys in row-major order.
fn display_keys(rows: &[DisplayRow]) -> Vec<Vec<String>> {
    rows.iter()
        .map(|row| match row {
            DisplayRow::Structural(row) => vec![row.key.as_str().to_owned()],
            DisplayRow::Tiles(tile_row) => tile_row
                .tiles
                .iter()
                .map(|tile| tile.row.key.as_str().to_owned())
                .collect(),
        })
        .collect()
}

/// One item row keyed `key`, whose art is a video image still loading.
fn item(key: &str) -> ListRow<GuiRowKey, ()> {
    let mut frame = row_frame(key, GuiRowRole::Leaf);
    frame.art = Some(GuiRowThumbFrame::Loading(GuiRowMediaKind::Video));
    ListRow::from_frame(frame, ())
}

/// One row keyed `key`, of `role`, with no art thumb.
fn structural(key: &str, role: GuiRowRole) -> ListRow<GuiRowKey, ()> {
    ListRow::from_frame(row_frame(key, role), ())
}

/// One row frame keyed `key`, of `role`, titled with its key.
fn row_frame(key: &str, role: GuiRowRole) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(key),
        role,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: key.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}
