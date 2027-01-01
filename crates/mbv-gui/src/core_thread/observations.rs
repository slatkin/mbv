//! The accessors a core-thread test reads and writes: the wait mode, the App
//! seams, the section audit, the seeded landings, and the projections a test
//! asserts on. Production never calls them.

use super::CoreThread;
use crate::sections::marks_for_origin;
use mbv_client_core::{App, EventOrigin};
use std::time::Duration;

impl CoreThread {
    /// The App, for a test that changes it and then steps with no event. The
    /// call sets a flag that makes the next step run `collect()`: a change that
    /// no event carries reaches the window only through a collect. Production
    /// code uses `self.core.app_mut()`, which sets no flag.
    #[doc(hidden)]
    pub fn app_mut(&mut self) -> &mut App {
        self.collect_forced = true;
        self.core.app_mut()
    }

    /// The App, read-only. Unlike [`Self::app_mut`], it sets no flag.
    #[doc(hidden)]
    #[must_use]
    pub fn app(&self) -> &App {
        self.core.app()
    }

    /// Make a step never wait (design D4): the step reads the events the
    /// mailbox already holds and runs at once. A test sets it on its core;
    /// production never does.
    #[doc(hidden)]
    pub fn set_nonblocking_wait_for_test(&mut self, on: bool) {
        self.nonblocking_wait = on;
    }

    /// Turn the section audit on or off (design D3): with it on, every collect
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

    /// Mark the sections a catalog landing marks (design D6), for a test whose
    /// seed lands the catalog between steps. The step's `StartupWorkers` origin
    /// marks every gated section, and this call marks the same rows. Production
    /// never calls it.
    pub fn mark_startup_landing_for_test(&mut self) {
        self.land_origin_for_test(EventOrigin::StartupWorkers);
    }

    /// Mark the sections a library completion marks (design D6), for a test
    /// whose seed stands in for completions the worker phase applies. The step's
    /// `Library` origin marks these rows, and this call marks the same rows.
    /// Production never calls it.
    pub fn mark_library_landing_for_test(&mut self) {
        self.land_origin_for_test(EventOrigin::Library);
    }

    /// Mark one origin's sections and arm the next collect. A landed origin
    /// does both in production, and a test's seed has no event to land.
    fn land_origin_for_test(&mut self, origin: EventOrigin) {
        for section in marks_for_origin(origin) {
            self.ledger.mark(*section);
        }
        self.collect_forced = true;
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

    /// Whether a playback-target refresh is waiting for a step that has an
    /// Emby client, for a test whose stub holds none.
    #[doc(hidden)]
    #[must_use]
    pub fn playback_target_refresh_requested_for_test(&self) -> bool {
        self.core.app().playback_target_refresh_pending()
    }
}
