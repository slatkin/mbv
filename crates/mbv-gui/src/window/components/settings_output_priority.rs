//! The Output priority card (`output-priority` design D8; the spec's *The
//! Playback section edits the Output priority* and *A row shows the device's
//! current name*): the ranked devices in rank order with their numbers, then
//! the devices that can be ranked but are not.
//!
//! The card takes its rows as data. Every row's name paints through the row
//! base's `Truncate`, so a long name ends in the shared ellipsis, and a device
//! the local Owner reports off carries the short "off" status text. A device
//! the newest state does not name (`present` is `None`) shows neither status,
//! as `OutputPriorityRow` records. The card shows no key hint: its keys are
//! window-local and not rebindable (`output-priority` row 9.4).

use mbv_ui_model::output_priority::{OutputPriorityCard, OutputPriorityRow};

use crate::window::components::settings_row::{
    SettingsCardBlock, SettingsCardData, SettingsInk, SettingsRowData, SettingsRowSlot,
    SettingsRowText,
};
use crate::window::components::settings_screen::SettingsPageItem;

/// The card's key in its page's item list.
const CARD_KEY: &str = "outputPriority";

/// The card's title, the ranked group's heading.
const CARD_TITLE: &str = "Output priority";

/// The second group's heading.
const NOT_RANKED: &str = "Not ranked";

/// The status text a device that the local Owner reports off carries.
const OFF: &str = "off";

/// The one Output priority card, painted after the Playback section's other
/// cards.
pub(crate) fn item(priority: &OutputPriorityCard) -> SettingsPageItem {
    SettingsPageItem::card(
        CARD_KEY,
        SettingsCardData {
            title: Some(CARD_TITLE.to_owned()),
            rows: true,
            body: body(priority),
            ..SettingsCardData::default()
        },
    )
}

/// The card's body, in paint order: the ranked rows with their rank numbers,
/// the "Not ranked" heading, then the rows no saved entry ranks.
fn body(priority: &OutputPriorityCard) -> Vec<SettingsCardBlock> {
    let mut rows: Vec<SettingsRowData> = priority
        .ranked
        .iter()
        .enumerate()
        .map(|(index, row)| row_data(format!("{}. {}", index + 1, row.name), row))
        .collect();
    rows.push(SettingsRowData::new(NOT_RANKED).ink(SettingsInk::Muted));
    rows.extend(
        priority
            .not_ranked
            .iter()
            .map(|row| row_data(row.name.clone(), row)),
    );
    let last = rows.len().saturating_sub(1);
    rows.into_iter()
        .enumerate()
        .map(|(index, row)| SettingsCardBlock::Row(row.divider(index < last)))
        .collect()
}

/// One device row: its `label` and, while the device is off, its status text.
fn row_data(label: String, row: &OutputPriorityRow) -> SettingsRowData {
    let data = SettingsRowData::new(label);
    match row.present {
        Some(false) => data.slot(SettingsRowSlot::Text(SettingsRowText::new(
            OFF,
            SettingsInk::Muted,
        ))),
        Some(true) | None => data,
    }
}
