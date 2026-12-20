//! The Output priority card's rows (`output-priority` design D8): the ranked
//! devices in rank order, the "Not ranked" heading, then the devices no saved
//! entry ranks — and the key each device row is named by, so a press and a drop
//! address the device and never a position.
//!
//! One table serves the paint and the drop's positions: a row is a device row or
//! the heading, which separates the card's two groups (design D8's *two
//! regions*). The heading's own edges are the end of the ranked group and the
//! start of the not-ranked one.

use mbv_ui_model::output_priority::{OutputDeviceId, OutputPriorityCard};

use crate::bridge::frame::list::GuiRowKey;
use crate::window::components::settings_row::{
    SettingsCardBlock, SettingsCardData, SettingsInk, SettingsRowData, SettingsRowSlot,
    SettingsRowText,
};

/// The card's title, the ranked group's heading.
pub(super) const CARD_TITLE: &str = "Output priority";

/// The second group's heading.
const NOT_RANKED: &str = "Not ranked";

/// The status text a device that the local Owner reports off carries.
const OFF: &str = "off";

/// The key prefix a sink row names its device with: the sink's `node.name`
/// follows it.
const SINK: &str = "sink:";

/// The key prefix a Bluetooth row names its device with: the `BlueZ` address
/// follows it.
const BLUETOOTH: &str = "bluetooth:";

/// The heading row's key. No device key can collide with it: every device key
/// starts with a prefix.
const HEADING: &str = "not-ranked";

/// One row of the card, in paint order (`output-priority` design D8): the key a
/// press and a drop name it by, the device it acts on, the name it paints, and
/// the group it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CardRow {
    /// The row's key: the device's identity, or the heading's own key.
    pub(super) key: GuiRowKey,
    /// The device this row acts on, `None` on the heading.
    pub(super) device: Option<OutputDeviceId>,
    /// The name the row paints.
    pub(super) label: String,
    /// Whether this machine reports the device present: `Some(false)` while the
    /// newest state omits it, and `None` while no state arrived or the row is
    /// the heading.
    pub(super) present: Option<bool>,
    /// Whether the row belongs to the ranked group.
    pub(super) ranked: bool,
}

/// The card's rows, in paint order (design D8): the ranked rows with their rank
/// numbers, the "Not ranked" heading, then the rows no saved entry ranks.
#[must_use]
pub(super) fn card_rows(card: &OutputPriorityCard) -> Vec<CardRow> {
    let mut rows: Vec<CardRow> = card
        .ranked
        .iter()
        .enumerate()
        .map(|(index, row)| CardRow {
            key: row_key(&row.device),
            device: Some(row.device.clone()),
            label: format!("{}. {}", index + 1, row.name),
            present: row.present,
            ranked: true,
        })
        .collect();
    rows.push(CardRow {
        key: GuiRowKey::new(HEADING),
        device: None,
        label: NOT_RANKED.to_owned(),
        present: None,
        ranked: false,
    });
    rows.extend(card.not_ranked.iter().map(|row| CardRow {
        key: row_key(&row.device),
        device: Some(row.device.clone()),
        label: row.name.clone(),
        present: row.present,
        ranked: false,
    }));
    rows
}

/// The key a device row is named by, and the identity the act sends back: the
/// `BlueZ` address of a Bluetooth device, else the sink's `node.name`.
#[must_use]
pub(super) fn row_key(device: &OutputDeviceId) -> GuiRowKey {
    match device {
        OutputDeviceId::Bluetooth(address) => GuiRowKey::new(format!("{BLUETOOTH}{address}")),
        OutputDeviceId::Sink(name) => GuiRowKey::new(format!("{SINK}{name}")),
    }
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
/// rank number or the name it carries, and the "off" status text while the local
/// Owner reports it absent.
#[must_use]
pub(super) fn row_data(row: &CardRow, divider: bool) -> SettingsRowData {
    let mut data = SettingsRowData::new(row.label.clone()).divider(divider);
    if row.present == Some(false) {
        data = data.slot(SettingsRowSlot::Text(SettingsRowText::new(
            OFF,
            SettingsInk::Muted,
        )));
    }
    if row.device.is_none() {
        data = data.ink(SettingsInk::Muted);
    }
    data
}
