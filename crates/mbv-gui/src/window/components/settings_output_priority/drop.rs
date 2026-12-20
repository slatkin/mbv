//! The act a release in the Output priority card sends (`output-priority` design
//! D8): one position in the card's two groups, read as the ranking edit it means.
//!
//! The card's row table carries both groups, so a position is one edge of that
//! table: an edge among the ranked rows ranks a device or moves a ranked one, and
//! an edge past the "Not ranked" heading removes a ranked device. The act's
//! `position` indexes the ranked group with the pressed device's own row already
//! removed, so a position below that row counts one row less, and a position that
//! leaves the row where it is sends nothing.

use crate::bridge::frame::list::GuiRowKey;
use crate::bridge::intent::GuiRowAnchor;
use crate::bridge::settings::GuiSettingsCommand;
use crate::window::components::settings_output_priority::rows::CardRow;

/// The act a release at `anchor` sends for the row pressed at `pressed` (design
/// D8), `None` when the release changes nothing: a device dropped back in its
/// own group, and a row dropped where it already sits. A row that names no
/// device, the heading, sends nothing.
#[must_use]
pub(super) fn act(
    rows: &[CardRow],
    pressed: &GuiRowKey,
    anchor: &GuiRowAnchor,
) -> Option<GuiSettingsCommand> {
    let pressed_row = rows.iter().find(|row| row.key() == *pressed)?;
    let device = pressed_row.device()?.clone();
    let edge = edge_of(rows, anchor)?;
    let ranked = rows.iter().filter(|row| row.ranked()).count();
    if edge > ranked {
        return pressed_row
            .ranked()
            .then_some(GuiSettingsCommand::RemoveOutputDevice { device });
    }
    let own = rows
        .iter()
        .take(ranked)
        .position(|row| row.key() == *pressed);
    let position = own.map_or(edge, |own| edge - usize::from(edge > own));
    if own == Some(position) {
        return None;
    }
    Some(match own {
        Some(_) => GuiSettingsCommand::MoveOutputDevice { device, position },
        None => GuiSettingsCommand::RankOutputDevice { device, position },
    })
}

/// The edge a drop's anchor names in this table (design D8): the row it lands
/// above, the edge below the row it lands after, and the table's end. An `Onto`
/// anchor names no edge of a card.
fn edge_of(rows: &[CardRow], anchor: &GuiRowAnchor) -> Option<usize> {
    match anchor {
        GuiRowAnchor::Before(key) => index_of(rows, key),
        GuiRowAnchor::After(key) => index_of(rows, key).map(|index| index + 1),
        GuiRowAnchor::End => Some(rows.len()),
        GuiRowAnchor::Onto(..) => None,
    }
}

/// The table's index of the row at `key`.
fn index_of(rows: &[CardRow], key: &GuiRowKey) -> Option<usize> {
    rows.iter().position(|row| row.key() == *key)
}
