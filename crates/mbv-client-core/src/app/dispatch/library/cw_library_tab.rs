use crate::app::{App, PanelFocus, TabSelection};
use mbv_emby_model::EmbyItem;
use mbv_queue::ServiceKind;

impl App {
    /// The only writer of a failed Emby state: records `state`.
    pub(in crate::app) fn fail_emby_service(
        &mut self,
        state: mbv_core::service_runtime::ServiceState,
    ) {
        self.emby_runtime.state = state;
    }

    /// The only writer of a failed Audiobookshelf state: records `state` for
    /// `generation`.
    pub(in crate::app) fn fail_audiobookshelf_service(
        &mut self,
        generation: mbv_core::service_runtime::SetupGeneration,
        state: mbv_core::service_runtime::ServiceState,
    ) {
        self.audiobookshelf_runtime.complete(generation, state);
    }

    /// Normalizes a selected Service library index that no longer exists.
    ///
    /// A `TabSelection::Library` of Emby with `index >= self.libs.len()`, of
    /// Audiobookshelf with `index >= self.audiobookshelf_libraries.len()`, or
    /// of Subsonic with `index >= self.subsonic_runtime.folders.len()`,
    /// selects Home and returns
    /// `true`: the caller must stop the triggering destination-specific
    /// operation (no further destination mutation). Any other tab is left
    /// unchanged and returns `false`. This owns asynchronous Service
    /// removal/replacement invalidation; downstream Service helpers may
    /// still bounds-check defensively, but never choose another destination.
    ///
    /// A Subsonic folder id is the server's own id, so a re-listed server can
    /// drop one: the folder it no longer lists restores Home
    /// (change `add-subsonic-service`, spec `subsonic-music-library`).
    pub fn normalize_stale_browse_destination(&mut self) -> bool {
        if let Some(index) = self.tab.library_index(ServiceKind::Emby)
            && index >= self.libs.len()
        {
            self.tab = TabSelection::Home;
            return true;
        }
        if let Some(index) = self.tab.library_index(ServiceKind::Audiobookshelf)
            && index >= self.audiobookshelf_libraries.len()
        {
            self.tab = TabSelection::Home;
            return true;
        }
        if let Some(index) = self.tab.library_index(ServiceKind::Subsonic)
            && index >= self.subsonic_runtime.folders.len()
        {
            self.tab = TabSelection::Home;
            return true;
        }
        // A Filesystem folder the user removed, or one that can no longer be
        // read, presents no tab, so the tab it held becomes Home (change
        // `add-filesystem-service`, design D4; spec `service-browse-dispatch`,
        // "The selected folder is removed").
        if let Some(index) = self.tab.library_index(ServiceKind::Filesystem)
            && index >= self.filesystem_music_folder_count()
        {
            self.tab = TabSelection::Home;
            return true;
        }
        // The OPDS Service answered Ready no longer (disabled, removed, or
        // unreachable), so the Books catalog presents nothing
        // (change `add-opds-ebook-reader`, design D4).
        if self.tab.is_opds_books() && !self.has_opds_books_tab() {
            self.tab = TabSelection::Home;
            return true;
        }
        false
    }

    /// Select and settle a tab.
    fn select_tab(&mut self, tab: TabSelection) {
        self.tab = tab;
        self.settle_tab_selection();
    }

    /// Move to left-panel tab `pos` and settle all state that follows from a
    /// tab change (panel focus, stale image dims, library activation).
    fn apply_tab_position(&mut self, pos: usize) {
        // Any tab change abandons the deferred cross-surface navigations (U2
        // correction): the user moved on, so a later drain must never yank
        // the tab to the navigated library. A landing's own switch happens
        // after it consumed its pending state, so it is unaffected.
        self.pending_navigate_tab_switch = None;
        self.pending_series_landing = None;
        self.pending_series_handoff = None;
        self.select_tab(TabSelection::from_position_with_counts(
            pos,
            &self.tab_sections(),
            self.tab_tail(),
        ));
    }

