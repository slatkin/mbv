//! LIBRARY LIST's Fact column fit (gui-library-first-layout design D8): which
//! of the destination's columns the measured row width holds, and the width
//! each one paints at.
//!
//! The header names the destination's columns in priority order and every row
//! carries one value per column. A narrow window cannot hold them all, so the
//! fit takes them from the front of that order and stops at the first column
//! that does not fit: a narrower later column never jumps into the place of a
//! dropped one, so a destination's columns appear in the order it named them.
//!
//! The Large layout drops the Description column before the fit, because its
//! rows paint the description as a line under the title instead (design D9,
//! task 5.1). Every destination that names Description names it last, so the
//! columns the fit keeps are still a prefix of the header's own `columns`, and
//! [`row_column`] builds a cell for each of them.
//!
//! ## The width a row has
//!
//! `list_width` is the width available to one row *inside* the scroller's
//! padding: the caller subtracts the scroller's horizontal padding from the
//! border-box width the shell measured, because the fit already reserves the
//! row's own horizontal padding (design D8). Every width below is logical
//! pixels. The row spends, before its first column:
//!
//! - its horizontal padding, `2 × ROW_PADDING_PX` — 28 px;
//! - the art thumb, `thumb_width(layout)` — 72 px in the Compact layout and
//!   96 px in the Large one;
//! - the title's minimum, `TITLE_MINIMUM_PX` — 200 px;
//! - the played/unplayed mark place, `PLAY_MARK_SLOT_PX` — 18 px, which keeps
//!   its one place after the columns and never drops with them;
//! - the two flex gaps either side of the title, `2 × ROW_GAP_PX` — 24 px;
//!
//! and then one `ROW_GAP_PX` gap and one column width per shown column. The
//! Description column fits at its minimum, because it takes the width the
//! other columns leave. So a Compact row spends 342 px before its first column
//! (28 + 72 + 200 + 18 + 24) and a Large one 366 px (28 + 96 + 200 + 18 + 24).
//!
//! The Large layout's thumb is media-shaped, 64 × 96 px for a video item and
//! 96 × 96 px for an audio one, and the fit is one fit for the whole list: it
//! reserves the widest box the layout paints, the 96 px audio one. A Large row's
//! 64 px video box therefore leaves 32 px spare, and an audio row's 96 px box
//! can never push the title below its minimum.
//!
//! The constants are the row host's own, so the fit and the paint cannot drift:
//! [`ROW_PADDING_PX`], [`ROW_GAP_PX`], [`thumb_width`], [`THUMB_WIDTH_PX`], and
//! [`TITLE_MINIMUM_PX`] are the host's, and [`PLAY_MARK_SLOT_PX`] is the play
//! mark's. A tree root row paints the Compact box, so the tree's fit reserves
//! [`THUMB_WIDTH_PX`] itself.

use super::tree::geometry::{TREE_INSET_PX, TREE_TRAY_INSET_PX};
use crate::bridge::frame::list::GuiFactColumn;
use crate::gui_core::GuiListLayout;
use crate::window::components::list::host::{
    ROW_GAP_PX, ROW_PADDING_PX, THUMB_WIDTH_PX, TITLE_MINIMUM_PX, thumb_width,
};
use crate::window::components::list::row::RowFactColumn;
use crate::window::components::play_mark::PLAY_MARK_SLOT_PX;

#[cfg(test)]
mod tests;

/// The Year column's width, in logical pixels (design D8).
const YEAR_WIDTH_PX: f32 = 48.0;

/// The Date column's width, in logical pixels (design D8).
const DATE_WIDTH_PX: f32 = 72.0;

/// The Runtime column's width, in logical pixels (design D8).
const RUNTIME_WIDTH_PX: f32 = 64.0;

/// The Duration column's width, in logical pixels (design D8).
const DURATION_WIDTH_PX: f32 = 72.0;

/// The Genre column's width, in logical pixels (design D8).
const GENRE_WIDTH_PX: f32 = 140.0;

/// The Narrator column's width, in logical pixels (design D8).
const NARRATOR_WIDTH_PX: f32 = 140.0;

/// The Trailing column's width, in logical pixels (design D8).
const TRAILING_WIDTH_PX: f32 = 88.0;

