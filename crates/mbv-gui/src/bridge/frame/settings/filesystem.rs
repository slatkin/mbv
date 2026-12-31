//! The Filesystem page's folder list (change `add-filesystem-service`, task
//! 7.5, design D3): one row per added folder, with that folder's own read's
//! answer. The page carries no credential and no connection form, so nothing
//! here is secret.

/// One added Filesystem folder, as the page paints it: the path the
/// configuration saved, and whether mbv can read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSettingsFolder {
    /// The folder's path, as the configuration holds it.
    pub path: String,
    /// Whether that folder's own read found it readable.
    pub readable: bool,
}

impl GuiSettingsFolder {
    /// The state text the folder's row carries at its trailing edge.
    #[must_use]
    pub fn state_label(&self) -> &'static str {
        if self.readable {
            "Readable"
        } else {
            "Unreadable"
        }
    }
}

impl From<&crate::gui_core::GuiSettingsFolderProjection> for GuiSettingsFolder {
    fn from(folder: &crate::gui_core::GuiSettingsFolderProjection) -> Self {
        Self {
            path: folder.path.clone(),
            readable: folder.readable,
        }
    }
}
