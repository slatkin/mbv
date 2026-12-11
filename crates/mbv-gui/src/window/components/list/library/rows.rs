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
//!
//! An item row carries the Fact columns the measured row width holds
//! (gui-library-first-layout design D8): the header names the destination's
//! columns in priority order, the fit decides how many show, and the row's own
//! values are zipped onto them by their original index, so a column the width
//! dropped never shifts the values of the ones that show. A heading and a
//! spacer carry no column.

use crate::bridge::frame::list::{
    GuiFactColumn, GuiLettersFrame, GuiListFrame, GuiListRowFrame, GuiRowKey, GuiRowRole,
};
use crate::gui_core::GuiListLayout;
use crate::window::components::list::ListRow;
use crate::window::components::list::row::FactColumnCell;

use super::fact_columns::{fit_fact_columns, row_column};

#[cfg(test)]
mod tests;

/// The entries of a rail whose letters name top-level rows (the Shows tree):
/// each letter whose row the list paints.
#[must_use]
pub(super) fn opening_rail_entries<Extra>(
    rows: &[ListRow<GuiRowKey, Extra>],
    letters: &GuiLettersFrame,
) -> Vec<RailEntry> {
    letters
        .letters
        .iter()
        .filter_map(|entry| {
            let first = entry.first.as_ref()?;
            rows.iter().any(|row| &row.key == first).then(|| RailEntry {
                letter: entry.letter,
                first: first.clone(),
            })
        })
        .collect()
}

/// One letter of the A to Z rail (design D6): the letter and the first painted
/// row under it. A letter no painted row carries has no entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RailEntry {
    /// The rail letter.
    pub letter: char,
    /// The first painted row under the letter.
    pub first: GuiRowKey,
}

/// Whether `name` survives the `/` filter: it contains the filter's text,
/// without case, and an empty filter keeps every name. The rule every Library
/// list narrows its rows by, and the one the collection dropdown's filter row
/// narrows its entries by.
pub(super) fn filter_match(name: &str, filter: &str) -> bool {
    let needle = filter.trim().to_lowercase();
    needle.is_empty() || name.to_lowercase().contains(&needle)
}

/// The rows `frame` paints under `filter`, at a row width of `row_width`
/// logical pixels, in paint order (design D6, D8, D11). `row_width` is the
/// width inside the scroller's padding, which decides the Fact columns the item
/// rows carry.
///
/// A heading and a spacer are structural: the projection decides where they go,
/// and the filter keeps one only where the rows it introduces survive. A spacer
/// paints only between two sections that both kept a row, so a filtered list
/// never shows a gap with nothing on one side of it.
#[must_use]
pub(super) fn painted_rows(
    frame: &GuiListFrame,
    filter: &str,
    row_width: f32,
) -> Vec<ListRow<GuiRowKey, ()>> {
    // The columns the row's own width holds (design D8): the fit reads the
    // destination's order, and the Large layout drops the description column
    // because its rows paint the description as a line instead.
    let layout = frame.header.layout.unwrap_or_default();
    let shown = fit_fact_columns(row_width, &frame.header.columns, layout);
    let columns = &frame.header.columns[..shown];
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
                built.push(item_row(row, columns, layout));
                emitted = true;
            }
        }
    }
    built
}

/// One item row and the Fact columns `columns` shows (design D8): each column's
/// cell takes the row's value at that column's own index, so an empty value
/// keeps its cell and a dropped column never shifts the rest. A heading, a
/// spacer, and a draft field carry no column.
///
/// The row takes `layout` as its own fact (gui-library-first-layout design D9):
/// the host paints the row's art box and its description line from it, so the
/// layout a frame names reaches the paint instead of being inferred from the
/// row's own shape.
fn item_row(
    row: &GuiListRowFrame,
    columns: &[GuiFactColumn],
    layout: GuiListLayout,
) -> ListRow<GuiRowKey, ()> {
    let mut built = ListRow::from_frame(row.clone(), ());
    built.layout = layout;
    built.fact_columns = columns
        .iter()
        .enumerate()
        .map(|(index, kind)| FactColumnCell {
            column: row_column(*kind),
            value: row.columns.get(index).cloned().flatten(),
        })
        .collect();
    built
}

/// The rail over the painted rows (design D6, D9): every letter of `letters`,
/// with the row a press scrolls to. Outside the Thumbnails layout that row is
/// the letter's heading, so the heading rests at the top with its first row
/// beneath it. In the Thumbnails layout it is the letter's first item row
/// itself (gui-library-first-layout design D9): the item row paints inside the
/// tile row that holds it, so the reveal scrolls to that tile row's top even
/// where the item is not the row's first tile. A letter with no painted row,
/// also one a filter emptied, is left out.
///
/// A list whose frame carries no rail paints none, so the caller skips this.
/// The row type is the caller level's own: the rail reads the shared cells
/// alone.
#[must_use]
pub(super) fn rail_entries<Extra>(
    rows: &[ListRow<GuiRowKey, Extra>],
    letters: &GuiLettersFrame,
    layout: GuiListLayout,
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
            // A letter's heading is the anchor the other layouts scroll to, so a
            // press brings the heading to the top and the first row rests
            // beneath it. A Thumbnails list anchors on the item row instead: the
            // tile row that holds it is the display row the reveal scrolls to
            // (gui-library-first-layout design D9), and the heading above it is
            // a display row of its own that a press must scroll past.
            let anchor = match layout {
                GuiListLayout::Thumbnails => row.key.clone(),
                _ => heading.clone().unwrap_or_else(|| row.key.clone()),
            };
            anchors.push((letter, anchor));
        }
    }
    letters
        .letters
        .iter()
        .filter_map(|entry| {
            let (letter, first) = anchors.iter().find(|(held, _)| *held == entry.letter)?;
            Some(RailEntry {
                letter: *letter,
                first: first.clone(),
            })
        })
        .collect()
}
