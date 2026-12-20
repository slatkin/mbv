//! The Output priority card (`output-priority` design D8; the spec's *The card
//! ranks, reorders, and removes devices by pointer and key*): the ranked devices
//! in rank order with their numbers, then the devices that can be ranked but are
//! not.
//!
//! The card takes its rows as data. Every row's name paints through the row
//! base's `Truncate`, so a long name ends in the shared ellipsis, and a device
//! the local Owner reports off carries the short "off" status text. A device
//! the newest state does not name (`present` is `None`) shows neither status,
//! as `OutputPriorityRow` records.
//!
//! A device row's press arms the window's one list drag ([`drag`]) over the two
//! groups as one drop target, so a drop among the ranked rows ranks or reorders,
//! and a drop past the "Not ranked" heading removes. The drop names the device,
//! never a position ([`drop`]). While that drag hovers a position that changes the
//! ranking, the card paints the Queue's own insertion line over its rows
//! (`output-priority` design D8), in the card's frame, so the pane's scroll does
//! not move it. The card shows no key hint: its keys are window-local and not
//! rebindable (`output-priority` row 9.4).

mod drag;
mod drop;
mod rows;

#[cfg(test)]
mod tests;

use std::rc::Rc;

use dioxus_native::prelude::*;
use mbv_ui_model::output_priority::OutputPriorityCard;

use crate::window::components::settings_output_priority::drag::CardDrag;
use crate::window::components::settings_output_priority::rows::{
    CardRow, card_data, card_rows, row_data,
};
use crate::window::components::settings_row::{SettingsCard, SettingsCardBlock};
use crate::window::components::settings_screen::SettingsPageItem;

/// The card's key in its page's item list.
const CARD_KEY: &str = "outputPriority";

/// The card's item, after the Playback section's other cards (row 9.2): the
/// card's data and its own key, painted through its own component because its
/// rows arm the window's drag (`output-priority` design D8). `cursor_id` is the
/// entry id the content cursor rests on, which the card paints on its own row.
#[must_use]
pub(crate) fn item(card: &OutputPriorityCard, cursor_id: Option<&str>) -> SettingsPageItem {
    SettingsPageItem::output_priority(CARD_KEY, card.clone(), cursor_id)
}

/// The one Output priority card: the rows the section's frame carries, with the
/// press each device row starts its drag with and the cursor fill on the row the
/// content cursor rests on (design D8).
#[component]
pub(crate) fn OutputPriorityCardView(card: OutputPriorityCard, cursor: Option<String>) -> Element {
    let rows: Rc<[CardRow]> = Rc::from(card_rows(&card));
    let drag = CardDrag::use_drag(&rows);
    let mut frame = drag.frame();
    let line = drag.insertion_style();
    let last = rows.len().saturating_sub(1);
    let body = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let data = row_data(
                row,
                index < last,
                cursor.as_deref() == Some(row.key().as_str()),
            );
            let data = match drag.press(&rows, index) {
                Some(press) => data.onpress(press),
                None => data,
            };
            SettingsCardBlock::Row(data)
        })
        .collect();
    rsx! {
        div {
            class: "relative flex flex-col",
            onmounted: move |event: Event<MountedData>| frame.set(Some(event)),
            SettingsCard { data: card_data(body) }
            if let Some(style) = line {
                div {
                    style: style,
                    "data-list-insertion": "",
                }
            }
        }
    }
}