    /// Settle all state that follows from `self.tab` being set: stale
    /// destination fallback, image dims, panel focus, the selected
    /// destination's content load, tab-bar visibility, and prefs. Used by user
    /// tab movement.
    fn settle_tab_selection(&mut self) {
        // A stale Service library index (libraries removed or replaced since
        // `pos` was computed) becomes Home; the pending selection stops
        // without focus, activation, or preference changes.
        if self.normalize_stale_browse_destination() {
            return;
        }
        self.images.record_card_size(0, 0); // reset stale image size for new view
        match self.tab {
            TabSelection::Home => {}
            // The Books catalog owns no core browse state: opening it loads
            // the OPDS root feed, which the destination's own load pass starts
            // (change `add-opds-ebook-reader`, design D4), and Feeds' entries
            // ride the shared startup fetch, so both settle focus alone.
            TabSelection::OpdsBooks | TabSelection::Feeds => {
                self.set_panel_focus(PanelFocus::Library);
            }
            TabSelection::Library { service, index } => match service {
                ServiceKind::Emby => {
                    self.set_panel_focus(PanelFocus::Library);
                    self.activate_library_position(index);
                    // The TV tab's Upcoming shelf loads eagerly, once per
                    // session (user rule, 2026-10-11); re-activation is deduped.
                    self.maybe_spawn_tv_upcoming_snapshot(index);
                }
                ServiceKind::Audiobookshelf => {
                    self.set_panel_focus(PanelFocus::Library);
                    self.activate_audiobookshelf_position(index);
                    self.activate_audiobookshelf_book_position(index);
                }
                // A Subsonic Music folder owns its own browse state, which
                // lands with its destination (design D13), so it settles focus
                // alone as Feeds does. A Filesystem folder owns its browse
                // state the same way, and its folder read arrives with the
                // destination (task 8.2 of `add-filesystem-service`).
                ServiceKind::Subsonic | ServiceKind::Filesystem => {
                    self.set_panel_focus(PanelFocus::Library);
                }
            },
        }
        // Tab-strip scroll is TUI presentation (design D6b): the core only
        // requests the reveal, and the TUI's next update step runs the rule
        // against its live geometry before it paints or resolves a press.
        self.tab_reveal_requested = true;
        self.save_prefs();
    }

    /// Jump directly to left-panel tab `idx` (0 = Home, `1..=libs.len()` =
    /// library index `idx - 1`, or Feeds at the end when present).
    pub fn set_library_tab(&mut self, idx: usize) {
        if idx >= self.tab_count() {
            return;
        }
        self.apply_tab_position(idx);
    }

    /// Switch to left-panel tab `idx` for a programmatic Find in Library
    /// without resetting an already-loaded Emby library back to a stale saved
    /// position. An Emby library whose browse stack is still empty still runs
    /// its initial activation so its root catalog loads.
    pub fn select_library_tab_without_restore(&mut self, idx: usize) {
        if idx >= self.tab_count() {
            return;
        }
        self.pending_navigate_tab_switch = None;
        self.pending_series_landing = None;
        self.pending_series_handoff = None;
        self.tab =
            TabSelection::from_position_with_counts(idx, &self.tab_sections(), self.tab_tail());
        if self.normalize_stale_browse_destination() {
            return;
        }
        self.images.record_card_size(0, 0);
        match self.tab {
            TabSelection::Home => {}
            TabSelection::OpdsBooks | TabSelection::Feeds => {
                self.set_panel_focus(PanelFocus::Library);
            }
            TabSelection::Library { service, index } => match service {
                ServiceKind::Emby => {
                    self.set_panel_focus(PanelFocus::Library);
                    if self
                        .libs
                        .get(index)
                        .is_some_and(|lib| lib.nav_stack.is_empty())
                    {
                        self.activate_library_position(index);
                    }
                    self.maybe_spawn_tv_upcoming_snapshot(index);
                }
                ServiceKind::Audiobookshelf => {
                    self.set_panel_focus(PanelFocus::Library);
                    self.activate_audiobookshelf_position(index);
                    self.activate_audiobookshelf_book_position(index);
                }
                // A Subsonic Music folder and a Filesystem folder each settle
                // focus alone: neither browse state is restored here.
                ServiceKind::Subsonic | ServiceKind::Filesystem => {
                    self.set_panel_focus(PanelFocus::Library);
                }
            },
        }
        self.tab_reveal_requested = true;
        self.save_prefs();
    }

    /// Advance the left-panel tab (wrapping); load the library if needed.
    pub(in crate::app) fn library_tab_next(&mut self) {
        let n = self.tab_count();
        let pos = self
            .tab
            .to_position_with_counts(&self.tab_sections(), self.tab_tail());
        let new_pos = (pos + 1) % n;
        self.apply_tab_position(new_pos);
    }

    /// Retreat the left-panel tab (wrapping); load the library if needed.
    pub(in crate::app) fn library_tab_prev(&mut self) {
        let n = self.tab_count();
        let pos = self
            .tab
            .to_position_with_counts(&self.tab_sections(), self.tab_tail());
        let new_pos = (pos + n - 1) % n;
        self.apply_tab_position(new_pos);
    }

    // The Continue Watching column shares state with the Home tab's
    // Continue Watching section, so these act on the column's own
    // `continue_cursor` item directly (task 5.3d, Home effect decoupling):
    // the shell resolves the item under `continue_cursor` from
    // the stored `home_content` and passes it into the item-targeted
    // effect helper, instead of the App re-reading a (now deleted)
    // `home.continue_items`/`continue_cursor`. `continue_cursor` stays the
    // sole, unchanged authoritative target.
    pub(in crate::app) fn cw_play(&mut self, item: EmbyItem) {
        if item.is_folder {
            return;
        }
        self.play_home_cw_item(item);
    }

    pub(in crate::app) fn cw_enqueue(&mut self, item: EmbyItem) {
        self.enqueue_home_item(item, None);
    }

    pub fn cw_toggle_watched(&mut self, item: &EmbyItem) {
        self.toggle_watched_home_item(item);
    }
}
