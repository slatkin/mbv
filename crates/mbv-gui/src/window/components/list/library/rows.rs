//! LIBRARY LIST's rows (design D4, D6, D11): the frame's rows as the base's
//! list rows, narrowed by the window's `/` filter, and the rail entries the
//! painted rows support.
//!
//! The frame carries every row its projection mints, in paint order, with the
//! heading rows the projection decided (a letter heading per letter group, and
//! Home's section headings with their spacers). The filter picks the rows the
//! list paints (design D11), so this module narrows them: an item row paints
//! when its title contains the filter's text without case, a heading paints
//! only above a kept row, and a spacer paints only between two sections that
//! both kept a row. Outside a filter every row paints, so the painted rows are
//! the frame's.
//!
//! The rail follows the painted rows, not the frame: a letter anchors on the
//! first painted row under its heading, so a letter whose rows the filter
//! dropped paints disabled, exactly as it does today.

use crate::bridge::frame::list::{
    GuiLettersFrame, GuiListFrame, GuiListRowFrame, GuiRowKey, GuiRowRole,
};
use crate::window::components::list::ListRow;

#[cfg(test)]
mod tests;

/// One letter of the A to Z rail (design D6): the letter and the first painted
/// row under it, `None` while no painted row carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RailEntry {
    /// The rail letter.
    pub letter: char,
    /// The first painted row under the letter.
    pub first: Option<GuiRowKey>,
}

/// Whether `name` survives the `/` filter: it contains the filter's text,
/// without case, and an empty filter keeps every name. The rule every Library
/// list narrows its rows by, and the one the collection dropdown's filter row
/// narrows its entries by.
pub(super) fn filter_match(name: &str, filter: &str) -> bool {
    let needle = filter.trim().to_lowercase();
    needle.is_empty() || name.to_lowercase().contains(&needle)
}

/// The rows `frame` paints under `filter`, in paint order (design D6, D11).
///
/// A heading and a spacer are structural: the projection decides where they go,
/// and the filter keeps one only where the rows it introduces survive. A spacer
/// paints only between two sections that both kept a row, so a filtered list
/// never shows a gap with nothing on one side of it.
#[must_use]
pub(super) fn painted_rows(frame: &GuiListFrame, filter: &str) -> Vec<ListRow<GuiRowKey, ()>> {
    let mut built: Vec<ListRow<GuiRowKey, ()>> = Vec::with_capacity(frame.rows.len());
    // The heading the next kept row paints above itself, until a row keeps it.
    let mut heading: Option<GuiListRowFrame> = None;
    // The spacer the next kept section paints above its heading, once a
    // section has kept a row.
    let mut spacer: Option<GuiListRowFrame> = None;
    // Whether a section already painted a row, so a spacer sits between two
    // sections and not at the list's head.
    let mut emitted = false;
    for row in frame.rows.iter() {
        match row.role {
            GuiRowRole::Heading => heading = Some(row.clone()),
            GuiRowRole::Spacer => {
                if emitted {
                    spacer = Some(row.clone());
                }
            }
            _ => {
                if !filter_match(&row.cells.title, filter) {
                    continue;
                }
                if let Some(spacer) = spacer.take() {
                    built.push(ListRow::from_frame(spacer, ()));
                }
                if let Some(heading) = heading.take() {
                    built.push(ListRow::from_frame(heading, ()));
                }
                built.push(ListRow::from_frame(row.clone(), ()));
                emitted = true;
            }
        }
    }
    built
}

/// The rail over the painted rows (design D6): every letter of `letters`, with
/// the first painted row under its heading. A letter a filter emptied keeps its
/// place and paints disabled.
///
/// A list whose frame carries no rail paints none, so the caller skips this.
/// The row type is the caller level's own: the rail reads the shared cells
/// alone.
#[must_use]
pub(super) fn rail_entries<Extra>(
    rows: &[ListRow<GuiRowKey, Extra>],
    letters: &GuiLettersFrame,
) -> Vec<RailEntry> {
    let mut anchors: Vec<(char, GuiRowKey)> = Vec::new();
    let mut letter: Option<char> = None;
    let mut heading: Option<GuiRowKey> = None;
    for row in rows {
        if row.role == GuiRowRole::Heading {
            heading = Some(row.key.clone());
            letter = row.cells.title.chars().next().filter(|candidate| {
                letters
                    .letters
                    .iter()
                    .any(|entry| entry.letter == *candidate)
            });
            continue;
        }
        if matches!(row.role, GuiRowRole::Spacer | GuiRowRole::Field) {
            continue;
        }
        if let Some(letter) = letter
            && !anchors.iter().any(|(held, _)| *held == letter)
        {
            // The letter's heading is the anchor, so a press brings the
            // heading to the top and the first row rests beneath it.
            let anchor = heading.clone().unwrap_or_else(|| row.key.clone());
            anchors.push((letter, anchor));
        }
    }
    letters
        .letters
        .iter()
        .map(|entry| RailEntry {
            letter: entry.letter,
            first: anchors
                .iter()
                .find(|(held, _)| *held == entry.letter)
                .map(|(_, key)| key.clone()),
        })
        .collect()
}
