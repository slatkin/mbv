//! Whether a saved destination's Service catalog can still land
//! (add-gui-library-panel design D9): the restore then retries instead of
//! reading the saved identity as gone.
//!
//! Each Service owns its own pending mark. Emby publishes its libraries when
//! its startup attempt completes, Audiobookshelf publishes them when its
//! catalog fetch answers, and Subsonic publishes its folders when its startup
//! lists them. A Filesystem folder is read from disk, so nothing about it is
//! pending.

use mbv_core::service_runtime::ServiceState;
use mbv_queue::ServiceKind;

use super::GuiCore;

impl GuiCore {
    /// Whether the Service `kind`'s catalog can still land.
    pub(super) fn launch_catalog_pending(&self, kind: ServiceKind) -> bool {
        match kind {
            ServiceKind::Emby => self.app.emby_service_state() == ServiceState::Connecting,
            ServiceKind::Audiobookshelf => self.gui_abs_catalog_pending(),
            ServiceKind::Subsonic => self.app.subsonic_service_state() == ServiceState::Connecting,
            // A Filesystem destination's folders are read from disk, so no
            // catalog lands for a restore to wait on (`add-filesystem-service`
            // task 8.1 teaches the restore its identity).
            ServiceKind::Filesystem => false,
        }
    }

    /// Whether the Audiobookshelf catalog can still land (row 9.1): the
    /// startup is still running, or its catalog fetch is still in flight —
    /// either way the libraries list is not final, and a saved Audiobookshelf
    /// destination's resolution must wait for it.
    fn gui_abs_catalog_pending(&self) -> bool {
        self.app.audiobookshelf_service_state() == ServiceState::Connecting
            || self.app.audiobookshelf_catalog_fetching()
    }
}
