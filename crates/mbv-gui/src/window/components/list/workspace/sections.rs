//! WORKSPACE's album sections (change `artist-page-album-sections` design D5):
//! the fold a Tracklist body paints its rows through.
//!
//! An album header is an expandable `Heading` row, and the rows up to the next
//! heading are its tracks. The accordion holds at most one section open, so the
//! fold keeps every heading and drops the `Leaf` rows of the closed ones. It
//! runs before the level builds its rows, so the heights, the virtual window,
//! the scroll extent, and the drag source see only the rows the user sees.
//!
//! A heading that opens nothing — the Audiobooks chapter band, the flat table's
//! letter heading — closes none of the rows under it, and a body with no heading
//! at all keeps every row, as the album page's own tracklist does.

use crate::bridge::frame::list::{GuiListRowFrame, GuiRowKey, GuiRowRole};

/// The rows a Tracklist body paints (design D5): every row of `rows`, less the
/// `Leaf` rows a closed album section holds. `open` is the one section the
/// accordion holds open, and `None` closes every section.
#[must_use]
pub(super) fn fold_sections(
    rows: &[GuiListRowFrame],
    open: Option<&GuiRowKey>,
) -> Vec<GuiListRowFrame> {
    let mut folded = Vec::with_capacity(rows.len());
    // Whether the section the fold is in paints its rows. The rows above the
    // first heading belong to no section, so they paint.
    let mut shown = true;
    for row in rows {
        if row.role == GuiRowRole::Heading && row.expandable {
            shown = open == Some(&row.key);
        }
        if shown || row.role != GuiRowRole::Leaf {
            folded.push(row.clone());
        }
    }
    folded
}
