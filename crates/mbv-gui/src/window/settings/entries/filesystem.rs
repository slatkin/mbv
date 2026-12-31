//! The Filesystem page's content entries (change `add-filesystem-service`, task
//! 7.5): the flat list the content cursor walks, in paint order. A disabled
//! Service's page paints its folder list and Library layout read-only and
//! offers no Add, no Remove, and no pick (change `per-source-settings-pages`,
//! design D8), so only its Enable toggle remains.

use crate::bridge::frame::settings::filesystem::GuiSettingsFolder;
use crate::bridge::frame::settings::services::GuiServiceEntry;

use super::{SettingsEntry, entry_id, service_page_entries};

/// The Filesystem page's entries: its Enable row, its Add action, one Remove per
/// added folder, and its Library layout pick.
pub(super) fn filesystem_entries(
    folders: &[GuiSettingsFolder],
    enabled: bool,
) -> Vec<SettingsEntry> {
    if !enabled {
        return service_page_entries(GuiServiceEntry::Filesystem, false, Vec::new());
    }
    let rest = std::iter::once(SettingsEntry::FilesystemFolderAdd {
        id: entry_id::filesystem_add(),
    })
    .chain(
        folders
            .iter()
            .map(|folder| SettingsEntry::FilesystemFolderRemove {
                id: entry_id::filesystem_remove(&folder.path),
                path: folder.path.clone(),
            }),
    )
    .chain(std::iter::once(SettingsEntry::FilesystemLayout {
        id: entry_id::filesystem_layout(),
    }))
    .collect();
    service_page_entries(GuiServiceEntry::Filesystem, true, rest)
}
