//! WORKSPACE's source (design D2, D4, D6, D11): the Hero body's frame as the
//! base's list data, the level's capabilities, its sink, the drag its rows
//! arm, and the zebra facts the table's rows paint.
//!
//! The source is the level's whole data, as LIST BASE's sealed [`ListSource`]
//! requires: the body list's identity, its rows in paint order, the one
//! capability the table turns on (the active row, whose fill the playing row
//! paints), and where its acts go. The base reads it as data and paints it.
//!
//! The row facts are the window's own (design D11): the table keeps no cursor
//! and no pick, so a row's only state is its stripe — every second data row
//! paints the striped fill, counted over the body's data rows alone, the way
//! the table's `ol` counted its rows before the level existed. The playing row
//! is the base's `ActiveRow` mechanic, so the level states the fact (the row
//! plays) and the base owns the fill.
//!
//! The drag is the table's own (`gui-native-drag-and-drop` design D3): every
//! Workspace the window paints is a Hero body's list band, so the table is
//! always an `Enqueue` source, and a row arms a drag only when its hover
//! controls offer Enqueue.

use std::collections::HashSet;
use std::sync::Arc;

use dioxus_native::prelude::Element;

use crate::bridge::frame::list::{
    GuiListFrame, GuiListId, GuiListNoticeFrame, GuiListRowFrame, GuiRowCellsFrame, GuiRowKey,
    GuiRowRole,
};
use crate::window::components::list::private;
use crate::window::components::list::row::{LevelRow, RowFill, RowState};
use crate::window::components::list::sink::ListSink;
use crate::window::components::list::{ListCap, ListCaps, ListRow, ListSource, RowExtra};
use crate::window::components::list_drag::DragSourceSpec;

use super::episode_row;
use super::fit::WorkspaceFit;
use super::heights::{SEASON_BLOCK_GAP, SEASON_EPISODE_GAP};
use super::row::workspace_row;
use super::section_header::{self, SECTION_BLOCK_HEIGHT};
use super::view::WorkspaceLook;

/// The mechanics a Workspace table turns on: the playing row's active fill
/// over its whole width (design D4).
pub(super) const WORKSPACE_CAPS: &[ListCap] = &[ListCap::ActiveRow];

/// The level's own cells (design D2): a table row paints no cells beside the
/// shared ones — the row's own painter replaces the shared cells, because the
/// table's column grid is the level's look. The cells carry the table's fit
/// (design D12), so every row paints the columns the table's measured width
/// holds, the level's look, so the painter knows which table it is painting
/// (change `artist-page-album-sections` design D2), and a section header's facts
/// (design D6), so the header's painter reads data only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WorkspaceCells {
    /// Which columns the table's measured width holds (design D12).
    fit: WorkspaceFit,
    /// The table the row belongs to (design D2).
    look: WorkspaceLook,
    /// The section header's facts, `None` on every row that heads no section.
    section: Option<Section>,
}

impl WorkspaceCells {
    /// The cells of one row: the columns the table's measured width holds, the
    /// table the row belongs to, and the section header's facts while the row
    /// heads a section.
    #[must_use]
    pub(super) fn new(fit: WorkspaceFit, look: WorkspaceLook, section: Option<Section>) -> Self {
        Self { fit, look, section }
    }

    /// Which columns the table paints (design D12).
    #[must_use]
    pub(super) fn fit(&self) -> WorkspaceFit {
        self.fit
    }

    /// The table the row belongs to (design D2).
    #[must_use]
    pub(super) fn look(&self) -> WorkspaceLook {
        self.look
    }

    /// The section header's facts (design D6), `None` on a row that heads no
    /// section.
    #[must_use]
    pub(super) fn section(&self) -> Option<&Section> {
        self.section.as_ref()
    }
}

