//! The Filesystem page's projections (change `add-filesystem-service`, task
//! 7.5, design D2, D3): the Service's state label, its `[services]` flag, the
//! added folders with their readable facts, and the Library layout in force.
//! The page carries no connection form and no credential, so nothing here is
//! secret.

use crate::gui_core::GuiCore;

/// One added Filesystem folder, as the Settings page paints it: the path the
/// configuration saved, and whether that folder's own read found it readable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsFolderProjection {
    pub path: String,
    pub readable: bool,
}

/// The Filesystem page's content: the Service's state label, its enabled flag,
/// the folder list, and the Library layout in force.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsFilesystemProjection {
    /// The Service's state label, as the TUI paints a Service's.
    pub state: &'static str,
    /// Whether the Service is enabled in `[services]`.
    pub enabled: bool,
    /// The added folders, in the order the list holds them.
    pub folders: Vec<GuiSettingsFolderProjection>,
    /// The Library layout `[filesystem.music]` names, in the form value
    /// grammar the page's pick paints.
    pub layout: &'static str,
    /// Optional library name override from `[filesystem] name`.
    pub name: Option<String>,
}

impl GuiCore {
    /// The Filesystem page's content: the Service's state label, its
    /// `[services]` flag, the added folders with their readable facts, the
    /// optional library name override, and the Library layout in force.
    #[must_use]
    pub fn gui_settings_filesystem(&self) -> GuiSettingsFilesystemProjection {
        GuiSettingsFilesystemProjection {
            state: self.app.filesystem_service_state().label(),
            enabled: self.app.service_enabled(mbv_config::Service::Filesystem),
            folders: self
                .app
                .filesystem_folders()
                .into_iter()
                .map(|folder| GuiSettingsFolderProjection {
                    path: folder.path.display().to_string(),
                    readable: folder.readable,
                })
                .collect(),
            layout: self.app.filesystem_music_layout(),
            name: self.app.filesystem_name(),
        }
    }
}
