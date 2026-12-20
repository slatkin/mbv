//! LIST BASE's drop line (gui-native-drag-and-drop design D7): the one
//! absolutely positioned element a drop target's scroll content paints at the
//! hovered position's content y, so the line scrolls with the rows and does not
//! depend on which rows the virtual window has mounted. A position on another
//! list, or no position — including a no-op one (design D6) — paints no line.
//!
//! The position's content y comes from the target's whole row table, not from
//! the mounted rows: the top edge of the row a `Before` lands above, the bottom
//! edge of the row an `After` lands below, and the table's length for the
//! list's end. The line keeps the `--list-row-insertion` token and the size
//! constants the old reorder's line painted with.
//!
//! The Settings screen's Output priority card paints this same line over its own
//! rows (`settings_output_priority` design D8), so the card and the Queue show
//! one insertion position.

use crate::bridge::frame::list::GuiListId;
use crate::bridge::intent::GuiRowAnchor;
use crate::window::components::list_drag::ListDragSession;
use crate::window::components::list_drag::resolve::{RowBox, RowBoxes, content_height};

/// The insertion line's height, in logical pixels (design D7): the token is
/// `--list-row-insertion`.
const INSERTION_HEIGHT_PX: f32 = 2.0;

/// The insertion line's corner radius, in logical pixels (design D7).
const INSERTION_RADIUS_PX: f32 = 1.0;

/// The insertion line's inset from the list's edges, in logical pixels
/// (design D7).
const INSERTION_INSET_PX: f32 = 8.0;

/// The content y the drop line paints at for `list`, `None` while no drag is
/// under way, the hovered position belongs to another list, or it names no row
/// (design D7).
#[must_use]
pub(in crate::window::components) fn insertion_y(
    session: Option<&ListDragSession>,
    list: &GuiListId,
    boxes: Option<&RowBoxes>,
) -> Option<f32> {
    session
        .and_then(ListDragSession::hover)
        .filter(|hover| hover.target == *list)
        .and_then(|hover| boxes.and_then(|boxes| anchor_content_y(boxes, &hover.anchor)))
}

/// The content y a drop anchor names in a row table (design D5, D7): the top
/// edge of the row a `Before` lands above, the bottom edge of the row an
/// `After` lands below, the table's length for the list's end, and nothing for
/// an `Onto` anchor, which a `Between` list never shows.
#[must_use]
pub(in crate::window::components) fn anchor_content_y(
    boxes: &[RowBox],
    anchor: &GuiRowAnchor,
) -> Option<f32> {
    match anchor {
        GuiRowAnchor::Before(key) => boxes.iter().find(|row| &row.key == key).map(|row| row.top),
        GuiRowAnchor::After(key) => boxes
            .iter()
            .find(|row| &row.key == key)
            .map(|row| row.top + row.height),
        GuiRowAnchor::End => Some(content_height(boxes)),
        GuiRowAnchor::Onto(..) => None,
    }
}

/// The insertion line's style at content y `y` (design D7): absolutely
/// positioned across the scroll content at `y`, with the token's colour, and
/// taking no pointer input, so a press under it stays the row's.
#[must_use]
pub(in crate::window::components) fn insertion_line_style(y: f32) -> String {
    format!(
        "position: absolute; left: 0; right: 0; top: {y}px; height: {INSERTION_HEIGHT_PX}px; \
         margin: 0 {INSERTION_INSET_PX}px; border-radius: {INSERTION_RADIUS_PX}px; \
         background: var(--list-row-insertion); pointer-events: none;"
    )
}
