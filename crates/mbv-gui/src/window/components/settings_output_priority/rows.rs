//! The Output priority card's rows (`output-priority` design D8): the ranked
//! devices in rank order, the "Not ranked" heading, then the devices no saved
//! entry ranks — and the key each device row is named by, so a press and a drop
//! address the device and never a position.
//!
//! One table serves the paint and the drop's positions: a row is a ranked row, a
//! row no saved entry ranks, or the heading between the two groups (design D8's
//! *two regions*). The heading's own edges are the end of the ranked group and the
//! start of the not-ranked one.

use mbv_ui_model::output_priority::{OutputDeviceId, OutputPriorityCard, OutputPriorityRow};

use crate::bridge::frame::list::GuiRowKey;
use crate::window::components::settings_row::{
    SettingsCardBlock, SettingsCardData, SettingsInk, SettingsRowData, SettingsRowSlot,
    SettingsRowText,
};
use crate::window::settings::entries::entry_id;

/// The card's title, the ranked group's heading.
pub(super) const CARD_TITLE: &str = "Output priority";

/// The second group's heading.
const NOT_RANKED: &str = "Not ranked";

/// The status text a device that the local Owner reports off carries.
const OFF: &str = "off";

/// The heading row's key. No device key can collide with it: every device key is
/// an entry id, and no entry id is bare.
const HEADING: &str = "not-ranked";

/// One row of the card, in paint order (`output-priority` design D8): a row of
/// the ranked group with the number it paints, the heading, or a row that no
/// saved entry ranks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum CardRow {
    /// A row of the card's ranked group.
    Ranked {
        /// The rank number the row paints.
        rank: usize,
        row: OutputPriorityRow,
    },
    /// The heading that separates the card's two groups.
    Heading,
    /// A row of the card's not-ranked group.
    NotRanked(OutputPriorityRow),
}

impl CardRow {
    /// The device this row acts on, `None` on the heading.
    #[must_use]
    pub(super) fn device(&self) -> Option<&OutputDeviceId> {
        match self {
            Self::Ranked { row, .. } | Self::NotRanked(row) => Some(&row.device),
            Self::Heading => None,
        }
    }

    /// Whether the row belongs to the ranked group.
    #[must_use]
    pub(super) fn ranked(&self) -> bool {
        matches!(self, Self::Ranked { .. })
    }

    /// The name the row paints: the rank number and the name on a ranked row,
    /// the saved name on a row no entry ranks, and the heading's own text.
    #[must_use]
    pub(super) fn label(&self) -> String {
        match self {
            Self::Ranked { rank, row } => format!("{rank}. {}", row.name),
            Self::NotRanked(row) => row.name.clone(),
            Self::Heading => NOT_RANKED.to_owned(),
        }
    }

    /// Whether this machine reports the row's device present: `Some(false)` while
    /// the newest state omits it, and `None` while no state arrived or the row is
    /// the heading.
    #[must_use]
    fn present(&self) -> Option<bool> {
        match self {
            Self::Ranked { row, .. } | Self::NotRanked(row) => row.present,
            Self::Heading => None,
        }
    }

    /// The key a press and a drop name this row by.
    #[must_use]
    pub(super) fn key(&self) -> GuiRowKey {
        self.device()
            .map_or_else(|| GuiRowKey::new(HEADING), row_key)
    }
}

/// The card's rows, in paint order (design D8): the ranked rows with their rank
/// numbers, the "Not ranked" heading, then the rows no saved entry ranks.
#[must_use]
pub(super) fn card_rows(card: &OutputPriorityCard) -> Vec<CardRow> {
    let mut rows: Vec<CardRow> = card
        .ranked
        .iter()
        .enumerate()
        .map(|(index, row)| CardRow::Ranked {
            rank: index + 1,
            row: row.clone(),
        })
        .collect();
    rows.push(CardRow::Heading);
    rows.extend(card.not_ranked.iter().cloned().map(CardRow::NotRanked));
    rows
}

/// The key a device row is named by, and the identity the act sends back: the
/// entry id grammar's name for the device — the `BlueZ` address of a Bluetooth
/// device, else the sink's `node.name` — so the row the cursor rests on and the
/// row a press names are one string.
#[must_use]
pub(super) fn row_key(device: &OutputDeviceId) -> GuiRowKey {
    GuiRowKey::new(entry_id::output_priority_row(device))
}

/// The card's data over a body of `blocks`, in the canvas's row-list look.
#[must_use]
pub(super) fn card_data(blocks: Vec<SettingsCardBlock>) -> SettingsCardData {
    SettingsCardData {
        title: Some(CARD_TITLE.to_owned()),
        rows: true,
        body: blocks,
        ..SettingsCardData::default()
    }
}

/// One row's paint, its divider painted unless it is the card's last row: the
/// rank number or the name it carries, the "off" status text while the local
/// Owner reports it absent, and the cursor fill while the content cursor rests
/// on it.
#[must_use]
pub(super) fn row_data(row: &CardRow, divider: bool, cursor: bool) -> SettingsRowData {
    let mut data = SettingsRowData::new(row.label())
        .divider(divider)
        .cursor(cursor);
    if row.present() == Some(false) {
        data = data.slot(SettingsRowSlot::Text(SettingsRowText::new(
            OFF,
            SettingsInk::Muted,
        )));
    }
    if row.device().is_none() {
        data = data.ink(SettingsInk::Muted);
    }
    data
}
