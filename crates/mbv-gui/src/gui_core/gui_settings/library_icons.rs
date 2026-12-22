//! The Library section's libraries with their icons (`add-miniview-navigation-rail`
//! design D6, row 5.4): one entry per presented library that carries a config
//! key, and the `setLibraryIcon` arm that saves a choice. An aggregate
//! destination is one entry, under its own destination identity; Home and Feeds
//! mint no key and Queue and Playlists are no destinations, so none of them is
//! listed.

use crate::gui_core::GuiCore;
use crate::gui_core::gui_library::{GuiLibraryIcon, library_icon_key};

/// One library the Library section lists with its icon (design D6): `library`
/// is the `<service>:<library id>` key the `setLibraryIcon` command names,
/// `label` the library's name as its tab paints it, `icon` the icon the library
/// currently shows, and `saved` whether an override this build knows is saved
/// for it — `false` marks Automatic as the library's current choice, including
/// when the saved text names no icon this build knows (design D6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiSettingsLibraryIconProjection {
    pub library: String,
    pub label: String,
    pub icon: GuiLibraryIcon,
    pub saved: bool,
}

impl GuiCore {
    /// The libraries the Library section lists with their icons (design D6, the
    /// spec's *Library icons are edited in the Library section*): the presented
    /// destinations that carry a config key, in catalog order. The tabs are
    /// that set and the label is the tab's own, so the card and the top bar
    /// cannot disagree about which libraries exist or what they are called. An
    /// aggregate destination presents as one library under its own identity, so
    /// it is one entry.
    #[must_use]
    pub fn gui_settings_library_icons(&self) -> Vec<GuiSettingsLibraryIconProjection> {
        self.gui_library_tabs()
            .tabs
            .into_iter()
            .filter_map(|tab| {
                let library = library_icon_key(&tab.identity)?;
                Some(GuiSettingsLibraryIconProjection {
                    saved: self.saved_library_icon(&library).is_some(),
                    library,
                    label: tab.label,
                    icon: tab.icon,
                })
            })
            .collect()
    }

    /// Row 5.4's `setLibraryIcon` arm (design D6): save `library`'s icon choice
    /// through the shared `App::set_library_icon`, `None` for Automatic. The
    /// library must be one the section lists, so a command built from a stale
    /// frame changes nothing.
    pub(super) fn apply_gui_settings_library_icon(
        &mut self,
        library: &str,
        icon: Option<GuiLibraryIcon>,
    ) {
        if !self.lists_library(library) {
            Self::log_ignored_gui_settings_command(
                "setLibraryIcon",
                format_args!("`{library}` is not a listed library"),
            );
            return;
        }
        self.app
            .set_library_icon(library, icon.map(GuiLibraryIcon::key));
    }

    /// Whether the Library section lists `library`.
    fn lists_library(&self, library: &str) -> bool {
        self.gui_settings_library_icons()
            .iter()
            .any(|entry| entry.library == library)
    }

    /// The override saved for `library` that this build knows: `None` when none
    /// is saved, and for saved text that names no icon, which acts as automatic
    /// (design D6).
    fn saved_library_icon(&self, library: &str) -> Option<GuiLibraryIcon> {
        let text = self
            .app()
            .with_config(|config| config.library_icons.get(library).cloned())?;
        GuiLibraryIcon::from_key(&text)
    }
}