/// One section header's facts (change `artist-page-album-sections` design D1,
/// D4, D6; change `shows-hero-season-sections` design D5): what its painter
/// paints and what its press writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Section {
    /// The header's position among the body's expandable headings, counted in
    /// the frame's order (design D1): the swatch colour it paints.
    pub(super) position: usize,
    /// Whether the accordion holds this section open.
    pub(super) open: bool,
    /// Whether the header paints its open block below the title line.
    pub(super) block: bool,
    /// Whether the header takes the season block gap above itself (change
    /// `gui-ui-refresh` design D3): every season header but the series' first,
    /// whose block starts the band.
    pub(super) gap_above: bool,
    /// The body list whose section state a press writes.
    pub(super) id: GuiListId,
}

/// The rows of one body with the level's cells (change `artist-page-album-sections`
/// design D5, D6): every row carries the table's fit and its look, and each
/// expandable heading also carries its section header's facts. The headings are
/// counted in the frame's paint order, which the fold keeps. An open season's
/// header also carries its block's height (change
/// `shows-hero-season-sections` design D5), so the row the block paints in is
/// as tall as the block plus the title line, and the virtual window, the scroll
/// extent, and the drag source read that height.
///
/// The season split adds the gaps here too (change `gui-ui-refresh` design D3):
/// a season header carries the block gap above itself but the series' first,
/// and every episode block carries the episode gap above itself. Each gap is
/// part of its row's `extra_height`, never of a role height, and the row's
/// painter places the space above its own block.
#[must_use]
pub(super) fn workspace_rows(
    frame: &GuiListFrame,
    fit: WorkspaceFit,
    look: WorkspaceLook,
    open: Option<&GuiRowKey>,
) -> Vec<ListRow<GuiRowKey, WorkspaceCells>> {
    let mut position = 0usize;
    frame
        .rows
        .iter()
        .map(|row| {
            let section = section_of(row, &mut position, look, open, &frame.id);
            let mut painted =
                ListRow::from_frame(row.clone(), WorkspaceCells::new(fit, look, section));
            // The painted pixels the row adds to its role's height (design D3,
            // D5): the open season's block and the block gap above a season on
            // a header row, and the episode gap above an episode block.
            painted.extra_height = match painted.extra.section() {
                Some(section) => {
                    let block = if section.block {
                        SECTION_BLOCK_HEIGHT
                    } else {
                        0.0
                    };
                    let gap_above = if section.gap_above {
                        SEASON_BLOCK_GAP
                    } else {
                        0.0
                    };
                    block + gap_above
                }
                None if look == WorkspaceLook::Seasons && row.role == GuiRowRole::Leaf => {
                    SEASON_EPISODE_GAP
                }
                None => 0.0,
            };
            painted
        })
        .collect()
}

/// One row's section header facts (design D5, D6): an expandable `Heading` row
/// heads a section and takes the next position, and every other row heads none.
fn section_of(
    row: &GuiListRowFrame,
    position: &mut usize,
    look: WorkspaceLook,
    open: Option<&GuiRowKey>,
    id: &GuiListId,
) -> Option<Section> {
    if !row.heads_section() {
        return None;
    }
    let at = *position;
    *position += 1;
    let open = open == Some(&row.key);
    Some(Section {
        position: at,
        open,
        // The block belongs to the `Seasons` look alone, and a season with no
        // overview has nothing to put in one.
        block: open
            && look == WorkspaceLook::Seasons
            && row
                .description
                .as_ref()
                .is_some_and(|text| !text.is_empty()),
        // The season split's gap belongs to the `Seasons` look alone too, and
        // the series' first season starts the band with no gap over it.
        gap_above: at > 0 && look == WorkspaceLook::Seasons,
        id: id.clone(),
    })
}

impl private::Sealed for WorkspaceCells {}

impl RowExtra for WorkspaceCells {
    fn paint(&self, _cells: &GuiRowCellsFrame) -> Option<Element> {
        None
    }
}

