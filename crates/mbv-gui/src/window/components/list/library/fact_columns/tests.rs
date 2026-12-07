//! Headless tests of LIBRARY LIST's Fact column fit (gui-library-first-layout
//! design D8, task 4.2): how many of a destination's columns the row's measured
//! width holds. The fit is range arithmetic over the widths design D8 names, so
//! no test paints a column, opens a window, or waits.
//!
//! The widths below are design D8's, summed the way the fit sums them: the
//! base a row spends before its first column (16 px padding, 72 px thumb,
//! 200 px title minimum, 12 px mark place, and the 12 px gaps either side of
//! the title — 324 px), and then each column's own width plus the 12 px gap
//! before it.

use rstest::rstest;

use crate::bridge::frame::list::GuiFactColumn;
use crate::gui_core::GuiListLayout;

use super::fit_fact_columns;

/// The width a row spends before its first Fact column, in logical pixels.
const BASE_ROW_PX: f32 = 16.0 + 72.0 + 200.0 + 12.0 + 2.0 * 12.0;

/// The Year column's width and the gap before it.
const YEAR_PX: f32 = 48.0 + 12.0;

/// The Date column's width and the gap before it.
const DATE_PX: f32 = 72.0 + 12.0;

/// The Runtime column's width and the gap before it.
const RUNTIME_PX: f32 = 64.0 + 12.0;

/// The Duration column's width and the gap before it.
const DURATION_PX: f32 = 72.0 + 12.0;

/// The Genre column's width and the gap before it.
const GENRE_PX: f32 = 140.0 + 12.0;

/// The Description column's minimum width and the gap before it.
const DESCRIPTION_PX: f32 = 200.0 + 12.0;

/// Contract (design D8): the fit keeps the first columns the row's width holds
/// and stops at the first one that does not, and the Large layout drops the
/// Description column, whose rows paint the description under the title.
#[rstest]
#[case::none_fit(BASE_ROW_PX + YEAR_PX - 1.0, &[GuiFactColumn::Year], GuiListLayout::Compact, 0)]
#[case::two_fit(
    BASE_ROW_PX + DATE_PX + DURATION_PX,
    &[GuiFactColumn::Date, GuiFactColumn::Duration],
    GuiListLayout::Compact,
    2
)]
#[case::all_fit(
    BASE_ROW_PX + YEAR_PX + RUNTIME_PX + GENRE_PX,
    &[GuiFactColumn::Year, GuiFactColumn::Runtime, GuiFactColumn::Genre],
    GuiListLayout::Compact,
    3
)]
#[case::large_skips_description(
    BASE_ROW_PX + DATE_PX + DURATION_PX + DESCRIPTION_PX,
    &[
        GuiFactColumn::Date,
        GuiFactColumn::Duration,
        GuiFactColumn::Description,
    ],
    GuiListLayout::Large,
    2
)]
fn the_measured_row_width_holds_the_first_columns_that_fit(
    #[case] list_width: f32,
    #[case] columns: &[GuiFactColumn],
    #[case] layout: GuiListLayout,
    #[case] shown: usize,
) {
    assert_eq!(fit_fact_columns(list_width, columns, layout), shown);
}
