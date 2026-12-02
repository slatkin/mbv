//! SNAPCAST LIST's rows (`add-snapcast-service` task 7.5): the screen's frame as
//! LIST BASE rows, in paint order. A group is its row, and its connected
//! Snapclients follow it as nested rows, so the group reads as their parent and
//! a selection covers one row of them.
//!
//! The row's text cells carry what the base reads as data — the group's or the
//! Snapclient's name — and the level's own cells carry the typed frame row and
//! the screen's controls, which the painter reads. Every key is the frame's, so
//! a press addresses the row the frame minted.

use crate::bridge::frame::list::{
    GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::bridge::frame::snapcast::GuiSnapcastFrame;
use crate::window::components::list::ListRow;
use crate::window::components::snapcast::SnapcastControls;

use super::source::{SnapcastCells, SnapcastRowData};

/// The screen's rows, in paint order: each group, then its connected
/// Snapclients under it.
pub(super) fn snapcast_rows(
    frame: &GuiSnapcastFrame,
    controls: &SnapcastControls,
) -> Vec<ListRow<GuiRowKey, SnapcastCells>> {
    let mut rows = Vec::new();
    for group in &frame.groups {
        rows.push(row(
            title_row(group.key.clone(), GuiRowRole::Root, 0, &group.name),
            SnapcastRowData::Group(group.clone()),
            controls,
        ));
        for client in &group.clients {
            rows.push(row(
                title_row(client.key.clone(), GuiRowRole::Leaf, 1, &client.name),
                SnapcastRowData::Client(client.clone()),
                controls,
            ));
        }
    }
    rows
}

/// One row's neutral facts: a key, a role, a depth, and a title, with no play
/// state, art, span, or hover control — the screen's controls are the level's
/// own cells.
fn title_row(key: GuiRowKey, role: GuiRowRole, depth: usize, title: &str) -> GuiListRowFrame {
    GuiListRowFrame {
        key,
        role,
        depth,
        cells: GuiRowCellsFrame {
            number: None,
            title: title.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// One level row: the neutral facts, the typed frame row, and the controls.
fn row(
    frame: GuiListRowFrame,
    data: SnapcastRowData,
    controls: &SnapcastControls,
) -> ListRow<GuiRowKey, SnapcastCells> {
    let mut row = ListRow::from_frame(
        frame,
        SnapcastCells {
            data,
            controls: controls.clone(),
        },
    );
    row.extra_height = 0.0;
    row
}
