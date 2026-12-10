//! WORKSPACE's row heights (design D3): the one constant per row role the
//! table paints. A data row is its 36 px card plus the 2 px gap the card paints
//! above itself, and a heading is the look's own line: the Table look's label,
//! and the Tracklist look's album header. The spacer and the draft field row
//! keep the base's Library values; a body carries neither today.

use crate::window::components::list::viewport::RowHeights;

use super::view::WorkspaceLook;

/// A data row's height, in logical pixels: the card's 8 px padding over and
/// under its 13 px title line (`row::WORKSPACE_ROW_FONT_PX`).
const WORKSPACE_ROW_HEIGHT: f32 = 38.0;

/// A heading's height in the Table look, in logical pixels: the label's 12 px
/// margin above its 30 px line, which the heading's padding paints.
const WORKSPACE_HEADING_HEIGHT: f32 = 42.0;

/// An album header's height in the Tracklist look, in logical pixels: the
/// mockup's pitch between two closed headers (change
/// `artist-page-album-sections` design D6).
const TRACKLIST_HEADER_HEIGHT: f32 = 28.0;

/// The column header row's height, in logical pixels: the former table's
/// `#`/`TITLE`/`TIME` line.
pub(super) const WORKSPACE_HEADER_HEIGHT: f32 = 32.0;

/// The heights a Workspace body's rows paint at. A heading takes the look's own
/// height, because the Table look's labels and the Tracklist look's album
/// headers are different rows.
#[must_use]
pub(super) fn workspace_heights(look: WorkspaceLook) -> RowHeights {
    RowHeights {
        root: WORKSPACE_ROW_HEIGHT,
        branch: WORKSPACE_ROW_HEIGHT,
        leaf: WORKSPACE_ROW_HEIGHT,
        heading: match look {
            WorkspaceLook::Table => WORKSPACE_HEADING_HEIGHT,
            WorkspaceLook::Tracklist => TRACKLIST_HEADER_HEIGHT,
        },
        // A Workspace body carries no section gap and no rename draft today;
        // the values are the Library list's, so a body that gains one paints
        // the same gap every other list paints.
        spacer: 20.0,
        field: 46.0,
    }
}
