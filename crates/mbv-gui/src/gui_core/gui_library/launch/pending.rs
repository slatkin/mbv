//! Whether a saved destination's Service catalog can still land
//! (add-gui-library-panel design D9): the restore then retries instead of
//! reading the saved identity as gone.
//!
//! Each Service owns its own pending mark. Emby publishes its libraries when
//! its startup attempt completes, Audiobookshelf publishes them when its
//! catalog fetch answers, Subsonic publishes its folders when its startup
//! lists them, and Filesystem publishes its readable folders when its folder
//! read completes (without ever reporting the Service as Connecting).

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
            // Filesystem is never Connecting, so the restore waits on the
            // in-flight folder read instead of the Service state (PR 1174
            // review).
            ServiceKind::Filesystem => self.app.filesystem_folder_read_pending(),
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
