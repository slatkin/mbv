//! Headless tests of LIBRARY LIST's Thumbnails grid (gui-library-first-layout
//! design D9, task 6.1): the column count and the tile row height a measured
//! row width produces, and the display rows a heading or a spacer ends.
//!
//! The grid is arithmetic over the widths design D9 names, so those tests paint
//! nothing and wait for nothing. A tile row's height is a division of logical
//! pixels, so the height assertion allows a hundredth of a pixel.
//!
//! The painted tile row (design D9, task 6.2) is the one test here that paints:
//! the grid's rows through the base's viewport, where every tile of a tile row
//! paints its own art box, its own title, its own marks, and its own hooks, so
//! no tile is lost behind the first. The fixture is one tile row holding a
//! played tile and a partly played one, and the window's own viewport paints it
//! at a measured width, so no test opens a window.

use std::sync::Arc;

use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use rstest::rstest;

use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiRowActionId, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowMediaKind, GuiRowRole, GuiRowThumbFrame,
};
use crate::bridge::intent::GuiListIntent;
use crate::gui_core::GuiListLayout;
use crate::window::components::list::ListRow;
use crate::window::components::list::ListSink;
use crate::window::components::list::viewport::{
    Collapse, ListRows, ListScroll, ViewportWiring, list_viewport,
};
use crate::window::components::list_drag::resolve::ListBox;
use crate::window::list_states::ListState;
use crate::window::test_fixture::{attribute_values, marked_texts, marked_values, poll_until_idle};

use super::super::heights::library_heights;
use super::super::source::LibraryListSource;
use super::super::view::scroller_padding;
use super::{DisplayRow, display_rows, grid_heights, library_rows, tile_row_height};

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
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The row width the painted fixture's grid fits, in logical pixels: two 192 px
/// tiles with the 16 px gap between them.
const ROW_WIDTH: f32 = 400.0;

/// The played tile's title.
const PLAYED_TITLE: &str = "Ancillary Justice";

/// The partly played tile's title.
const PARTLY_TITLE: &str = "Aurora";

/// The played tile's and the partly played tile's keys.
const PLAYED_KEY: &str = "played";
const PARTLY_KEY: &str = "partial";

/// One item row of the painted fixture: `title` under `key`, carrying `play` and
/// an art thumb of `media` that is still loading, and offering the Play control.
fn tile_item(
    key: &str,
    title: &str,
    play: GuiHomeRowStateFrame,
    media: GuiRowMediaKind,
) -> GuiListRowFrame {
    let mut frame = row_frame(key, GuiRowRole::Leaf);
    frame.cells.title = title.to_owned();
    frame.play = Some(play);
    frame.art = Some(GuiRowThumbFrame::Loading(media));
    frame.hover_actions = GuiRowActionsFrame {
        actions: vec![GuiRowActionId::Play],
        toggle: false,
    };
    frame
}

/// The painted fixture's frame: one Thumbnails list whose two items — a played
/// video and an audio episode played to 40% — fill one tile row.
fn tile_frame() -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new("library-list"),
        shape: GuiListShape::Flat,
        selected: None,
        header: Box::new(GuiListHeaderFrame {
            heading: GuiListHeadingFrame::Title("Movies".to_owned()),
            sort: None,
            layout: Some(GuiListLayout::Thumbnails),
            columns: Vec::new(),
            choices: Vec::new(),
            filter: None,
            refresh: GuiListRefreshFrame::None,
            view_switch: None,
        }),
        rows: Arc::from([
            tile_item(
                PLAYED_KEY,
                PLAYED_TITLE,
                GuiHomeRowStateFrame::Played,
                GuiRowMediaKind::Video,
            ),
            tile_item(
                PARTLY_KEY,
                PARTLY_TITLE,
                GuiHomeRowStateFrame::Active { progress: Some(40) },
                GuiRowMediaKind::Audio,
            ),
        ]),
        letters: None,
        notice: None,
        open_seed: None,
        reveal: None,
    }
}

