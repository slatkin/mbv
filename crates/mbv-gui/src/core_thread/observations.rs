//! The accessors a core-thread test reads and writes: the pinned cadence, the
//! section audit, the seeded landings, and the projections a test asserts on.
//! Production never calls them.

use super::CoreThread;
use std::time::Duration;

impl CoreThread {
    /// Adopt the wait cadence a test pins; production keeps
    /// `CLIENT_IDLE_CADENCE`. A zeroed cadence makes a step's wait
    /// non-blocking.
    pub fn set_idle_cadence_for_test(&mut self, cadence: Duration) {
        self.idle_cadence = cadence;
    }

    /// Turn the section audit on or off (design D3): with it on, every tick
    /// builds each clean gated section and panics when the build differs from
    /// the last built value, which names a missed mark. The core-thread tests
    /// run with it on; production never turns it on.
    pub fn set_section_audit_for_test(&mut self, on: bool) {
        self.ledger.set_audit_for_test(on);
    }

    /// Move the playhead anchor's send instant back by `by` (design D5's
    /// drift rule), so a core-thread test's next collect predicts from an
    /// older anchor with no real wait. Production never calls it.
    pub fn backdate_playhead_anchor_for_test(&mut self, by: Duration) {
        self.ledger.backdate_playhead_anchor_for_test(by);
    }

    /// Mark the sections a catalog landing marks (design D3 rule 2), for a test
    /// whose seed lands the catalog between ticks. The startup drain marks every
    /// gated section when it lands a catalog (`DrainHook::DrainStartupWorkers`), and
    /// this call marks the same rows. Production never calls it.
    pub fn mark_startup_landing_for_test(&mut self) {
        self.mark_hook(crate::sections::DrainHook::DrainStartupWorkers);
    }

    /// Mark the sections a library completion marks (design D3 rule 2), for a
    /// test whose seed stands in for completions the library drain applies. The
    /// drain marks these rows when it reports a completion
    /// (`DrainHook::DrainLibEvents`), and this call marks the same rows. Production
    /// never calls it.
    pub fn mark_library_landing_for_test(&mut self) {
        self.mark_hook(crate::sections::DrainHook::DrainLibEvents);
    }

    /// The Settings screen's open section, for a Client's test that asserts a
    /// key opened, closed, or switched it (`add-gui-settings-screen` rows
    /// 3.2, 3.3). The settings section carries it to the window; this is the
    /// read a Client's test has.
    #[doc(hidden)]
    #[must_use]
    pub fn gui_panel_toggles_for_test(&self) -> crate::gui_core::PanelTogglesProjection {
        self.core.panel_toggles_projection()
    }

    #[must_use]
    pub fn gui_settings_section_for_test(&self) -> Option<crate::gui_core::GuiSettingsSection> {
        self.core.gui_settings().map(|state| state.section)
    }

    /// One Library flat list's active sort, for a Client's test that asserts
    /// the sort a command or a launch restore left the destination in.
    #[doc(hidden)]
    #[must_use]
    pub fn gui_list_sort_for_test(
        &self,
        target: crate::gui_core::GuiSortTarget,
    ) -> crate::gui_core::GuiListSort {
        self.core.gui_list_sort(target)
    }

    /// The Library panel's destination tabs, for a Client's test that asserts
    /// which destinations a launch or a catalog change presented and which
    /// one is current.
    #[doc(hidden)]
    #[must_use]
    pub fn gui_library_tabs_for_test(&self) -> crate::gui_core::GuiLibraryTabs {
        self.core.gui_library_tabs()
    }

    /// The active destination's kind, for a Client's test that asserts the
    /// destination a command or a drain opened.
    #[doc(hidden)]
    #[must_use]
    pub fn gui_active_destination_for_test(&self) -> Option<crate::gui_core::GuiDestinationKind> {
        self.core.gui_active_destination()
    }

    /// Whether the Playlists screen is open, for a Client's test that asserts
    /// a key or a drained request opened or closed it.
    #[doc(hidden)]
    #[must_use]
    pub fn gui_playlists_open_for_test(&self) -> bool {
        self.core.gui_playlists_open_for_test()
    }

    /// The Feeds section's content the GUI's core projects: the secrets-free
    /// subscription list and the add's progress, for a test that asserts what
    /// a command or a drained result left behind.
    #[doc(hidden)]
    #[must_use]
    pub fn gui_settings_feeds_for_test(&self) -> crate::gui_core::GuiSettingsFeedsProjection {
        self.core.gui_settings_feeds()
    }

    /// Whether a playback-target refresh is waiting for a tick that has an
    /// Emby client, for a test whose stub holds none.
    #[doc(hidden)]
    #[must_use]
    pub fn playback_target_refresh_requested_for_test(&self) -> bool {
        self.core.app().playback_target_refresh_pending()
    }
}
