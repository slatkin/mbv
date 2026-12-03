//! QUEUE's source (design D2, D4, D9, D11): the queue frame's rows as the
//! base's list data, the level's capabilities, its sink, and the window's row
//! facts.
//!
//! The source is the level's whole data, as LIST BASE's sealed [`ListSource`]
//! requires: the list identity the consumer names, the rows in paint order
//! ([`super::rows`]), the now-playing row mechanic the Queue turns on (the
//! `ActiveRow` capability), and where its acts go. The base reads it as data
//! and paints it. The drag reorder (design D9) is no capability: the Queue's
//! row build arms it by passing its sink to `use_list_rows`.
//!
//! The row facts are the window's own (design D11): the marked slot paints the
//! marked fill, which the level's root token values name, and the slot under
//! the cursor reveals itself. The now-playing row is the base's `ActiveRow`
//! mechanic, so the level states the fact (the row plays) and the base owns the
//! fill; the Queue's cursor row and its now-playing row cannot paint two
//! different mechanics. The row hover is the stylesheet's (`gui-component-
//! architecture` task 10.2), so the level's cells carry no hover fact.

use std::collections::HashSet;
use std::sync::Arc;

use dioxus_native::prelude::Element;

use crate::bridge::frame::list::{GuiListId, GuiRowCellsFrame, GuiRowKey};
use crate::bridge::frame::queue::{GuiQueue, GuiSemanticState};
use crate::window::components::list::private;
use crate::window::components::list::row::{LevelRow, RowFill, RowState};
use crate::window::components::list::sink::ListSink;
use crate::window::components::list::{ListCap, ListCaps, ListRow, ListSource, RowExtra};
use mbv_queue::QueueSlotId;

use super::row::queue_row;

/// The mechanics a Queue list turns on: the row the playhead is on (design D3,
/// D4). The drag reorder (design D9) is no capability here: the Queue's row
/// build arms it by passing its sink to [`super::view`]'s [`use_list_rows`].
pub(super) const QUEUE_CAPS: &[ListCap] = &[ListCap::ActiveRow];

/// The level's own cells (design D2): the row's slot, its played or resume
/// state, which picks the title's look, the progress ring's percent, and the
/// play mark, and the music exemption. The ordinal rides the neutral row's
/// number cell.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct QueueCells {
    /// The row's stable slot: the ring reads the playhead's active slot against
    /// it, and the base's row carries only the core's mapped key.
    pub(super) slot: QueueSlotId,
    /// The row's semantic state, from the frame's per-row state.
    pub(super) state: GuiSemanticState,
    /// Music is exempt from played state: no mark and no played look.
    pub(super) music: bool,
}

impl private::Sealed for QueueCells {}

impl RowExtra for QueueCells {
    fn paint(&self, _cells: &GuiRowCellsFrame) -> Option<Element> {
        None
    }
}

impl private::RowPainter for QueueCells {
    fn paint_row(paint: &LevelRow<'_, Self>) -> Option<Element> {
        Some(queue_row(paint))
    }
}

/// One Queue list's data (design D2, D4).
pub(super) struct QueueSource {
    /// The list instance the consumer names.
    id: GuiListId,
    /// The rows the list paints, in paint order.
    rows: Arc<[ListRow<QueueSlotId, QueueCells>]>,
    /// The mechanics the level turns on.
    caps: ListCaps,
    /// Where the list's acts go.
    sink: ListSink<QueueSlotId>,
    /// The slots marked for a bulk action: they paint the marked fill.
    marked: HashSet<QueueSlotId>,
    /// The slot under the cursor: it reveals itself when the keyboard lands on
    /// it.
    cursor: Option<QueueSlotId>,
}

impl QueueSource {
    /// The source of one queue list: its identity, its painted rows, the frame
    /// facts its rows paint from, and where its acts go.
    #[must_use]
    pub(super) fn new(
        id: GuiListId,
        rows: Arc<[ListRow<QueueSlotId, QueueCells>]>,
        sink: ListSink<QueueSlotId>,
        queue: &GuiQueue,
    ) -> Self {
        Self {
            id,
            rows,
            caps: ListCaps::new(QUEUE_CAPS),
            sink,
            marked: queue
                .marks
                .iter()
                .copied()
                .map(QueueSlotId::from_raw)
                .collect(),
            cursor: queue.cursor.map(QueueSlotId::from_raw),
        }
    }
}

impl private::Sealed for QueueSource {}

impl ListSource for QueueSource {
    type Key = QueueSlotId;
    type Extra = QueueCells;

    fn id(&self) -> &GuiListId {
        &self.id
    }

    fn rows(&self) -> &[ListRow<QueueSlotId, QueueCells>] {
        &self.rows
    }

    fn caps(&self) -> ListCaps {
        self.caps
    }

    fn sink(&self) -> ListSink<QueueSlotId> {
        self.sink.clone()
    }

    fn row_state(&self, row: &ListRow<QueueSlotId, QueueCells>) -> RowState {
        RowState {
            fill: if self.marked.contains(&row.key) {
                RowFill::Marked
            } else {
                RowFill::Rest
            },
            cursor: self.cursor.as_ref() == Some(&row.key),
            open: None,
        }
    }

    fn cursor(&self) -> Option<&QueueSlotId> {
        self.cursor.as_ref()
    }
}

/// The core's row key for one queue slot: the slot's raw number, which the
/// core's Queue resolution reads back (design D2, D7).
#[must_use]
pub(super) fn queue_row_key(slot: QueueSlotId) -> GuiRowKey {
    GuiRowKey::new(slot.raw().to_string())
}
