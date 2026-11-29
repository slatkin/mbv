//! LIBRARY LIST's row heights (design D3, D4): the light one constant per row
//! role a Library list paints.
//!
//! A lettered list's letter heading is a 24 px band and a section list's heading
//! is a 28 px one, so the heading height follows the frame's rail: a list whose
//! frame carries letters paints letter headings, and a list whose frame carries
//! none paints section headings (design D6). A flat list's rows are 56 px; a tree
//! list's nested parents and leaves keep the tree's 42 px and 28 px, and its
//! top-level rows stay 56 px. The spacer between two sections and a draft field
//! row carry their own heights.

use crate::bridge::frame::list::{GuiListFrame, GuiListShape};
use crate::window::components::list::viewport::RowHeights;

/// A top-level row's height, in logical pixels.
const LIBRARY_ROW_HEIGHT: f32 = 56.0;

/// A tree parent's height, in logical pixels.
const TREE_BRANCH_ROW_HEIGHT: f32 = 42.0;

/// A tree leaf's height, in logical pixels.
const TREE_LEAF_ROW_HEIGHT: f32 = 28.0;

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
    RowHeights {
        root: LIBRARY_ROW_HEIGHT,
        branch: TREE_BRANCH_ROW_HEIGHT,
        leaf: match frame.shape {
            GuiListShape::Flat => LIBRARY_ROW_HEIGHT,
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