impl private::RowPainter for WorkspaceCells {
    fn paint_row(paint: &LevelRow<'_, Self>) -> Option<Element> {
        // A section header is the level's own row (change
        // `artist-page-album-sections` design D6): a heading the shared host
        // handed over, with the section facts its press writes.
        if let Some(section) = paint.row.extra.section() {
            return Some(section_header::section_header(paint, section));
        }
        // The `Seasons` look paints its leaves as the detailed episode row
        // (change `shows-hero-season-sections` design D6); every other row is
        // the table's.
        Some(match (paint.row.extra.look(), paint.row.role) {
            (WorkspaceLook::Seasons, GuiRowRole::Leaf) => episode_row::episode_row(paint),
            _ => workspace_row(paint),
        })
    }
}

/// One Workspace table's data (design D2, D6).
pub(super) struct WorkspaceSource {
    /// The body list's identity, the one the core minted for the Hero body.
    id: GuiListId,
    /// The rows the table paints, in paint order.
    rows: Arc<[ListRow<GuiRowKey, WorkspaceCells>]>,
    /// The row the core holds as the table's selection, from the body frame.
    selected: Option<GuiRowKey>,
    /// The mechanics the level turns on.
    caps: ListCaps,
    /// Where the table's acts go.
    sink: ListSink<GuiRowKey>,
    /// The one notice the table paints above its rows: the body's loading line
    /// while the frame carries one.
    notice: Option<GuiListNoticeFrame>,
    /// The keys of the rows that paint the striped fill: every second data
    /// row of the body, counted over the data rows alone.
    striped: HashSet<GuiRowKey>,
    /// The drag the table's rows arm (`gui-native-drag-and-drop` design D3).
    drag: Option<DragSourceSpec>,
}

impl WorkspaceSource {
    /// The source of one table: its body frame's rows, its stripes, its one
    /// notice, where its acts go, and the drag its rows arm. The stripes follow
    /// the rows' paint order, counted over the data rows alone — a heading
    /// shifts no row's parity.
    #[must_use]
    pub(super) fn new(
        frame: &GuiListFrame,
        rows: Arc<[ListRow<GuiRowKey, WorkspaceCells>]>,
        sink: ListSink<GuiRowKey>,
        drag: Option<DragSourceSpec>,
    ) -> Self {
        let mut striped = HashSet::new();
        let mut ordinal = 0usize;
        for row in frame.rows.iter() {
            if matches!(
                row.role,
                GuiRowRole::Root | GuiRowRole::Branch | GuiRowRole::Leaf
            ) {
                if !ordinal.is_multiple_of(2) {
                    striped.insert(row.key.clone());
                }
                ordinal += 1;
            }
        }
        Self {
            id: frame.id.clone(),
            rows,
            selected: frame.selected.clone(),
            caps: ListCaps::new(WORKSPACE_CAPS),
            sink,
            notice: frame.notice.clone(),
            striped,
            drag,
        }
    }
}

impl private::Sealed for WorkspaceSource {}

impl ListSource for WorkspaceSource {
    type Key = GuiRowKey;
    type Extra = WorkspaceCells;

    fn id(&self) -> &GuiListId {
        &self.id
    }

    fn rows(&self) -> &[ListRow<GuiRowKey, WorkspaceCells>] {
        &self.rows
    }

    fn caps(&self) -> ListCaps {
        self.caps
    }

    fn sink(&self) -> ListSink<GuiRowKey> {
        self.sink.clone()
    }

    fn row_state(&self, row: &ListRow<GuiRowKey, WorkspaceCells>) -> RowState {
        RowState {
            fill: if self.striped.contains(&row.key) {
                RowFill::Striped
            } else {
                RowFill::Rest
            },
            cursor: false,
            open: None,
            carried: false,
            drop_target: false,
        }
    }

    fn notice(&self) -> Option<&GuiListNoticeFrame> {
        self.notice.as_ref()
    }

    /// No Workspace row paints artwork, so the report names no row.
    fn reports_row(&self, _row: &ListRow<GuiRowKey, WorkspaceCells>) -> bool {
        false
    }

    fn pick(&self) -> Option<&GuiRowKey> {
        self.selected.as_ref()
    }

    fn drag_source(&self) -> Option<DragSourceSpec> {
        self.drag.clone()
    }
}
