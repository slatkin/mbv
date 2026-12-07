//! LIBRARY LIST's row heights (design D3, D4): the light one constant per row
//! role a Library list paints.
//!
//! A lettered list's letter heading is a 24 px band and a section list's heading
//! is a 28 px one, so the heading height follows the frame's rail: a list whose
//! frame carries letters paints letter headings, and a list whose frame carries
//! none paints section headings (design D6). A flat list's rows are 56 px; a tree
//! list's nested parents and leaves keep the tree's heights from
//! [`geometry`](super::tree::geometry), and its top-level rows stay 56 px. The
//! spacer between two sections and a draft field row carry their own heights.
//!
//! The Large List layout paints taller item rows (gui-library-first-layout
//! design D9): a flat list in it takes 112 px for its top-level and leaf rows,
//! while a heading, a spacer, a draft field row, a tree's branch, and a tree's
//! nested leaf keep the heights above. The Compact layout keeps 56 px.

use crate::bridge::frame::list::{GuiListFrame, GuiListShape};
use crate::gui_core::GuiListLayout;
use crate::window::components::list::viewport::RowHeights;

use super::tree::geometry::{TREE_BRANCH_ROW_HEIGHT, TREE_LEAF_ROW_HEIGHT};

/// A top-level row's height, in logical pixels.
const LIBRARY_ROW_HEIGHT: f32 = 56.0;

/// A top-level row's height in the Large List layout, in logical pixels
/// (gui-library-first-layout design D9): the 96 px art box and the padding
/// either side of the title block.
const LARGE_ROW_HEIGHT: f32 = 112.0;

/// A letter heading's height, in logical pixels.
const LETTER_HEADING_HEIGHT: f32 = 24.0;

/// A section heading's height, in logical pixels.
const SECTION_HEADING_HEIGHT: f32 = 28.0;

/// The gap between two sections, in logical pixels.
const SECTION_SPACER_HEIGHT: f32 = 20.0;

/// A draft field row's height, in logical pixels: the 4 px padding above and
/// below the Settings field's 38 px input box, which the rename draft paints
/// (design D4).
const FIELD_ROW_HEIGHT: f32 = 46.0;

/// The heights `frame`'s rows paint at.
#[must_use]
pub(super) fn library_heights(frame: &GuiListFrame) -> RowHeights {
    let letters = frame.letters.is_some();
    // The Large List layout's item rows (gui-library-first-layout design D9):
    // the frame's header names the layout, and only a flat list offers one, so
    // a tree list's own heights stay as they are.
    let item = if frame.header.layout == Some(GuiListLayout::Large) {
        LARGE_ROW_HEIGHT
    } else {
        LIBRARY_ROW_HEIGHT
    };
    RowHeights {
        root: item,
        branch: TREE_BRANCH_ROW_HEIGHT,
        leaf: match frame.shape {
            GuiListShape::Flat => item,
            GuiListShape::Tree => TREE_LEAF_ROW_HEIGHT,
        },
        heading: if letters {
            LETTER_HEADING_HEIGHT
        } else {
            SECTION_HEADING_HEIGHT
        },
        spacer: SECTION_SPACER_HEIGHT,
        field: FIELD_ROW_HEIGHT,
    }
}
