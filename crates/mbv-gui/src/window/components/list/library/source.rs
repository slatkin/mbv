//! LIBRARY LIST's source (design D2, D4, D6, D11): the frame's painted rows,
//! the level's capabilities, the list's sink, and the window's row facts.
//!
//! The source is the level's whole data, as LIST BASE's sealed [`ListSource`]
//! requires: the list identity the core minted, the rows in paint order
//! ([`super::rows`]), the mechanics the level turns on (its header, and its
//! letters where the frame carries a rail), and where its acts go. The base
//! reads it as data and paints it.
//!
//! The row facts are the window's own (design D11): an open tree node reports
//! its open state, so the base's rails and its `aria-expanded` follow the list
//! state the window holds. The picked row's fill comes from the core's pick on
//! the frame, which the Hero also paints (design D6).
//!
//! The drag is the Library panel's own (`gui-native-drag-and-drop` design D3):
//! the panel passes the source flag to the list it paints, so the level's rows
//! arm an `Enqueue` drag there and the Search results list arms none.

use std::sync::Arc;

use crate::bridge::frame::list::{GuiListFrame, GuiListId, GuiListNoticeFrame, GuiRowKey};
use crate::window::components::list::{
    ListCap, ListCaps, ListRow, ListSink, ListSource, RowFill, RowState,
};
use crate::window::components::list_drag::DragSourceSpec;
use crate::window::list_states::ListState;

#[cfg(test)]
mod tests;

/// The mechanics a Library list whose frame carries no rail turns on: the
/// header band above its rows.
pub(super) const PLAIN_CAPS: &[ListCap] = &[ListCap::Header];

/// The mechanics a lettered list turns on: the header band, and the letter
/// headings with the A to Z rail.
pub(super) const LETTERED_CAPS: &[ListCap] = &[ListCap::Header, ListCap::Letters];

/// One Library list's data (design D2, D6).
pub(super) struct LibraryListSource {
    /// The list instance the core minted.
    id: GuiListId,
    /// The rows the list paints, in paint order.
    rows: Arc<[ListRow<GuiRowKey, ()>]>,
    /// The mechanics the level turns on.
    caps: ListCaps,
    /// Where the list's acts go.
    sink: ListSink<GuiRowKey>,
    /// The one notice the list paints above its rows.
    notice: Option<GuiListNoticeFrame>,
    /// The row the list fills, `None` while it fills none.
    selected: Option<GuiRowKey>,
    /// The window's row facts: the open nodes.
    state: ListState,
    /// The drag the level's rows arm (design D3), `None` on a list the panel
    /// made no source.
    drag: Option<DragSourceSpec>,
}

/// The row a list fills (design D6, D11): the core's pick on the frame, else
/// the window's own pick. The core owns the selection of every Library
/// destination, so its pick wins and the fill names the row the Hero shows;
/// the window's pick fills the lists the core picks no row of — the Search
/// results' highlight, the Playlists screen's pick, and the display-only
/// Upcoming rows.
///
/// `summary_pick` is the destination's summary panel pick (design D7 of
/// `library-summary-panel`): while the panel holds one, the main list fills no
/// row, so the press the panel took leaves no ghost highlight in the list
/// behind it.
#[must_use]
pub(super) fn painted_pick(
    frame: &GuiListFrame,
    state: &ListState,
    summary_pick: Option<&GuiRowKey>,
) -> Option<GuiRowKey> {
    if summary_pick.is_some() {
        return None;
    }
    frame.selected.clone().or_else(|| state.selected.clone())
}

impl LibraryListSource {
    /// The source of one list: its identity, its painted rows, its one notice,
    /// the window state its rows paint from, and the drag they arm.
    #[must_use]
    pub(super) fn new(
        id: GuiListId,
        rows: Arc<[ListRow<GuiRowKey, ()>]>,
        notice: Option<GuiListNoticeFrame>,
        selected: Option<GuiRowKey>,
        state: ListState,
        lettered: bool,
        sink: ListSink<GuiRowKey>,
        drag: Option<DragSourceSpec>,
    ) -> Self {
        let caps = if lettered { LETTERED_CAPS } else { PLAIN_CAPS };
        Self {
            id,
            rows,
            caps: ListCaps::new(caps),
            sink,
            notice,
            selected,
            state,
            drag,
        }
    }
}

impl crate::window::components::list::private::Sealed for LibraryListSource {}

impl ListSource for LibraryListSource {
    type Key = GuiRowKey;
    type Extra = ();

    fn id(&self) -> &GuiListId {
        &self.id
    }

    fn rows(&self) -> &[ListRow<GuiRowKey, ()>] {
        &self.rows
    }

    fn caps(&self) -> ListCaps {
        self.caps
    }

    fn sink(&self) -> ListSink<GuiRowKey> {
        self.sink.clone()
    }

    fn pick(&self) -> Option<&GuiRowKey> {
        self.selected.as_ref()
    }

    fn row_state(&self, row: &ListRow<GuiRowKey, ()>) -> RowState {
        RowState {
            fill: if self.selected.as_ref() == Some(&row.key) {
                RowFill::Selected
            } else {
                RowFill::Rest
            },
            cursor: false,
            open: row.expandable.then(|| self.state.open.contains(&row.key)),
            carried: false,
            drop_target: false,
        }
    }

    fn notice(&self) -> Option<&GuiListNoticeFrame> {
        self.notice.as_ref()
    }

    fn drag_source(&self) -> Option<DragSourceSpec> {
        self.drag.clone()
    }
}
