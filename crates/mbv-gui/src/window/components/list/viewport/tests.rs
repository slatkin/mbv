//! Headless tests of LIST BASE's viewport contract (design D3, task 13.25): the
//! window paints the rows in view, the two spacers hold the range of the rows
//! outside it, the rows-in-view report adds its overscan either side and stays
//! inside the list, and a resize keeps the selected row in view. Every rule here
//! is range math over the level's heights, so no test paints a row, opens a
//! window, or waits.

use rstest::rstest;

use crate::bridge::frame::list::{
    GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};

use super::RowHeights;
use super::scroll::{ListScroll, layout_change_scroll_top, measure_scroll_top};
use super::window::{ListWindow, ROWS_IN_VIEW_OVERSCAN, RowLayout, in_view_span, remap_scroll_top};
use crate::window::components::list::{ListRow, RowMotion, TileBox};

/// The height every row of a fixture list paints at.
const ROW_HEIGHT: f32 = 20.0;

/// One row of a fixture list, titled with its key.
fn row(key: &str) -> ListRow<GuiRowKey, ()> {
    ListRow::from_frame(
        GuiListRowFrame {
            key: GuiRowKey::new(key),
            role: GuiRowRole::Root,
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
            letter_group: false,
            date_added: None,
            hover_actions: GuiRowActionsFrame {
                actions: Vec::new(),
                toggle: false,
            },
        },
        (),
    )
}

/// A fixture list of `count` rows, each named for its index.
fn rows(count: usize) -> Vec<ListRow<GuiRowKey, ()>> {
    (0..count)
        .map(|index| row(&format!("row:{index}")))
        .collect()
}

/// The layout of a fixture list of `count` uniform rows.
fn layout(count: usize) -> RowLayout {
    RowLayout::new(&rows(count), RowHeights::uniform(ROW_HEIGHT))
}

/// Every row's span, in paint order, from a layout of `count` rows.
fn spans(layout: &RowLayout, count: usize) -> Vec<(f32, f32)> {
    (0..count).filter_map(|index| layout.span(index)).collect()
}

/// Contract (design D1): a row's painted height is its role's height plus the
/// extra height the level's paint step set, so the list's total and every row's
/// span follow the height each row paints.
#[test]
fn the_layout_total_is_the_role_heights_plus_the_extra_heights() {
    let mut rows = rows(3);
    // The extra height a level adds to its own row: a tree leaf's well gaps,
    // which the base reads as a neutral fact.
    let extra = 10.0;
    rows[1].extra_height = extra;

    let layout = RowLayout::new(&rows, RowHeights::uniform(ROW_HEIGHT));

    assert_eq!(layout.total(), 3.0 * ROW_HEIGHT + extra);
    assert_eq!(
        spans(&layout, 3),
        vec![
            (0.0, ROW_HEIGHT),
            (ROW_HEIGHT, ROW_HEIGHT + extra),
            (2.0 * ROW_HEIGHT + extra, ROW_HEIGHT),
        ]
    );
}

/// The two spacers the shell paints around the window: the painted height of
/// the rows above it and of the rows below it.
fn spacers(layout: &RowLayout, window: ListWindow) -> (f32, f32) {
    (
        layout.top(window.start),
        layout.total() - layout.top(window.end),
    )
}

/// Contract (change `tree-accordion-animated-toggles`): a row a tree shrinks out
/// takes no layout height, so the list's total, the rows below it, and the
/// scroll range read the state the animation ends in.
#[test]
fn a_row_shrinking_out_takes_no_layout_height() {
    let mut rows = rows(3);
    rows[1].motion = RowMotion::Leave;

    let layout = RowLayout::new(&rows, RowHeights::uniform(ROW_HEIGHT));

    assert_eq!(layout.total(), 2.0 * ROW_HEIGHT);
    assert_eq!(
        spans(&layout, 3),
        vec![
            (0.0, ROW_HEIGHT),
            (ROW_HEIGHT, 0.0),
            (ROW_HEIGHT, ROW_HEIGHT)
        ]
    );
}

/// Contract (change `tree-accordion-animated-toggles`): the shell paints the
/// rows a moving row slides below the window, by the height it has not reached
/// yet, and the spacer below gives exactly those rows back.
#[test]
fn the_window_paints_the_rows_a_moving_row_slides_below_it() {
    let layout = layout(40);
    let window = ListWindow { start: 0, end: 5 };

    let extended = layout.extended_below(window, 7.5 * ROW_HEIGHT);

    assert_eq!(extended, ListWindow { start: 0, end: 13 });
    assert_eq!(
        spacers(&layout, extended),
        (0.0, 27.0 * ROW_HEIGHT),
        "the rows painted below the window did not come out of the spacer"
    );
}

#[test]
fn the_window_paints_the_rows_in_view_and_the_spacers_hold_the_whole_list() {
    let layout = layout(40);
    let window = layout.window(30.0 * ROW_HEIGHT, 5.0 * ROW_HEIGHT);
    assert_eq!(window, ListWindow { start: 30, end: 35 });

    let (above, below) = spacers(&layout, window);
    let painted = layout.top(window.end) - layout.top(window.start);
    assert_eq!(above, 30.0 * ROW_HEIGHT);
    assert_eq!(below, 5.0 * ROW_HEIGHT);
    assert_eq!(above + painted + below, layout.total());
}

