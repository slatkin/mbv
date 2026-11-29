//! Headless tests of LIST BASE's viewport contract (design D3, task 13.25): the
//! window paints the rows in view, the two spacers hold the range of the rows
//! outside it, the rows-in-view report adds its overscan either side and stays
//! inside the list, and a resize keeps the selected row in view. Every rule here
//! is range math over the level's heights, so no test paints a row, opens a
//! window, or waits.

use dioxus_native::prelude::Element;
use rstest::rstest;

use crate::bridge::frame::list::{
    GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};

use super::RowHeights;
use super::scroll::{ListScroll, measure_scroll_top};
use super::window::{ListWindow, RowLayout, in_view_span};
use crate::window::components::list::row::{
    RowExtra, TreeRowFacts, WELL_GAP_BOTTOM_PX, WELL_GAP_TOP_PX, WellEdge,
};
use crate::window::components::list::{ListRow, private};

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

/// The layout of a fixture list of `count` uniform rows.
fn layout(count: usize) -> RowLayout {
    RowLayout::new(&rows(count), RowHeights::uniform(ROW_HEIGHT))
}

/// A fixture row's tree facts, so a test reads a leaf's height through the
/// helper that the viewport uses.
#[derive(Debug, Clone, PartialEq)]
struct LeafFacts(WellEdge);

impl private::Sealed for LeafFacts {}

impl RowExtra for LeafFacts {
    fn paint(&self, _cells: &GuiRowCellsFrame) -> Option<Element> {
        None
    }

    fn tree_facts(&self) -> Option<TreeRowFacts> {
        Some(TreeRowFacts::Leaf { well: self.0 })
    }
}

/// One fixture leaf row carrying `well`.
fn leaf(key: &str, well: WellEdge) -> ListRow<GuiRowKey, LeafFacts> {
    ListRow::from_frame(
        GuiListRowFrame {
            key: GuiRowKey::new(key),
            role: GuiRowRole::Leaf,
            depth: 1,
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
        LeafFacts(well),
    )
}

/// A fixture run of leaves, each named for its index and carrying `wells`'s
/// edge.
fn leaf_run(wells: &[WellEdge]) -> Vec<ListRow<GuiRowKey, LeafFacts>> {
    wells
        .iter()
        .enumerate()
        .map(|(index, well)| leaf(&format!("leaf:{index}"), *well))
        .collect()
}

/// Every row's span, in paint order, from a layout of `count` rows.
fn spans(layout: &RowLayout, count: usize) -> Vec<(f32, f32)> {
    (0..count).filter_map(|index| layout.span(index)).collect()
}

/// A run of leaves adds the well gaps to its rows' heights, so the row tops
/// add up over the run (design D3).
#[rstest]
#[case(
    &[WellEdge::Only],
    &[(0.0, ROW_HEIGHT + WELL_GAP_TOP_PX + WELL_GAP_BOTTOM_PX)]
)]
#[case(
    &[WellEdge::First, WellEdge::Last],
    &[
        (0.0, ROW_HEIGHT + WELL_GAP_TOP_PX),
        (ROW_HEIGHT + WELL_GAP_TOP_PX, ROW_HEIGHT + WELL_GAP_BOTTOM_PX),
    ]
)]
#[case(
    &[WellEdge::First, WellEdge::Middle, WellEdge::Last],
    &[
        (0.0, ROW_HEIGHT + WELL_GAP_TOP_PX),
        (ROW_HEIGHT + WELL_GAP_TOP_PX, ROW_HEIGHT),
        (
            2.0 * ROW_HEIGHT + WELL_GAP_TOP_PX,
            ROW_HEIGHT + WELL_GAP_BOTTOM_PX,
        ),
    ]
)]
fn a_leaf_run_adds_its_well_gaps_to_the_row_tops(
    #[case] wells: &[WellEdge],
    #[case] expected: &[(f32, f32)],
) {
    let rows = leaf_run(wells);
    let layout = RowLayout::new(&rows, RowHeights::uniform(ROW_HEIGHT));
    assert_eq!(spans(&layout, wells.len()), expected);
}

/// The height of the row whose span holds an offset (design D2): the row
/// covering the offset, the run's last row past the end, and no row on an empty
/// layout.
#[test]
fn the_covering_height_reads_the_row_at_the_offset() {
    let rows = leaf_run(&[WellEdge::First, WellEdge::Middle, WellEdge::Last]);
    let layout = RowLayout::new(&rows, RowHeights::uniform(ROW_HEIGHT));
    let first = ROW_HEIGHT + WELL_GAP_TOP_PX;
    let middle = ROW_HEIGHT;
    let last = ROW_HEIGHT + WELL_GAP_BOTTOM_PX;

    assert_eq!(layout.height_covering(0.0), first);
    assert_eq!(layout.height_covering(first - 0.5), first);
    assert_eq!(layout.height_covering(first), middle);
    assert_eq!(layout.height_covering(first + middle - 0.5), middle);
    assert_eq!(layout.height_covering(first + middle), last);
    assert_eq!(layout.height_covering(layout.total() + ROW_HEIGHT), last);
    assert_eq!(RowLayout::default().height_covering(0.0), 0.0);
}

/// The two spacers the shell paints around the window: the painted height of
/// the rows above it and of the rows below it.
fn spacers(layout: &RowLayout, window: ListWindow) -> (f32, f32) {
    (
        layout.top(window.start),
        layout.total() - layout.top(window.end),
    )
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
    let heights = RowHeights::uniform(ROW_HEIGHT);
    let selected = rows[19].key.clone();
    let held = ListScroll {
        scroll_top: 0.0,
        viewport_height: 20.0 * ROW_HEIGHT,
    };

    let layout = RowLayout::new(&rows, heights);
    let scroll_top = measure_scroll_top(&rows, &layout, Some(&selected), held, ROW_HEIGHT);
    let window = layout.window(scroll_top, ROW_HEIGHT);

    assert_eq!(scroll_top, 19.0 * ROW_HEIGHT);
    assert!(window.start <= 19 && 19 < window.end);
}
