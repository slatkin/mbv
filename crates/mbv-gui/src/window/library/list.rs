//! The Library lists' shared row constants and helpers (`add-gui-library-panel`
//! design D7, the port of `lib/library/list.ts`): the fixed row heights every
//! destination's list paints at, the filter's match rule, the A–Z letter rail
//! over a destination's painted rows, and a rail press's jump. The window and
//! scroll geometry every list shares lives in [`geometry`], and the lettered
//! rows and headings in [`lettered`]. A list's own row model now lives in the
//! destination that still paints it (`shows_list`, the lettered painter) or in
//! the list levels (`crate::window::components::list`).

mod geometry;
mod lettered;

pub use geometry::{
    GeometryRow, ListWindow, ROWS_IN_VIEW_OVERSCAN, clamp_scroll_top, list_window,
    measure_scroll_top, move_index, rows_height, rows_in_view_ids, scroll_step,
    scroll_top_to_show_cursor,
};
pub use lettered::{
    LetterHeading, LetteredRow, SortLetter, build_lettered_rows, carries_letters, lettered_rail,
};

/// The canvas's letter heading height in logical pixels (design D7).
pub const LETTER_ROW_HEIGHT: f32 = 24.0;
/// The top-level row's height in logical pixels (gui-delineated-rows design
/// D2): every destination's row constant reads it, so a list's geometry and
/// its painted rows share one height.
pub const LIBRARY_ROW_HEIGHT: f32 = 56.0;
/// A nested parent row's height in logical pixels: a nested row keeps its own
/// height (design D1).
pub const NODE_ROW_HEIGHT: f32 = 30.0;
/// A nested leaf row's height in logical pixels.
pub const TRACK_ROW_HEIGHT: f32 = 28.0;

/// The letters the rail spans (design D7): A to Z, as the canvas paints it. A
/// `#` heading for a Service's non-alphabetic names stays off the rail. The
/// Shows list's rail spans the same letters (design D12).
pub const RAIL_LETTERS: &[char] = &[
    'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S',
    'T', 'U', 'V', 'W', 'X', 'Y', 'Z',
];

/// Whether a row name survives the filter (design D7, D12): the name contains
/// the filter's text, without case, and an empty filter keeps every name. The
/// same rule narrows every Library destination's list — the lettered lists of
/// the destinations that still paint one, and the collection dropdown's filter
/// row.
#[must_use]
pub fn filter_match(name: &str, filter: &str) -> bool {
    let needle = filter.trim().to_lowercase();
    needle.is_empty() || name.to_lowercase().contains(&needle)
}

/// One letter of the rail (design D7): the letter and the first row under
/// it, or `None`'s row while no painted row carries the letter — a disabled
/// letter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailLetter {
    /// The rail letter.
    pub letter: char,
    /// The first anchored row's id, `None` while the letter is disabled.
    pub row_id: Option<String>,
}

/// The A–Z rail over a destination's painted rows (design D7, D12, D14):
/// each letter with the first row `letter_of` anchors under it — a plain
/// list's item rows, the Shows tree's series rows, never a heading. A letter
/// no anchor carries is disabled.
#[must_use]
pub fn letter_rail_by<Row: GeometryRow>(
    rows: &[Row],
    letter_of: impl Fn(&Row) -> Option<char>,
) -> Vec<RailLetter> {
    RAIL_LETTERS
        .iter()
        .map(|letter| RailLetter {
            letter: *letter,
            row_id: rows
                .iter()
                .find(|row| letter_of(row) == Some(*letter))
                .map(|row| row.id().to_owned()),
        })
        .collect()
}

/// The cursor and scroll offset a rail press leaves (design D7): the first
/// row under `letter`, scrolled so it paints fully — or `None` while no
/// painted row carries the letter, so the press changes nothing. `view` is
/// the list's scroll offset and measured viewport height, the fields every
/// destination's scroll store carries.
#[must_use]
pub fn jump_to_letter(
    rail: &[RailLetter],
    rows: &[impl GeometryRow],
    letter: char,
    view: super::scroll::ListScroll,
) -> Option<(String, f32)> {
    let target = rail
        .iter()
        .find(|entry| entry.letter == letter)
        .and_then(|entry| entry.row_id.as_deref())?;
    Some((
        target.to_owned(),
        scroll_top_to_show_cursor(rows, Some(target), view.scroll_top, view.viewport_height),
    ))
}