/// The window's top edge names the row that covers it: a row whose top edge
/// lies exactly at the scroll offset is in view, and the row above it is not.
#[rstest]
#[case(0.0, ListWindow { start: 0, end: 5 })]
#[case(30.0 * ROW_HEIGHT, ListWindow { start: 30, end: 35 })]
#[case(30.0 * ROW_HEIGHT + 1.0, ListWindow { start: 30, end: 36 })]
#[case(29.0 * ROW_HEIGHT + 19.0, ListWindow { start: 29, end: 35 })]
fn the_window_starts_at_the_row_that_covers_its_top_edge(
    #[case] scroll_top: f32,
    #[case] expected: ListWindow,
) {
    assert_eq!(layout(40).window(scroll_top, 5.0 * ROW_HEIGHT), expected);
}

#[test]
fn an_unmeasured_viewport_paints_no_row() {
    assert_eq!(layout(40).window(0.0, 0.0), ListWindow { start: 0, end: 0 });
}

#[test]
fn an_offset_past_the_last_row_paints_no_row() {
    assert_eq!(
        layout(40).window(40.0 * ROW_HEIGHT, 5.0 * ROW_HEIGHT),
        ListWindow { start: 40, end: 40 }
    );
}

#[test]
fn the_reported_span_adds_its_overscan_and_stays_inside_the_list() {
    assert_eq!(
        in_view_span(ListWindow { start: 30, end: 35 }, 40, ROWS_IN_VIEW_OVERSCAN),
        ListWindow { start: 14, end: 40 }
    );
    assert_eq!(
        in_view_span(ListWindow { start: 2, end: 7 }, 40, ROWS_IN_VIEW_OVERSCAN),
        ListWindow { start: 0, end: 23 }
    );
    assert_eq!(
        in_view_span(ListWindow { start: 0, end: 0 }, 40, ROWS_IN_VIEW_OVERSCAN),
        ListWindow { start: 0, end: 0 }
    );
}

#[test]
fn a_shrinking_viewport_keeps_the_selected_row_in_view() {
    let rows = rows(40);
    let heights = RowHeights::uniform(ROW_HEIGHT);
    let selected = rows[19].key.clone();
    let held = ListScroll {
        scroll_top: 0.0,
        viewport_height: 20.0 * ROW_HEIGHT,
        viewport_width: 0.0,
    };

    let layout = RowLayout::new(&rows, heights);
    let scroll_top = measure_scroll_top(&rows, &layout, Some(&selected), held, ROW_HEIGHT);
    let window = layout.window(scroll_top, ROW_HEIGHT);

    assert_eq!(scroll_top, 19.0 * ROW_HEIGHT);
    assert!(window.start <= 19 && 19 < window.end);
}

/// A Thumbnails list's rows (gui-library-first-layout design D9): `keys` laid
/// out `cols` to a tile row, each tile row `height` tall. The tile that opens a
/// tile row carries the display row's height, and the tiles after it carry none,
/// so a tile row is one display row of the viewport.
fn tiles(keys: &[&str], cols: usize, height: f32) -> Vec<ListRow<GuiRowKey, ()>> {
    keys.iter()
        .enumerate()
        .map(|(index, key)| {
            let head = index % cols == 0;
            ListRow {
                extra_height: if head { height } else { 0.0 },
                tile: Some(TileBox {
                    head,
                    width: 100.0,
                    height,
                    art_height: 64.0,
                    gap: 0.0,
                }),
                ..row(key)
            }
        })
        .collect()
}

/// A resize that changes the grid keeps the row nearest the top in view
/// (gui-library-first-layout design D9, task 6.4): the anchor is the first
/// in-view row's key, and its place is read from the *display* rows — the tile
/// row it opened before and the tile row that holds it now — not from a per-item
/// row top, which a grid's later tiles do not each have.
#[test]
fn a_resize_remaps_the_first_in_view_row_through_its_display_row() {
    // Two tiles to a tile row before the resize, three after: the anchor opens
    // the second tile row before, and a quarter of the way into it; after, the
    // same key sits inside the first tile row, which another tile opens.
    let before = tiles(&["a", "b", "c", "d", "e", "f"], 2, 96.0);
    let after = tiles(&["a", "b", "c", "d", "e", "f"], 3, 64.0);
    let before_layout = RowLayout::new(&before, RowHeights::uniform(0.0));
    let after_layout = RowLayout::new(&after, RowHeights::uniform(0.0));
    let scroll_top = 96.0 + 24.0;

    let remapped = remap_scroll_top(
        &before,
        &before_layout,
        &after,
        &after_layout,
        scroll_top,
        240.0,
    );

    // The first tile row's top plus the quarter of its own height the anchor
    // kept: a per-item row top would name 96 px instead.
    assert_eq!(remapped, Some(16.0));
}

/// A List layout change scrolls to the display row that holds the pick
/// (gui-library-first-layout design D9, task 6.4): the tile row a later tile
/// paints in, not that tile's own top, so the pick rests fully in view; and the
/// list's top when the new model holds no row for the pick — a filter cut it.
#[rstest]
#[case::pick_present("e", 0.0, 96.0)]
#[case::pick_filtered_out("z", 96.0, 0.0)]
fn a_layout_change_scrolls_to_the_display_row_that_holds_the_pick(
    #[case] pick: &str,
    #[case] scroll_top: f32,
    #[case] expected: f32,
) {
    let rows = tiles(&["a", "b", "c", "d", "e", "f"], 3, 96.0);
    let layout = RowLayout::new(&rows, RowHeights::uniform(0.0));
    let pick = GuiRowKey::new(pick);

    let scroll_top = layout_change_scroll_top(&rows, &layout, Some(&pick), scroll_top, 96.0);

    assert_eq!(scroll_top, expected);
}
