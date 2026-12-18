//! WORKSPACE's row heights (design D3): the one constant per row role the
//! table paints. A data row is its 36 px card plus the 2 px gap the card paints
//! above itself, a heading is a section header, and a `Seasons`
//! body's leaf is the detailed episode row, which carries a description under
//! its title line (change `shows-hero-season-sections` design D6). The spacer
//! and the draft field row keep the base's Library values; a body carries
//! neither today. An open section's block is no role height: the level adds it
//! to that one row through the row's `extra_height` (`section_header.rs`).

use crate::window::components::list::viewport::RowHeights;

use super::view::WorkspaceLook;

/// A data row's height, in logical pixels: the card's 8 px padding over and
/// under its title line (`row::WORKSPACE_ROW_FONT_PX`).
const WORKSPACE_ROW_HEIGHT: f32 = 38.0;

/// A section header's height, in logical pixels: the mockup's pitch between two
/// closed headers (change `artist-page-album-sections` design D6), and the title
/// line's own height on a body whose open section heads a block (change
/// `shows-hero-season-sections` design D5).
pub(super) const SECTION_HEADER_HEIGHT: f32 = 28.0;

/// A description's font size, in CSS pixels (change `gui-ui-refresh` design D1:
/// the canvas's 12 px synopsis): the row's body text, so a row reads at one size
/// ([`super::row::WORKSPACE_ROW_FONT_PX`]).
pub(super) const DESCRIPTION_FONT_PX: f32 = super::row::WORKSPACE_ROW_FONT_PX;

/// A description's weight (design D1): the canvas's light synopsis, one step
/// under every title's weight.
pub(super) const DESCRIPTION_WEIGHT: f32 = 300.0;

/// A description line's height, in logical pixels (design D1): the canvas's
/// 18 px line under its 12 px text.
pub(super) const DESCRIPTION_LINE_HEIGHT: f32 = 18.0;

/// The lines a `Seasons` leaf's description shows before its box cuts the rest
/// (change `shows-hero-season-sections` design D6): Blitz has no line clamp, so
/// the painter wraps the text and cuts it after these lines with the shared
/// ellipsis (`truncate::cut_lines`).
pub(super) const DESCRIPTION_LINES: u16 = 2;

/// The description's cut height, in logical pixels: the lines it shows at their
/// line height, which the painter sets as the box's `max-height`
/// (`episode_row.rs`).
pub(super) const DESCRIPTION_CUT_HEIGHT: f32 = DESCRIPTION_LINES as f32 * DESCRIPTION_LINE_HEIGHT;

/// A `Seasons` body's leaf height, in logical pixels (change
/// `shows-hero-season-sections` design D6): the episode's title line, then its
/// description cut to two lines. A leaf that carries no description paints one
/// line at the same height, so a body's rows keep one pitch whichever
/// description the Service gave.
pub(super) const DETAILED_ROW_HEIGHT: f32 = WORKSPACE_ROW_HEIGHT + DESCRIPTION_CUT_HEIGHT;

/// The column header row's height, in logical pixels: the former table's
/// `#`/`TITLE`/`TIME` line.
pub(super) const WORKSPACE_HEADER_HEIGHT: f32 = 32.0;

/// The heights a Workspace body's rows paint at, for the look the body paints.
#[must_use]
pub(super) fn workspace_heights(look: WorkspaceLook) -> RowHeights {
    RowHeights {
        root: WORKSPACE_ROW_HEIGHT,
        // A Workspace body paints no collection band, so its band height
        // follows its top-level row's.
        collection: WORKSPACE_ROW_HEIGHT,
        branch: WORKSPACE_ROW_HEIGHT,
        leaf: match look {
            // A Music track list's rows are plain: the title line and the
            // duration beside it (change `artist-page-album-sections` design
            // D2).
            WorkspaceLook::Table | WorkspaceLook::Tracklist => WORKSPACE_ROW_HEIGHT,
            // A Shows season's rows carry the episode's description under its
            // title line (change `shows-hero-season-sections` design D6).
            WorkspaceLook::Seasons => DETAILED_ROW_HEIGHT,
        },
        heading: SECTION_HEADER_HEIGHT,
        // A Workspace body carries no section gap and no rename draft today;
        // the values are the Library list's, so a body that gains one paints
        // the same gap every other list paints.
        spacer: 20.0,
        field: 46.0,
    }
}
