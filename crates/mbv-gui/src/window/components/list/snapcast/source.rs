//! SNAPCAST LIST's source (`gui-component-architecture` design D2, D4, D6,
//! D11; `add-snapcast-service` task 7.5): the screen's rows as the base's list
//! data, its sink, and the picked row the window holds.
//!
//! The source is the level's whole data, as LIST BASE's sealed [`ListSource`]
//! requires: the screen list's identity, its rows in paint order, and where its
//! acts go. The base reads it as data and paints it. The level turns on no
//! capability — the screen has no playing row, no letters, and no header — and
//! its rows paint no play state.
//!
//! The row facts are the window's own (design D11): the screen keeps its pick
//! in the window's list map, so a row's one state is the selection fill, and a
//! marked Snapclient row paints the marked fill. The level arms the base's
//! drag (design D9) where its row build passes its sink to `use_list_rows`, so
//! the rows always carry their drag boxes, and the view turns the drop into
//! the group move.

use std::sync::Arc;

use dioxus_native::prelude::Element;

use crate::bridge::frame::list::{GuiListId, GuiRowCellsFrame, GuiRowKey};
use crate::bridge::frame::snapcast::{
    GuiSnapcastClientFrame, GuiSnapcastFrame, GuiSnapcastGroupFrame, GuiSnapcastStreamFrame,
};
use crate::bridge::intent::{GuiListAct, GuiListDrop};
use crate::window::components::list::private;
use crate::window::components::list::row::{LevelRow, RowFill, RowState};
use crate::window::components::list::sink::ListSink;
use crate::window::components::list::viewport::heights::RowHeights;
use crate::window::components::list::{ListCaps, ListRow, ListSource, RowExtra};
use crate::window::components::list_drag::DragSourceSpec;
use crate::window::components::list_drag::resolve::{RowBox, RowBoxes};
use crate::window::components::snapcast::SnapcastControls;

use super::card::CardPlace;
use super::paint::snapcast_row;

/// The frame row one list row paints: a group, one of its Snapclients, a
/// stream, a section heading, or the gap between two cards.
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
    /// One Snapclient's row, under its group's head or alone.
    Client {
        client: GuiSnapcastClientFrame,
        /// The place the row takes in its group's card.
        place: Option<CardPlace>,
        /// The group whose stream the row chooses, on a lone Snapclient's row:
        /// a group of one client paints no head of its own (user requirement
        /// 2026-12-02: the screen lists Snapclients, not invented groups), so
        /// its row carries the group's stream choice. `None` under a painted
        /// head.
        group: Option<GuiSnapcastGroupFrame>,
        /// Whether that group's stream plays: the stream control's dot.
        stream_playing: bool,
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

/// One screen list's data (design D2, D6, and `gui-native-drag-and-drop`
/// design D3, D16).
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
    /// The Snapclients the user marked, by their Snapserver ids: a marked row
    /// paints the marked fill.
    marked: Vec<String>,
    /// The frame's groups, which name each Snapclient row's group: the key a
    /// drop on the row names (design D16).
    groups: Vec<GuiSnapcastGroupFrame>,
    /// The drag the level's rows arm (design D3): a `Reorder` of the marked
    /// Snapclient rows in paint order, sent through this level's sink.
    drag: DragSourceSpec,
    /// The rows the armed drag carries (gui-native-drag-and-drop design D7),
    /// which paint the carried state; `None` while no drag runs.
    carried: Option<Vec<GuiRowKey>>,
    /// The group key an `Onto` drag hovers (design D16), whose rows paint
    /// `data-drop-target`; `None` while no drag hovers a group.
    drop_target: Option<GuiRowKey>,
}

