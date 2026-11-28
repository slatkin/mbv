//! Headless tests of LIST BASE's viewport contract (design D3, task 13.25): the
//! window paints the rows in view, the two spacers hold the range of the rows
//! outside it, the rows-in-view report adds its overscan either side and stays
//! inside the list, and a resize keeps the selected row in view. Every rule here
//! is range math over the level's heights, so no test paints a row, opens a
//! window, or waits.

use crate::bridge::frame::list::{
    GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};

use super::scroll::{ListScroll, measure_scroll_top};
use super::window::{ListWindow, in_view_span, list_window, row_top, rows_height};
use crate::window::components::list::ListRow;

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
            play: None,
            playing: false,
            span: None,
            art: None,
            expandable: false,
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

/// The two spacers the shell paints around the window: the painted height of
/// the rows above it and of the rows below it.
fn spacers(rows: &[ListRow<GuiRowKey, ()>], window: ListWindow) -> (f32, f32) {
    let heights = super::RowHeights::uniform(ROW_HEIGHT);
    (
        row_top(rows, heights, window.start),
        rows_height(rows, heights) - row_top(rows, heights, window.end),
    )
}

/// The row indexes a viewport of `viewport_height` paints from `scroll_top`.
fn window_at(scroll_top: f32, viewport_height: f32) -> ListWindow {
    let rows = rows(40);
    list_window(
        &rows,
        super::RowHeights::uniform(ROW_HEIGHT),
        scroll_top,
        viewport_height,
    )
}

#[test]
fn the_window_paints_the_rows_in_view_and_the_spacers_hold_the_whole_list() {
    let rows = rows(40);
    let heights = super::RowHeights::uniform(ROW_HEIGHT);
    let window = window_at(30.0 * ROW_HEIGHT, 5.0 * ROW_HEIGHT);
    assert_eq!(window, ListWindow { start: 30, end: 35 });

    let (above, below) = spacers(&rows, window);
    let painted = row_top(&rows, heights, window.end) - row_top(&rows, heights, window.start);
    assert_eq!(above, 30.0 * ROW_HEIGHT);
    assert_eq!(below, 5.0 * ROW_HEIGHT);
    assert_eq!(above + painted + below, rows_height(&rows, heights));
}

#[test]
fn the_reported_span_adds_its_overscan_and_stays_inside_the_list() {
    assert_eq!(
        in_view_span(ListWindow { start: 30, end: 35 }, 40),
        ListWindow { start: 14, end: 40 }
    );
    assert_eq!(
        in_view_span(ListWindow { start: 2, end: 7 }, 40),
        ListWindow { start: 0, end: 23 }
    );
    assert_eq!(
        in_view_span(ListWindow { start: 0, end: 0 }, 40),
        ListWindow { start: 0, end: 0 }
    );
}

#[test]
fn a_shrinking_viewport_keeps_the_selected_row_in_view() {
    let rows = rows(40);
    let heights = super::RowHeights::uniform(ROW_HEIGHT);
    let selected = rows[19].key.clone();
    let held = ListScroll {
        scroll_top: 0.0,
        viewport_height: 20.0 * ROW_HEIGHT,
    };

    let scroll_top = measure_scroll_top(&rows, heights, Some(&selected), held, ROW_HEIGHT);
    let window = list_window(&rows, heights, scroll_top, ROW_HEIGHT);

    assert_eq!(scroll_top, 19.0 * ROW_HEIGHT);
    assert!(window.start <= 19 && 19 < window.end);
}
