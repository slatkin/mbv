//! LIBRARY LIST's row heights (design D3, D4): the light one constant per row
//! role a Library list paints.
//!
//! A lettered list's letter heading is a 24 px band and a section list's heading
//! is a 28 px one, so the heading height follows the frame's rail: a list whose
//! frame carries letters paints letter headings, and a list whose frame carries
//! none paints section headings (design D6). A flat list's rows are 56 px. A
//! tree list states the tree's own heights (change
//! `tree-list-visual-hierarchy` design D2): a 44 px top-level row (34 px for a
//! podcast episode row under a show, which has no art), a 32 px collection
//! band, and the branch, leaf, and spacer heights from
//! [`geometry`](super::tree::geometry). The spacer between two sections and a
//! draft field row carry their own heights.
//!
//! The Large List layout paints taller item rows (gui-library-first-layout
//! design D9): a flat list in it takes 112 px for its top-level and leaf rows,
//! while a heading, a spacer, a draft field row, a tree's branch, and a tree's
//! nested leaf keep the heights above. The Compact layout keeps 56 px. The
//! Thumbnails layout is the grid's ([`grid`](super::grid)): its role heights are
//! zero, and the tile that opens a tile row carries the row's height as its own
//! extra height, because a tile row's height comes from the measured width.

use crate::bridge::frame::list::{GuiListFrame, GuiListShape, GuiRowRole};
use crate::gui_core::GuiListLayout;
use crate::window::components::list::viewport::RowHeights;

use super::super::geometry::{TREE_BAND_ROW_HEIGHT, TREE_EPISODE_ROW_HEIGHT, TREE_ROOT_ROW_HEIGHT};
use super::tree::geometry::{TREE_BRANCH_ROW_HEIGHT, TREE_LEAF_ROW_HEIGHT, TREE_SPACER_HEIGHT};

/// A top-level row's height, in logical pixels.
const LIBRARY_ROW_HEIGHT: f32 = 56.0;

/// A top-level row's height in the Large List layout, in logical pixels
/// (gui-library-first-layout design D9): the 96 px art box and the padding
/// either side of the title block.
const LARGE_ROW_HEIGHT: f32 = 112.0;

/// The height a Thumbnails list's item roles state, in logical pixels
/// (gui-library-first-layout design D9): none, because each display row states
/// its own height — the grid's tile row height, from the measured width
/// ([`grid`](super::grid)) — as the row's extra height. A non-zero base would
/// have to be subtracted from every tile row, and a width no scroller has
/// measured would leave that subtraction negative.
const THUMBNAILS_ROW_BASE: f32 = 0.0;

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

/// The top-level row height a tree frame paints at (user direction): the 34 px
/// episode line when the frame's first root row carries a play state and no
/// art, which is a podcast episode under a show. Every other tree keeps 44 px.
#[must_use]
fn tree_root_height(frame: &GuiListFrame) -> f32 {
    let episode = frame
        .rows
        .iter()
        .find(|row| row.role == GuiRowRole::Root)
        .is_some_and(|row| row.play.is_some() && row.art.is_none());
    if episode {
        TREE_EPISODE_ROW_HEIGHT
    } else {
        TREE_ROOT_ROW_HEIGHT
    }
}

/// The heights `frame`'s rows paint at.
#[must_use]
pub(super) fn library_heights(frame: &GuiListFrame) -> RowHeights {
    let letters = frame.letters.is_some();
    // The Large List layout's item rows (gui-library-first-layout design D9):
    // the frame's header names the layout, and only a flat list offers one, so
    // a tree list's own heights stay as they are. The Thumbnails layout states
    // every display row's height itself, so its item roles carry no base height.
    let item = match frame.header.layout {
        Some(GuiListLayout::Large) => LARGE_ROW_HEIGHT,
        Some(GuiListLayout::Thumbnails) => THUMBNAILS_ROW_BASE,
        _ => LIBRARY_ROW_HEIGHT,
    };
    RowHeights {
        root: match frame.shape {
            GuiListShape::Flat => item,
            GuiListShape::Tree => tree_root_height(frame),
        },
        collection: match frame.shape {
            GuiListShape::Flat => item,
            GuiListShape::Tree => TREE_BAND_ROW_HEIGHT,
        },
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
        spacer: match frame.shape {
            GuiListShape::Flat => SECTION_SPACER_HEIGHT,
            GuiListShape::Tree => TREE_SPACER_HEIGHT,
        },
        field: FIELD_ROW_HEIGHT,
    }
}
