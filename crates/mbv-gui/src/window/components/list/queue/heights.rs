//! QUEUE's row heights (design D3): the queue's fixed 40 px rows, flush against
//! one another. Every role the level paints — an item row, and the heading and
//! spacer a queue never mints — keeps the one height, so a stacked row starts
//! one 40 px stride below its neighbour (design D3 of `gui-delineated-rows`).

use crate::window::components::list::viewport::RowHeights;

/// The canvas's fixed queue row height in logical pixels (design D3 of
/// `gui-delineated-rows`).
const QUEUE_ROW_HEIGHT_PX: f32 = 40.0;

/// The heights a Queue list's rows paint at.
#[must_use]
pub(super) fn queue_heights() -> RowHeights {
    RowHeights::uniform(QUEUE_ROW_HEIGHT_PX)
}