impl SnapcastSource {
    /// The source of one screen: its list identity, its rows, its sink, the
    /// row the window picked, the marked Snapclients, the frame's groups, the
    /// drag its rows arm, and the rows the armed drag carries and the group it
    /// hovers.
    #[must_use]
    pub(super) fn new(
        id: GuiListId,
        rows: Arc<[ListRow<GuiRowKey, SnapcastCells>]>,
        sink: ListSink<GuiRowKey>,
        selected: Option<GuiRowKey>,
        marked: Vec<String>,
        frame: &GuiSnapcastFrame,
        drag: DragSourceSpec,
        carried: Option<Vec<GuiRowKey>>,
        drop_target: Option<GuiRowKey>,
    ) -> Self {
        Self {
            id,
            rows,
            sink,
            selected,
            marked,
            groups: frame.groups.clone(),
            drag,
            carried,
            drop_target,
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

    // The drag reorder (design D9) is no capability here: the snapcast list's
    // row build arms it by passing its sink to [`super::view`]'s
    // [`use_list_rows`], so its rows always carry their drag boxes, and the
    // level's drag source is the one a row press reads (design D3, D16).
    fn caps(&self) -> ListCaps {
        ListCaps::default()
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
            | SnapcastRowData::Gap => false,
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
            open: None,
            carried: self
                .carried
                .as_ref()
                .is_some_and(|carried| carried.contains(&row.key)),
            drop_target: self
                .drop_target
                .as_ref()
                .is_some_and(|hovered| drop_key_of(row, &self.groups).as_ref() == Some(hovered)),
        }
    }

    fn pick(&self) -> Option<&GuiRowKey> {
        self.selected.as_ref()
    }

    /// The Snapcast screen keeps its clients' marks itself, and paints no drag
    /// box: every press on a client row is that row's move.
    fn drag_box(&self) -> bool {
        false
    }

    fn drag_source(&self) -> Option<DragSourceSpec> {
        Some(self.drag.clone())
    }
}

/// The key a drop on `row` names (design D16): the group key for a group row
/// and for its Snapclient rows, and `None` for the other rows — streams,
/// headings, and gaps — which take no drop.
#[must_use]
pub(super) fn drop_key_of(
    row: &ListRow<GuiRowKey, SnapcastCells>,
    groups: &[GuiSnapcastGroupFrame],
) -> Option<GuiRowKey> {
    match &row.extra.data {
        SnapcastRowData::Group { group, .. } => Some(group.key.clone()),
        SnapcastRowData::Client { client, .. } => groups
            .iter()
            .find(|group| group.clients.iter().any(|row| row.key == client.key))
            .map(|group| group.key.clone()),
        SnapcastRowData::Stream { .. } | SnapcastRowData::Heading | SnapcastRowData::Gap => None,
    }
}

/// Every row's box in paint order for the `Onto` target the screen registers
/// (design D4, D16): like the base's row table, but each row's drop key is the
/// group it belongs to, so a pointer over the row resolves to that group.
#[must_use]
pub(super) fn drop_boxes(
    rows: &[ListRow<GuiRowKey, SnapcastCells>],
    heights: RowHeights,
    groups: &[GuiSnapcastGroupFrame],
) -> RowBoxes {
    let mut top = 0.0;
    let mut boxes = Vec::with_capacity(rows.len());
    for row in rows {
        let height = heights.of(row);
        boxes.push(RowBox::new(
            row.key.clone(),
            top,
            height,
            drop_key_of(row, groups),
        ));
        top += height;
    }
    boxes.into()
}

/// The rows a Snapcast drag starting on `pressed` carries (design D3): every
/// marked Snapclient row, in paint order, when the pressed row is marked, and
/// the pressed row alone otherwise. A pressed key the rows do not hold carries
/// itself alone, so the drag still names the row the user pressed.
#[must_use]
pub(super) fn carried_rows(
    rows: &[ListRow<GuiRowKey, SnapcastCells>],
    marks: &[String],
    pressed: &GuiRowKey,
) -> Vec<GuiRowKey> {
    let marked = |row: &ListRow<GuiRowKey, SnapcastCells>| match &row.extra.data {
        SnapcastRowData::Client { client, .. } => marks.contains(&client.id),
        SnapcastRowData::Group { .. }
        | SnapcastRowData::Stream { .. }
        | SnapcastRowData::Heading
        | SnapcastRowData::Gap => false,
    };
    if !rows.iter().any(|row| &row.key == pressed && marked(row)) {
        return vec![pressed.clone()];
    }
    rows.iter()
        .filter(|row| marked(row))
        .map(|row| row.key.clone())
        .collect()
}

/// The Snapcast level's drop (design D3, D16): a release over the screen's own
/// list sends one `Reorder` of the rows the drag carries to the group the
/// release hovered, which the view turns into the group move; a release over
/// any other target sends nothing.
pub(super) fn send_drop(
    sink: &ListSink<GuiRowKey>,
    list: &GuiListId,
    rows: Vec<GuiRowKey>,
    drop: GuiListDrop,
) {
    if drop.target == *list {
        sink.send(GuiListAct::Reorder(rows, drop.anchor));
    }
}
