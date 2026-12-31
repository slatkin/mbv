//! The Filesystem Library layout write (change `add-filesystem-service`, task
//! 7.5, design D2): the Settings page's layout pick writes `[filesystem.music]`
//! levels at once, because that page carries no connection form and so no Save
//! to carry the pick.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::forms::levels_for_layout;
use mbv_config::Service;

impl App {
    /// Write the Library layout a pick chose to `[filesystem.music]` levels
    /// (change `add-filesystem-service`, design D2, D3). A failed write keeps
    /// the layout in force and reports it in a toast, as the Emby and Subsonic
    /// layout writes do. A disabled Filesystem Service accepts no layout edit
    /// (spec `service-enablement` *The enabled flag gates the Service page's
    /// settings*), so its pick writes nothing.
    ///
    /// A pick that names another layout drops the Music state that describes
    /// the one it replaces ([`Self::clear_filesystem_listings`]), as the Subsonic
    /// layout write does: the rows of one folder shape are not the rows of the
    /// other, and a level fill of the old shape must not stay `Loading`.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn commit_filesystem_layout(&mut self, layout: &str) {
        if !self.service_enabled(Service::Filesystem) {
            return;
        }
        let levels = levels_for_layout(layout);
        let (previous, snapshot) = {
            let mut config = self.config.lock().unwrap();
            let previous = std::mem::replace(&mut config.filesystem.music.levels, levels);
            (previous, config.clone())
        };
        if let Err(error) = mbv_config::save_config_settings(&snapshot) {
            self.config.lock().unwrap().filesystem.music.levels = previous;
            self.flash(
                format!("Could not save the Filesystem library layout: {error}"),
                ToastSeverity::Warning,
            );
            return;
        }
        if previous != snapshot.filesystem.music.levels {
            self.clear_filesystem_listings();
        }
    }

    /// Write the optional library name override to `[filesystem] name`. Blank
    /// or whitespace-only text clears the override so the destination falls
    /// back to the folder name (single folder) or `aggregate_name` (`Files`).
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn commit_filesystem_name(&mut self, name: &str) {
        if !self.service_enabled(Service::Filesystem) {
            return;
        }
        let trimmed = name.trim();
        let next = (!trimmed.is_empty()).then(|| trimmed.to_owned());
        let (previous, snapshot) = {
            let mut config = self.config.lock().unwrap();
            let previous = std::mem::replace(&mut config.filesystem.name, next);
            (previous, config.clone())
        };
        if let Err(error) = mbv_config::save_config_settings(&snapshot) {
            self.config.lock().unwrap().filesystem.name = previous;
            self.flash(
                format!("Could not save the Filesystem library name: {error}"),
                ToastSeverity::Warning,
            );
        }
    }
}
