//! The composite's row menu (design D8, D15): the right-click item menu's
//! entries as the MENU base's data. The core builds a frame's entries; the
//! composite paints them and names the entry a press picked.

use crate::bridge::frame::library::GuiMenuEntryFrame;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuTone};

/// The index View Detail reports. The core's entries report their own
/// shared-builder index, which is far below it, so a press names View Detail
/// and no core entry.
pub(super) const VIEW_DETAIL_INDEX: usize = usize::MAX;

/// The View Detail entry (user request 2026-11-20): the window paints it first
/// in the row menu while the Hero would be an overlay, because right-clicking
/// it is the only way the Narrow Hero opens.
pub(super) fn view_detail_entry() -> MenuEntry {
    MenuEntry {
        label: "View Detail".to_owned(),
        index: Some(VIEW_DETAIL_INDEX),
        ..MenuEntry::default()
    }
}

/// The right-click menu's entries in the row menu's entry shape: the entry's
/// own `index` — the core's shared-builder order — rides in the frame the
/// conversion keeps, so the menu paints and reports it and a press names the
/// entry it painted. A destructive entry paints the canvas's destructive tone
/// under a divider (change `filesystem-item-rename-delete`, task 4.1).
pub(super) fn row_menu_entries(entries: &[GuiMenuEntryFrame]) -> Vec<MenuEntry> {
    entries
        .iter()
        .map(|entry| MenuEntry {
            label: entry.label.clone(),
            shortcut: entry.key_hint.clone(),
            index: Some(entry.index),
            tone: if entry.destructive {
                MenuTone::Destructive
            } else {
                MenuTone::Normal
            },
            ..MenuEntry::default()
        })
        .collect()
}
