//! SNAPCAST LIST's source (`gui-component-architecture` design D2, D4, D6,
//! D11; `add-snapcast-service` task 7.5): the screen's rows as the base's list
//! data, the level's one capability, its sink, and the picked row the window
//! holds.
//!
//! The source is the level's whole data, as LIST BASE's sealed [`ListSource`]
//! requires: the screen list's identity, its rows in paint order, and where its
//! acts go. The base reads it as data and paints it. The level turns on no
//! capability — the screen has no playing row, no letters, and no header — and
//! its rows paint no play state.
//!
//! The row facts are the window's own (design D11): the screen keeps its pick
//! in the window's list map, so a row's one state is the selection fill, and a
//! marked Snapclient row paints the marked fill. The level turns on the base's
//! drag (design D9), whose drop the view turns into the group move.

use std::sync::Arc;

use dioxus_native::prelude::Element;

use crate::bridge::frame::list::{GuiListId, GuiRowCellsFrame, GuiRowKey};
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastGroupFrame, GuiSnapcastOfflineFrame, GuiSnapcastStreamFrame,
};
use crate::window::components::list::private;
use crate::window::components::list::row::{LevelRow, RowFill, RowState};
use crate::window::components::list::sink::ListSink;
use crate::window::components::list::{ListCap, ListCaps, ListRow, ListSource, RowExtra};
use crate::window::components::snapcast::SnapcastControls;

use super::card::CardPlace;
use super::paint::snapcast_row;

/// The frame row one list row paints: a group, one of its Snapclients, a
/// stream, a section heading, the gap between two cards, or the Offline
/// section's header.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum SnapcastRowData {
    /// A group's head row, which is its card's first row.
    Group {
        group: GuiSnapcastGroupFrame,
        /// The place the head takes in its card.
        place: CardPlace,
        /// Whether any row of this group holds the pick: the head then paints
        /// the raised fill and the accent rail, as the mockup's picked group
        /// does.
        picked: bool,
        /// Whether the group's stream plays: the stream control's dot paints
        /// green while it does and dim while it does not.
        stream_playing: bool,
    },
    /// One Snapclient's row, under its group or in the Offline section. The
    /// row is offline by its section, not by whether the server reported a
    /// last-seen time: an offline row shows the label its section computes,
    /// and a connected one shows none.
    Client {
        client: GuiSnapcastClientFrame,
        offline: bool,
        last_seen: Option<String>,
        /// The place the row takes in its group's card, `None` in the Offline
        /// section, whose rows paint outside a card.
        place: Option<CardPlace>,
    },
    /// One stream's row, in the card the stream rows share.
    Stream {
        stream: GuiSnapcastStreamFrame,
        /// The place the row takes in the streams' card.
        place: CardPlace,
    },
    /// The Streams or Groups section's heading: a label over the rows.
    Heading,
    /// The 14 px gap between two cards, and under a section label: the base's
    /// own spacer row, which paints no cell and takes no press.
    Gap,
    /// The Offline section's header, with the count it shows.
    Offline {
        offline: GuiSnapcastOfflineFrame,
        open: bool,
    },
}

/// The level's own cells (design D2): the typed frame row and the screen's row
/// controls. The row's own painter reads both; the base never looks inside.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SnapcastCells {
    /// The frame row this row paints.
    pub(super) data: SnapcastRowData,
    /// Where every control of the row sends its command.
    pub(super) controls: SnapcastControls,
}

impl private::Sealed for SnapcastCells {}

impl RowExtra for SnapcastCells {
    fn paint(&self, _cells: &GuiRowCellsFrame) -> Option<Element> {
        None
    }
}

impl private::RowPainter for SnapcastCells {
    fn paint_row(paint: &LevelRow<'_, Self>) -> Option<Element> {
        Some(snapcast_row(paint))
    }
}

/// One screen list's data (design D2, D6).
pub(super) struct SnapcastSource {
    /// The screen list's identity, which the window keys its state by.
    id: GuiListId,
    /// The rows the screen paints, in paint order.
    rows: Arc<[ListRow<GuiRowKey, SnapcastCells>]>,
    /// Where the screen's acts go: the base sends them, and the level's send
    /// records the pick and nothing else.
    sink: ListSink<GuiRowKey>,
    /// The row the window picked, `None` while it picked none.
    selected: Option<GuiRowKey>,
    /// The Offline section's header key: the one row the base paints as an
    /// open parent.
    offline_key: GuiRowKey,
    /// Whether the window opened the Offline section.
    offline_open: bool,
    /// The Snapclients the user marked, by their Snapserver ids: a marked row
    /// paints the marked fill.
    marked: Vec<String>,
}

impl SnapcastSource {
    /// The source of one screen: its list identity, its rows, its sink, the
    /// row the window picked, and the Offline section's open state.
    #[must_use]
    pub(super) fn new(
        id: GuiListId,
        rows: Arc<[ListRow<GuiRowKey, SnapcastCells>]>,
        sink: ListSink<GuiRowKey>,
        selected: Option<GuiRowKey>,
        offline_key: GuiRowKey,
        offline_open: bool,
        marked: Vec<String>,
    ) -> Self {
        Self {
            id,
            rows,
            sink,
            selected,
            offline_key,
            offline_open,
            marked,
        }
    }
}

impl private::Sealed for SnapcastSource {}

impl ListSource for SnapcastSource {
    type Key = GuiRowKey;
    type Extra = SnapcastCells;

    fn id(&self) -> &GuiListId {
        &self.id
    }

    fn rows(&self) -> &[ListRow<GuiRowKey, SnapcastCells>] {
        &self.rows
    }

    fn caps(&self) -> ListCaps {
        ListCaps::new(&[ListCap::Reorder])
    }

    fn sink(&self) -> ListSink<GuiRowKey> {
        self.sink.clone()
    }

    fn row_state(&self, row: &ListRow<GuiRowKey, SnapcastCells>) -> RowState {
        let marked = match &row.extra.data {
            SnapcastRowData::Client { client, .. } => self.marked.contains(&client.id),
            SnapcastRowData::Group { .. }
            | SnapcastRowData::Stream { .. }
            | SnapcastRowData::Heading
            | SnapcastRowData::Gap
            | SnapcastRowData::Offline { .. } => false,
        };
        RowState {
            fill: if self.selected.as_ref() == Some(&row.key) {
                RowFill::Selected
            } else if marked {
                RowFill::Marked
            } else {
                RowFill::Rest
            },
            cursor: false,
            open: (row.key == self.offline_key).then_some(self.offline_open),
        }
    }

    fn pick(&self) -> Option<&GuiRowKey> {
        self.selected.as_ref()
    }
}