/// The Description column's minimum width, in logical pixels (design D8): the
/// column takes the width the others leave, and never less than this.
const DESCRIPTION_MIN_WIDTH_PX: f32 = 200.0;

/// The width a shown column takes, in logical pixels (design D8): its fixed
/// width, and the Description column's minimum, which is the width it fits at.
#[must_use]
pub(super) const fn column_width(kind: GuiFactColumn) -> f32 {
    match kind {
        GuiFactColumn::Year => YEAR_WIDTH_PX,
        GuiFactColumn::Date => DATE_WIDTH_PX,
        GuiFactColumn::Runtime => RUNTIME_WIDTH_PX,
        GuiFactColumn::Duration => DURATION_WIDTH_PX,
        GuiFactColumn::Genre => GENRE_WIDTH_PX,
        GuiFactColumn::Narrator => NARRATOR_WIDTH_PX,
        GuiFactColumn::Trailing => TRAILING_WIDTH_PX,
        GuiFactColumn::Description => DESCRIPTION_MIN_WIDTH_PX,
    }
}

/// One visible column's cell geometry (design D8): the column's kind with the
/// width its cell paints at.
#[must_use]
pub(super) const fn row_column(kind: GuiFactColumn) -> RowFactColumn {
    RowFactColumn {
        kind,
        width: column_width(kind),
    }
}

/// The width a row of `layout` spends before its first Fact column, in logical
/// pixels (design D8, D9): the row's horizontal padding, the art box the
/// layout's widest thumb paints, the title's minimum, the mark place, and the
/// two flex gaps either side of the title.
#[must_use]
fn base_reserve(layout: GuiListLayout) -> f32 {
    2.0 * ROW_PADDING_PX
        + thumb_width(layout)
        + TITLE_MINIMUM_PX
        + PLAY_MARK_SLOT_PX
        + 2.0 * ROW_GAP_PX
}

/// How many of `columns` a row `list_width` pixels wide holds (design D8):
/// `list_width` is the width inside the scroller's padding (see the module
/// note), and the answer counts from the front of `columns`, so the caller
/// paints `columns[..fit]`.
///
/// The fit takes the columns in the header's priority order and stops at the
/// first one that does not fit, so a dropped column never hands its place to a
/// narrower one behind it. The Large layout drops the Description column before
/// the fit, because its rows paint the description under the title instead. A
/// width of zero or less is a scroller the layout has not measured yet, and
/// holds no column: the first report adds them.
#[must_use]
pub(super) fn fit_fact_columns(
    list_width: f32,
    columns: &[GuiFactColumn],
    layout: GuiListLayout,
) -> usize {
    let columns = if layout == GuiListLayout::Large {
        let kept = columns
            .iter()
            .position(|column| *column == GuiFactColumn::Description)
            .unwrap_or(columns.len());
        &columns[..kept]
    } else {
        columns
    };
    fit_after(base_reserve(layout), list_width, columns)
}

/// How many of `columns` fit in `list_width` after a row has spent `base`
/// before its first column: the columns count from the front and the fit stops
/// at the first one that does not fit.
fn fit_after(base: f32, list_width: f32, columns: &[GuiFactColumn]) -> usize {
    let mut used = base;
    let mut shown = 0;
    for column in columns {
        let needed = column_width(*column) + ROW_GAP_PX;
        if used + needed > list_width {
            break;
        }
        used += needed;
        shown += 1;
    }
    shown
}

/// How many of `columns` a tree tray row `list_width` pixels wide holds (change
/// `movies-grouped-tree-view` design D5): the fit of [`fit_fact_columns`] over
/// the tray row's own spend before its first column — the 40 px tray inset, the
/// row's right inset, the tree thumb, which is the Compact box, the title's
/// minimum, the mark place, and the three flex gaps between the mark, the thumb,
/// the title, and the trail. A tree with no columns holds none.
#[must_use]
pub(super) fn fit_tree_fact_columns(list_width: f32, columns: &[GuiFactColumn]) -> usize {
    let base = TREE_TRAY_INSET_PX
        + TREE_INSET_PX
        + THUMB_WIDTH_PX
        + TITLE_MINIMUM_PX
        + PLAY_MARK_SLOT_PX
        + 3.0 * ROW_GAP_PX;
    fit_after(base, list_width, columns)
}