/// The painted fixture's root: the level's grid inside the base's viewport,
/// measured at [`ROW_WIDTH`] with the partly played tile as the pick.
fn tile_grid() -> Element {
    let frame = tile_frame();
    let heights = library_heights(&frame);
    let rows = library_rows(&frame, "", ROW_WIDTH);
    let cached = ListRows::new(rows.clone(), heights, None);
    let scroll = ListScroll {
        scroll_top: 0.0,
        viewport_height: 300.0,
        viewport_width: ROW_WIDTH,
    };
    let store = use_signal(|| scroll);
    let sink = ListSink::new(
        frame.id.clone(),
        Callback::new(|_: GuiListIntent| {}),
        Callback::new(|key: GuiRowKey| key),
    );
    let source = LibraryListSource::new(
        frame.id.clone(),
        rows.into(),
        None,
        Some(GuiRowKey::new(PARTLY_KEY)),
        ListState::default(),
        false,
        sink,
        None,
    );
    let wiring = ViewportWiring {
        collapse: Collapse::default(),
        source: &source,
        cached: &cached,
        heights,
        scroll,
        store,
        viewport: use_signal(ListBox::default),
        padding: scroller_padding(),
        on_measure: Callback::new(|_: (f32, f32)| {}),
        on_scroll: Callback::new(|_: f32| {}),
        report_rows_in_view: true,
        keep_pick_in_view: false,
    };
    rsx! {
        {list_viewport(&wiring)}
    }
}

/// The painted fixture's document, after its first build settled.
fn tile_document() -> DioxusDocument {
    let config = DocumentConfig {
        viewport: Some(Viewport::new(1200, 900, 1.0, ColorScheme::Dark)),
        ..DocumentConfig::default()
    };
    let mut doc = DioxusDocument::new(VirtualDom::new(tile_grid), config);
    doc.initial_build();
    poll_until_idle(&mut doc);
    doc
}

/// Contract (design D9, task 6.2): every tile of a tile row paints as its own
/// tile — its art box in its own media shape (2:3 for the video item, square for
/// the audio one), its title beneath it, its own played or unplayed mark, the
/// played look, the resume run along its art's bottom edge, its own fill, and
/// its own acts — so no tile is lost behind the first one of the row.
#[test]
fn a_tile_row_paints_every_tile_with_its_own_marks_and_acts() {
    let doc = tile_document();

    let tiles = marked_values(&doc, "data-list-tile", "style");
    assert_eq!(
        tiles.len(),
        2,
        "the tile row did not paint both of its tiles: {tiles:?}"
    );
    assert!(
        tiles[0].contains("--row-fill: var(--list-row-fill);")
            && tiles[1].contains("--row-fill: var(--list-row-fill-selected);"),
        "the tiles did not paint their own fills: {tiles:?}"
    );

    assert_eq!(
        attribute_values(&doc, "data-pointer-row"),
        vec![PLAYED_KEY.to_owned(), PARTLY_KEY.to_owned()],
        "the painted rows do not name every tile of the tile row"
    );

    let boxes = marked_values(&doc, "data-list-thumb", "style");
    assert_eq!(boxes.len(), 2, "each tile paints one art box: {boxes:?}");
    assert!(
        boxes[0].contains("width: 192px")
            && boxes[0].contains("height: 288px")
            && boxes[0].contains("opacity: 0.35"),
        "the played video tile's art box is not 192 × 288 px and dimmed: {:?}",
        boxes[0]
    );
    assert!(
        boxes[1].contains("width: 192px") && boxes[1].contains("height: 192px"),
        "the partly played audio tile's art box is not 192 px square: {:?}",
        boxes[1]
    );

    assert_eq!(
        attribute_values(&doc, "data-play-mark"),
        vec!["played".to_owned(), "none".to_owned()],
        "the played tile and the partly played tile did not paint their own marks"
    );
    let progress = marked_values(&doc, "data-list-thumb-progress", "style");
    assert_eq!(
        progress.len(),
        1,
        "only the partly played tile paints a resume run: {progress:?}"
    );
    assert!(
        progress[0].contains("width: 40%"),
        "the partly played tile's resume run is not at 40%: {:?}",
        progress[0]
    );

    assert_eq!(
        marked_texts(&doc, "data-list-title"),
        vec![PLAYED_TITLE.to_owned(), PARTLY_TITLE.to_owned()],
        "the tiles did not paint their own titles beneath their art"
    );
    let title_styles = marked_values(&doc, "data-list-title", "style");
    assert!(
        title_styles[0].contains("font-weight: 400")
            && title_styles[1].contains("font-weight: 600"),
        "the played look did not reach the tiles' titles: {title_styles:?}"
    );

    assert_eq!(
        marked_values(&doc, "data-row-action", "aria-label"),
        vec![
            format!("Play {PLAYED_TITLE}"),
            format!("Play {PARTLY_TITLE}"),
        ],
        "the tiles did not paint their own hover controls"
    );
    // The accessible name names the row, and the tooltip stays the concise
    // action (`gui-tooltips` spec: *Row play hover action tooltip stays
    // concise*).
    assert_eq!(
        marked_values(&doc, "data-row-action", "data-tooltip"),
        vec!["Play".to_owned(), "Play".to_owned()],
        "the tiles' Play tooltips did not stay the short action"
    );
}
