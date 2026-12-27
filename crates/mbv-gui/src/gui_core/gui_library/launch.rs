//! The GUI's launch location (add-gui-library-panel design D9): the
//! destination and the selected collections of each destination, saved at
//! orderly exit and restored after the catalog lands.
//!
//! The GUI keeps its own file ([`mbv_config::save_gui_launch_state`]): the TUI
//! launch state never moves this Client's tab, and this file never holds a TUI
//! launch location. Identities are stable Service ids, so a resolution that
//! finds no match opens nothing instead of a stale position or another
//! destination the saved location did not name.
//!
//! `destinations` holds the destinations the GUI presents and their launch
//! identities: the catalog reads the restore, the tabs, and the sort and layout
//! targets share.

mod accordion;
pub(super) mod destinations;
pub(super) mod feed;
mod picks;
pub(super) mod podcasts;
mod rail;
mod summary;
mod view_modes;

use mbv_config::{
    GUI_LAUNCH_STATE_VERSION, GuiDestinationCollections, GuiLaunchCollectionTarget,
    GuiLaunchDateOrder, GuiLaunchLayout, GuiLaunchListLayout, GuiLaunchListSort, GuiLaunchSort,
    GuiLaunchState, TabIdentity,
};
use mbv_queue::ServiceKind;
use mbv_ui_model::tab_selection::TabSelection;

use self::accordion::{accordion_entries, movies_lib_idx, restore_accordion_entry, shows_lib_idx};
use self::destinations::{destination_identity, presented_destinations};
use super::collection::{GuiCollectionSet, GuiCollectionTarget};
use super::collection_command::{CollectionOp, GuiCollectionSite};
use super::emby_aggregate::is_member_aggregate;
use super::list_layout::{GuiListLayout, install_list_layout, list_layout_stored};
use super::list_sort::GuiListSort;
use super::tabs::{GuiDestinationKind, MusicDestination};
use super::{GuiEmbyAggregateCollectionSite, GuiFeedsCollectionSite};
use crate::gui_core::GuiCore;

impl GuiCore {
    /// The GUI's launch location (design D9, D10; gui-library-first-layout
    /// design D7; change `homevideos-grouped-tree-view` design D6; change
    /// `library-summary-panel` design D6; change `podcasts-grouped-tree-view`
    /// design D5): the active destination, the selected collections of each
    /// destination — the open collection and the kept album, for Music — each
    /// destination's list sort, each flat list's List layout, each feed-view
    /// library's open band, each Podcasts library's open show band, each
    /// destination's summary-panel mode and Hide played choice, and each rolling
    /// window its summary `Recent` tab covers. Read at orderly
    /// exit, and after every input that changed it — including a summary mode,
    /// Hide played, or window change; nothing writes it while the window is open.
    #[must_use]
    pub fn gui_launch_state(&self) -> GuiLaunchState {
        let presented = presented_destinations(&self.app);
        let mut collections = self.gui_launch_collections(&presented);
        collections.extend(accordion_entries(
            &self.app,
            &presented,
            &self.gui.shows_open,
            GuiLaunchCollectionTarget::Shows,
            shows_lib_idx,
        ));
        collections.extend(accordion_entries(
            &self.app,
            &presented,
            &self.gui.movies_open,
            GuiLaunchCollectionTarget::Movies,
            movies_lib_idx,
        ));
        // The Books tree's open band and author row save as one entry of their
        // own (change `add-opds-ebook-reader`, design D4): the destination names
        // itself, so no library index is walked for it.
        collections.extend(super::opds_projection::launch_entry(&self.app, &self.gui));
        self.append_retained_launch_collections(&presented, &mut collections);
        GuiLaunchState {
            version: GUI_LAUNCH_STATE_VERSION,
            destination: self.gui_launch_destination(),
            collections,
            sorts: self.gui_launch_sorts(),
            layouts: self.gui_launch_layouts(),
            pinned: self.gui.pin.pinned,
            picks: self.gui_launch_picks(),
            playlists_pick: self.gui.playlists_pick.saved().cloned(),
            incoming_windows: self.gui_launch_incoming_windows(),
            summary_prefs: self.gui_launch_summary_prefs(),
            view_modes: self.gui_launch_view_modes(),
            rail_pins: self.gui_launch_rail_pins(),
        }
    }

    /// Carry forward saved collection/section entries for destinations not
    /// currently presented so an early save before a Service connects never
    /// drops another Service's saved state. The caller hands it the presented
    /// destinations it read once.
    fn append_retained_launch_collections(
        &self,
        presented: &[GuiDestinationKind],
        collections: &mut Vec<GuiDestinationCollections>,
    ) {
        let presented_ids: Vec<TabIdentity> = presented
            .iter()
            .filter_map(|kind| destination_identity(&self.app, *kind))
            .collect();
        for retained in &self.gui.retained_launch_collections {
            if !presented_ids.contains(&retained.destination)
                && !collections.iter().any(|entry| {
                    entry.destination == retained.destination && entry.target == retained.target
                })
            {
                collections.push(retained.clone());
            }
        }
    }

    /// Finish the launch location's first phase: Home stays the destination
    /// every start opens on, whatever destination the saved location holds,
    /// so this opens nothing. It waits only for the catalog: once a
    /// destination is presented, the per-library lists the saved sets and the
    /// saved Shows view apply to exist. [`GuiLaunchOpen::Opened`] carries the
    /// active destination's identity, as the saved file carries it, so a tab
    /// switch before the sets land abandons them. [`GuiLaunchOpen::Retry`]
    /// means no catalog has landed, so the caller retries on the drain that
    /// delivers one.
    pub fn open_gui_launch_destination(&mut self, state: &GuiLaunchState) -> GuiLaunchOpen {
        // The saved sorts, List layouts, and catalog-independent picks key by
        // destination identity, so they install before any catalog lands, and
        // a retry cannot clobber them either.
        self.restore_gui_launch_sorts(state);
        self.restore_gui_launch_layouts(state);
        self.restore_gui_launch_view_modes(state);
        self.restore_gui_launch_rail_pins(state);
        self.restore_immediate_launch_picks(state);
        self.restore_gui_launch_summary_prefs(state);
        self.restore_gui_launch_windows(state);
        if presented_destinations(&self.app).is_empty() {
            return GuiLaunchOpen::Retry;
        }
        // The catalog has landed, so the Shows destination's two per-library
        // lists are requested now, once per launch (gui-collection-dropdown
        // design D9). Both requests are idempotent, so a later catalog landing
        // re-requests nothing.
        super::shows::spawn_shows_sections(&mut self.app, &mut self.gui);
        GuiLaunchOpen::Opened(self.gui_launch_destination())
    }

    /// The saved sorts of the lists the session sorted (design D10), in the
    /// store's order: one entry per destination whose sort the session
    /// changed, so a destination the session never touched opens on its own
    /// default.
    fn gui_launch_sorts(&self) -> Vec<GuiLaunchListSort> {
        self.gui
            .list_sorts
            .iter()
            .map(|(destination, sort)| GuiLaunchListSort {
                destination: destination.clone(),
                sort: launch_list_sort(*sort),
            })
            .collect()
    }

    /// The saved List layouts of the destinations the session laid out
    /// (gui-library-first-layout design D7), in the store's order: one entry
    /// per destination whose layout the session changed, so a destination it
    /// never touched saves nothing and opens as Compact.
    fn gui_launch_layouts(&self) -> Vec<GuiLaunchListLayout> {
        self.gui
            .list_layouts
            .iter()
            .map(|(destination, layout)| GuiLaunchListLayout {
                destination: destination.clone(),
                layout: launch_list_layout(*layout),
            })
            .collect()
    }

    /// Apply the saved list sorts (design D10): every saved sort installs by
    /// its stable identity unless the session already set that destination's
    /// sort, so a restore never clobbers a choice the session made, and a
    /// saved sort for a library absent this session stays in the store for
    /// the next save. Then each collection entry's saved date order installs
    /// as Newest or Oldest where the file holds no sort for that destination,
    /// so a launch file written before the list sort still opens on its own
    /// order.
    pub fn restore_gui_launch_sorts(&mut self, state: &GuiLaunchState) {
        for saved in &state.sorts {
            self.install_saved_sort(&saved.destination, list_sort(saved.sort));
        }
        for entry in &state.collections {
            let Some(order) = entry.order else {
                continue;
            };
            // A saved sort wins over the entry's older date order: the loop
            // above installed it, so `install_saved_sort` holds the slot and
            // this install changes nothing.
            self.install_saved_sort(&entry.destination, date_sort(order));
        }
    }

    /// Install one saved sort unless the session already set that
    /// destination's sort (design D10).
    fn install_saved_sort(&mut self, destination: &TabIdentity, sort: GuiListSort) {
        if self.gui_list_sort_stored(destination).is_some() {
            return;
        }
        self.install_gui_list_sort(destination.clone(), sort);
    }

    /// Apply the saved List layouts (gui-library-first-layout design D7): every
    /// saved layout installs by its stable identity unless the session already
    /// set that destination's layout, so a restore never clobbers a choice the
    /// session made, and a saved layout for a destination absent this session
    /// stays in the store for the next save.
    pub fn restore_gui_launch_layouts(&mut self, state: &GuiLaunchState) {
        for saved in &state.layouts {
            self.install_saved_layout(&saved.destination, list_layout(saved.layout));
        }
    }

    /// Install one saved List layout unless the session already set that
    /// destination's layout (design D7).
    fn install_saved_layout(&mut self, destination: &TabIdentity, layout: GuiListLayout) {
        if list_layout_stored(&self.gui, destination).is_some() {
            return;
        }
        install_list_layout(&mut self.gui, destination.clone(), layout);
    }

    /// Apply the saved collection choices of every destination the file
    /// carries (design D9, D10; gui-collection-dropdown design D11, D13):
    /// each entry restores through the destination and collection target it
    /// names, so a destination that was not the one the first phase opened
    /// still gets its saved set. The site's catalog retention drops saved ids
    /// the library no longer holds; an emptied set and a saved All fall back
    /// to All, as does a destination with no saved entry. The active
    /// destination must still be the one phase 1 recorded: a mid-restore tab
    /// switch abandons the restore, so no other destination's saved set lands
    /// under the user. A feed-view library's open band
    /// (change `homevideos-grouped-tree-view` design D6) restore here too, and
    /// the band's content loads from its open. Returns `false` while a saved
    /// entry's destination catalog can still land, so the caller retries.
    pub fn restore_gui_launch_collections(
        &mut self,
        state: &GuiLaunchState,
        destination: &TabIdentity,
    ) -> bool {
        if self.gui_launch_destination() != *destination {
            // A different destination is active: the restore gives up rather
            // than applying a saved set the user did not ask for.
            return true;
        }
        let mut pending = false;
        for entry in &state.collections {
            pending |= !self.restore_gui_launch_entry(entry);
        }
        for pick in &state.picks {
            pending |= !self.restore_gui_launch_pick(pick);
        }
        !pending
    }

    /// Apply one saved entry through the destination it names (design D13):
    /// the presented destination whose identity the entry holds, and whose
    /// collection dropdown the entry's target names. A destination the
    /// settled catalog no longer holds, and a destination that paints no
    /// dropdown or another dropdown, install nothing, so saved ids never land
    /// in a destination the entry did not name. Returns `false` while the
    /// entry's destination catalog can still land, so the caller retries.
    fn restore_gui_launch_entry(&mut self, entry: &GuiDestinationCollections) -> bool {
        let kind = match &entry.destination {
            // Home paints no collection dropdown, so no saved entry names it.
            TabIdentity::Home => return true,
            destination => match self.launch_destination(destination) {
                LaunchDestination::Open(kind) => kind,
                LaunchDestination::Pending => return false,
                LaunchDestination::Unmatched => return true,
            },
        };
        // A Shows tree's open section restores beside the dropdown entry an
        // aggregate destination also holds.
        if entry.target == GuiLaunchCollectionTarget::Shows {
            if let Some(lib_idx) = shows_lib_idx(&self.app, kind) {
                restore_accordion_entry(&mut self.gui.shows_open, lib_idx, entry);
            }
            return true;
        }
        // A Movies tree's open section restores beside the dropdown entry an
        // aggregate destination also holds. A library the Movies projection
        // does not paint installs nothing.
        if entry.target == GuiLaunchCollectionTarget::Movies {
            if let Some(lib_idx) = movies_lib_idx(&self.app, kind) {
                restore_accordion_entry(&mut self.gui.movies_open, lib_idx, entry);
            }
            return true;
        }
        // The Books tree's open band and author row restore through the tree
        // alone (change `add-opds-ebook-reader`, design D4): the destination
        // paints no dropdown.
        if entry.target == GuiLaunchCollectionTarget::Books {
            if let GuiDestinationKind::Books = kind {
                super::opds_projection::restore_entry(self, entry);
            }
            return true;
        }
        if entry.target == GuiLaunchCollectionTarget::Podcasts {
            // A Podcasts tree's one open group saves under this target (change
            // `podcasts-grouped-tree-view` design D5), and no dropdown paints
            // it, so the entry restores through the tree.
            if let GuiDestinationKind::Podcasts { lib_idx } = kind {
                return self.restore_gui_launch_podcasts_entry(lib_idx, entry);
            }
            return true;
        }
        if let GuiDestinationKind::Music { dest } = kind {
            // Music paints no dropdown (change `tree-accordion-library-roots`
            // design D8), so its saved entry restores through the Music path
            // alone, and only while the entry names the Music dropdown's kind.
            if entry.target == GuiLaunchCollectionTarget::Music {
                self.restore_music_entry(dest, entry);
            }
            return true;
        }
        if entry.target == GuiLaunchCollectionTarget::EmbyFeed {
            // A feed-view library's tree saves its one open band under this
            // target (change `homevideos-grouped-tree-view` design D6), and no
            // dropdown paints it, so the entry restores through the tree.
            if let GuiDestinationKind::Library { lib_idx } = kind {
                self.restore_gui_launch_feed_entry(lib_idx, entry);
            }
            return true;
        }
        let Some(target) = self.gui_collection_target(kind) else {
            // The destination paints no collection dropdown.
            return true;
        };
        if launch_collection_target(&target) != entry.target {
            // The destination's dropdown is not the one the entry names.
            return true;
        }
        self.restore_collection_for_target(&target, entry);
        true
    }

    /// Apply one saved entry through `target`'s own site (design D13). A
    /// Podcasts destination restores through its tree entry before this point
    /// (change `podcasts-grouped-tree-view` design D5) and keeps no dropdown.
    fn restore_collection_for_target(
        &mut self,
        target: &GuiCollectionTarget,
        entry: &GuiDestinationCollections,
    ) {
        match target {
            GuiCollectionTarget::Feeds => {
                self.restore_collection_at(&GuiFeedsCollectionSite, entry);
            }
            GuiCollectionTarget::EmbyLibraries(lib_idx) => {
                self.restore_collection_at(&GuiEmbyAggregateCollectionSite(*lib_idx), entry);
            }
        }
    }

    /// Apply one saved Music entry (change `tree-accordion-library-roots`
    /// design D9, D10): the launch file's Music entry keeps its shape, its one
    /// `group_ids` key names the collection to open, and its picks name the
    /// album the destination keeps. The user's own choice wins, as it does for
    /// every dropdown: a destination whose session already keeps a collection or
    /// an album is left alone.
    fn restore_music_entry(&mut self, dest: MusicDestination, entry: &GuiDestinationCollections) {
        if !self.gui.music_open_collections.contains_key(&dest) {
            super::store::restore_music_open_collection(
                &self.app,
                &mut self.gui,
                dest,
                &entry.group_ids,
            );
        }
        if self.gui.music_kept_albums.contains_key(&dest) {
            return;
        }
        super::store::restore_music_picks(&mut self.gui, dest, &entry.picks);
    }

    /// The identity of the active destination (design D9), as the saved file
    /// carries it: a stable Service library id, never a tab position.
    fn gui_launch_destination(&self) -> TabIdentity {
        match self.app.active_tab() {
            // Home names no Service library.
            TabSelection::Home => TabIdentity::Home,
            TabSelection::OpdsBooks => TabIdentity::OpdsBooks,
            TabSelection::Feeds => TabIdentity::Feeds,
            TabSelection::Library { service, index } => match service {
                // An aggregate destination is named by its lead member's
                // library id (design D5), so a core navigation that landed on a
                // non-lead member still saves the destination's own identity.
                ServiceKind::Emby => {
                    let lead = super::aggregate::destination_of(&self.app, index).unwrap_or(index);
                    self.app
                        .emby_library(lead)
                        .map_or(TabIdentity::Home, |tab| {
                            library_identity(ServiceKind::Emby, &tab.library.id)
                        })
                }
                // A Subsonic Music tab is named by its folder id, and a member
                // of an aggregate destination by the aggregate lead's folder
                // id, so the saved identity is the destination's own (change
                // `add-subsonic-service`, design D13).
                ServiceKind::Subsonic => {
                    let lead = super::aggregate::music_destination_of(
                        &self.app,
                        MusicDestination::subsonic(index),
                    );
                    self.app
                        .subsonic_music_folder_id(lead.lib_idx)
                        .map_or(TabIdentity::Home, |folder_id| {
                            library_identity(ServiceKind::Subsonic, folder_id)
                        })
                }
                ServiceKind::Audiobookshelf => self
                    .app
                    .audiobookshelf_library(index)
                    .map_or(TabIdentity::Home, |library| {
                        library_identity(ServiceKind::Audiobookshelf, &library.id)
                    }),
            },
        }
    }

    /// The selections of the catalog's destinations (design D9, D10), in
    /// catalog order: one entry per destination whose choice the session holds,
    /// so a destination the session never touched saves nothing and opens on
    /// All. Every dropdown reads its own site's stored set and picks, and a
    /// Music destination reads its open collection and its kept album (change
    /// `tree-accordion-library-roots` design D9), so the destinations share one
    /// save path. The file keeps the list shape, and each entry holds the
    /// checked ids (an empty list is All), so the saved file is stable. The
    /// caller hands it the presented destinations it read once.
    fn gui_launch_collections(
        &self,
        presented: &[GuiDestinationKind],
    ) -> Vec<GuiDestinationCollections> {
        presented
            .iter()
            .copied()
            .filter_map(|kind| {
                let destination = destination_identity(&self.app, kind)?;
                if let GuiDestinationKind::Music { dest } = kind {
                    // Music's entry saves through the Music path alone: the
                    // destination paints no dropdown (change
                    // `tree-accordion-library-roots` design D8) and saves the
                    // album its Hero keeps (that change's design D9), in the
                    // launch file's own shape.
                    return self.gui_launch_music_entry(dest, destination);
                }
                if let GuiDestinationKind::Library { lib_idx } = kind
                    && self.app.is_feed_home_video_library(lib_idx)
                {
                    // A feed-view library's tree replaces the collection
                    // dropdown (change `homevideos-grouped-tree-view` design
                    // D6, D7), so its one open band saves under the launch
                    // file's `EmbyFeed` target.
                    return self.gui_launch_feed_entry(lib_idx, destination);
                }
                if let GuiDestinationKind::Podcasts { lib_idx } = kind {
                    // A Podcasts tree's open group replaces the collection
                    // dropdown (change `podcasts-grouped-tree-view` design D5),
                    // so it saves under the launch file's `Podcasts` target.
                    return self.gui_launch_podcasts_entry(lib_idx, destination);
                }
                let target = self.gui_collection_target(kind)?;
                let launch_target = launch_collection_target(&target);
                match target {
                    GuiCollectionTarget::Feeds => self.gui_launch_collection_entry(
                        &GuiFeedsCollectionSite,
                        launch_target,
                        destination,
                    ),
                    GuiCollectionTarget::EmbyLibraries(lib_idx) => self
                        .gui_launch_collection_entry(
                            &GuiEmbyAggregateCollectionSite(lib_idx),
                            launch_target,
                            destination,
                        ),
                }
            })
            .collect()
    }

    /// A Music destination's saved entry (change `tree-accordion-library-roots`
    /// design D9): the collection the tree left open, as the entry's one key, and
    /// the album its Hero keeps, as the entry's one pick under the collection
    /// that holds it. A destination the session holds neither for writes nothing,
    /// so it opens on the first album of the first collection with every
    /// collection closed; a destination the session only restored writes both
    /// back, so a session that never opens Music erases neither.
    fn gui_launch_music_entry(
        &self,
        dest: MusicDestination,
        destination: TabIdentity,
    ) -> Option<GuiDestinationCollections> {
        let open = self.gui.music_open_collections.get(&dest).cloned();
        let pick = super::store::saved_music_pick(&self.app, &self.gui, dest);
        if open.is_none() && pick.is_none() {
            return None;
        }
        Some(GuiDestinationCollections {
            destination,
            target: GuiLaunchCollectionTarget::Music,
            group_ids: open.into_iter().collect(),
            order: None,
            picks: pick.into_iter().collect(),
        })
    }

    /// One destination's saved entry, read from its own site: a destination
    /// the session never touched writes nothing, and every dropdown writes
    /// the same checked ids. The entry's `order` stays readable for an older
    /// file, and the list's sort saves through the launch state's own sorts.
    fn gui_launch_collection_entry(
        &self,
        site: &impl GuiCollectionSite,
        target: GuiLaunchCollectionTarget,
        destination: TabIdentity,
    ) -> Option<GuiDestinationCollections> {
        if !site.has_stored_selection(&self.gui) {
            return None;
        }
        Some(GuiDestinationCollections {
            destination,
            target,
            group_ids: site.stored_set(&self.gui).checked_keys().to_vec(),
            order: None,
            picks: site.saved_picks(&self.gui),
        })
    }

    /// The collection dropdown a presented destination carries (design D4,
    /// D5): Feeds, and a non-Music aggregate's member-library dropdown. A
    /// Podcasts destination, a Music destination, a feed-view Emby library —
    /// whose group tree replaces the dropdown (change
    /// `homevideos-grouped-tree-view` design D7; change
    /// `podcasts-grouped-tree-view` design D5) — and a single Shows,
    /// Audiobooks, or plain Emby destination has no collection dropdown, so it
    /// names no target here.
    fn gui_collection_target(&self, kind: GuiDestinationKind) -> Option<GuiCollectionTarget> {
        match kind {
            GuiDestinationKind::Feeds => Some(GuiCollectionTarget::Feeds),
            GuiDestinationKind::Library { lib_idx } | GuiDestinationKind::Shows { lib_idx }
                if is_member_aggregate(&self.app, lib_idx) =>
            {
                Some(GuiCollectionTarget::EmbyLibraries(lib_idx))
            }
            // A Podcasts tree paints no dropdown (change
            // `podcasts-grouped-tree-view` design D5): its open group saves and
            // restores through the tree's own entry. Music paints no dropdown
            // either (change `tree-accordion-library-roots` design D8). Home,
            // and a single Shows, Audiobooks, or plain Emby destination, carry
            // none.
            GuiDestinationKind::Podcasts { .. }
            | GuiDestinationKind::Music { .. }
            | GuiDestinationKind::Books
            | GuiDestinationKind::Home
            | GuiDestinationKind::Shows { .. }
            | GuiDestinationKind::Library { .. }
            | GuiDestinationKind::Audiobooks { .. } => None,
        }
    }

    /// Apply one saved entry through its destination's site (design D13): the
    /// saved set installs against the site's landed catalog — the retention
    /// drops the ids the library no longer holds and filters the picks — and
    /// against the saved ids alone while the catalog has not landed, because a
    /// resting destination never loads one. The per-frame effective read then
    /// drops a vanished key when the catalog lands, so gating the install on a
    /// catalog the destination has not loaded would strand the entry instead.
    /// The shared apply path installs what survives unless the session already
    /// changed this destination's selection.
    fn restore_collection_at(
        &mut self,
        site: &impl GuiCollectionSite,
        entry: &GuiDestinationCollections,
    ) {
        let present = site.present(&self.app);
        let picks = match &present {
            Some(present) => entry
                .picks
                .iter()
                .filter(|pick| present(&pick.group_id))
                .cloned()
                .collect::<Vec<_>>(),
            // A catalog that has not landed names no pick stale, so the saved
            // picks install as they are; a projection that reads the landed
            // catalog drops a pick it does not hold.
            None => entry.picks.clone(),
        };
        let set = GuiCollectionSet::Checked(entry.group_ids.clone())
            .effective(present)
            .into_owned();
        if site.has_stored_selection(&self.gui) {
            // The user already selected in the pre-restore window: the
            // restore never clobbers a choice the session made.
            return;
        }
        site.install_picks(&mut self.app, &mut self.gui, &picks);
        super::collection_command::apply_collection_at(
            &mut self.app,
            &mut self.gui,
            site,
            CollectionOp::Restore { set },
        );
    }

    /// The presented destination a saved collection entry names (design D9),
    /// or why none resolves: the presented destination whose identity matches,
    /// never a substitute for one the presented set does not hold, because
    /// every destination the GUI serves is presented now.
    ///
    /// The restore waits only while a catalog can still land: the saved
    /// identity's own Service still connecting, or no destination presented at
    /// all. Once a destination is presented and the saved identity's Service
    /// has settled, an identity the presented set does not hold is gone, and
    /// the caller finishes the restore rather than waiting for it.
    fn launch_destination(&self, destination: &TabIdentity) -> LaunchDestination {
        let saved = match destination {
            TabIdentity::ServiceLibrary { kind, library_id } => Some((*kind, library_id.as_str())),
            // OPDS Books names no Service library and no item of one — one
            // catalog is configured per file (change `add-opds-ebook-reader`,
            // design D3) — so it resolves through the presented set's own
            // identities below, as Home and Feeds do.
            TabIdentity::Home | TabIdentity::Feeds | TabIdentity::OpdsBooks => None,
        };
        // A saved Service library whose Service can still publish its catalog
        // waits, so a startup that has not finished is never read as a library
        // the catalog lost.
        if saved.is_some_and(|(kind, _)| self.launch_catalog_pending(kind)) {
            return LaunchDestination::Pending;
        }
        let presented = presented_destinations(&self.app);
        // Nothing is presented yet: no catalog has landed, so the restore
        // waits for one, and the window stays interactive meanwhile.
        if presented.is_empty() {
            return LaunchDestination::Pending;
        }
        // The Feeds destination names no library: the saved identity matches
        // the presented kind or nothing, and the subscriptions land with the
        // config, so its Service is never pending.
        if *destination == TabIdentity::Feeds {
            return presented
                .iter()
                .copied()
                .find(|kind| matches!(kind, GuiDestinationKind::Feeds))
                .map_or(LaunchDestination::Unmatched, LaunchDestination::Open);
        }
        // A Subsonic Music folder resolves through the folder-id rule, so a
        // stored folder the server no longer lists restores nothing
        // (change `add-subsonic-service`, design D13; spec
        // `subsonic-music-library` *A stored folder is gone*).
        if let Some((ServiceKind::Subsonic, library_id)) = saved {
            let listed = self.app.subsonic_music_folder_ids();
            let folder = TabSelection::from_subsonic_folder_id(library_id, &listed);
            let matched = folder
                .library_index(ServiceKind::Subsonic)
                .and_then(|index| {
                    let lead = super::aggregate::music_destination_of(
                        &self.app,
                        MusicDestination::subsonic(index),
                    );
                    presented.iter().copied().find(|kind| {
                        matches!(
                            kind,
                            GuiDestinationKind::Music { dest } if *dest == lead
                        )
                    })
                });
            return matched.map_or(LaunchDestination::Unmatched, LaunchDestination::Open);
        }
        let matched = presented
            .iter()
            .copied()
            .find(|kind| destination_identity(&self.app, *kind).as_ref() == Some(destination));
        matched.map_or(LaunchDestination::Unmatched, LaunchDestination::Open)
    }

    /// Whether the Service `kind`'s catalog can still land (design D9): the
    /// restore then retries instead of reading the saved identity as gone.
    /// Emby publishes its libraries when its startup attempt completes,
    /// Audiobookshelf publishes them when its catalog fetch answers, and
    /// Subsonic publishes its folders when its startup lists them, so each
    /// Service's own pending mark is the signal.
    fn launch_catalog_pending(&self, kind: ServiceKind) -> bool {
        match kind {
            ServiceKind::Emby => {
                self.app.emby_service_state() == mbv_core::service_runtime::ServiceState::Connecting
            }
            ServiceKind::Audiobookshelf => self.gui_abs_catalog_pending(),
            ServiceKind::Subsonic => {
                self.app.subsonic_service_state()
                    == mbv_core::service_runtime::ServiceState::Connecting
            }
        }
    }

    /// Whether the Audiobookshelf catalog can still land (row 9.1): the
    /// startup is still running, or its catalog fetch is still in flight —
    /// either way the libraries list is not final, and a saved
    /// Audiobookshelf destination's resolution must wait for it.
    fn gui_abs_catalog_pending(&self) -> bool {
        self.app.audiobookshelf_service_state()
            == mbv_core::service_runtime::ServiceState::Connecting
            || self.app.audiobookshelf_catalog_fetching()
    }
}

/// What the launch location's first phase found (add-gui-library-panel
/// design D9): the start opened on Home, or no catalog has landed yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuiLaunchOpen {
    /// No destination is presented yet: the caller retries on the drain that
    /// delivers a destination.
    Retry,
    /// The start is open on the active destination (Home), and the saved
    /// collection sets apply while it stays active. The identity is the
    /// saved file's.
    Opened(TabIdentity),
}

/// A saved destination's resolution inside this module (design D9).
enum LaunchDestination {
    /// The presented destination to open.
    Open(GuiDestinationKind),
    /// A catalog can still land: the caller retries.
    Pending,
    /// The settled presented set holds no such destination.
    Unmatched,
}

/// The launch file's dropdown kind for one core target. The target's index
/// is the catalog's, and the entry's destination names the library, so only
/// the kind is written.
fn launch_collection_target(target: &GuiCollectionTarget) -> GuiLaunchCollectionTarget {
    match target {
        GuiCollectionTarget::Feeds => GuiLaunchCollectionTarget::Feeds,
        GuiCollectionTarget::EmbyLibraries(_) => GuiLaunchCollectionTarget::Libraries,
    }
}

/// The on-disk form of one list sort (design D10).
fn launch_list_sort(sort: GuiListSort) -> GuiLaunchSort {
    match sort {
        GuiListSort::Title => GuiLaunchSort::Title,
        GuiListSort::Author => GuiLaunchSort::Author,
        GuiListSort::Newest => GuiLaunchSort::Newest,
        GuiListSort::Oldest => GuiLaunchSort::Oldest,
    }
}

/// The core form of one saved list sort.
fn list_sort(saved: GuiLaunchSort) -> GuiListSort {
    match saved {
        GuiLaunchSort::Title => GuiListSort::Title,
        GuiLaunchSort::Author => GuiListSort::Author,
        GuiLaunchSort::Newest => GuiListSort::Newest,
        GuiLaunchSort::Oldest => GuiListSort::Oldest,
    }
}

/// The on-disk form of one List layout (gui-library-first-layout design D7).
fn launch_list_layout(layout: GuiListLayout) -> GuiLaunchLayout {
    match layout {
        GuiListLayout::Compact => GuiLaunchLayout::Compact,
        GuiListLayout::Large => GuiLaunchLayout::Large,
        GuiListLayout::Thumbnails => GuiLaunchLayout::Thumbnails,
    }
}

/// The core form of one saved List layout.
fn list_layout(saved: GuiLaunchLayout) -> GuiListLayout {
    match saved {
        GuiLaunchLayout::Compact => GuiListLayout::Compact,
        GuiLaunchLayout::Large => GuiListLayout::Large,
        GuiLaunchLayout::Thumbnails => GuiListLayout::Thumbnails,
    }
}

/// The sort a collection entry's saved date order migrates to (design D10).
fn date_sort(order: GuiLaunchDateOrder) -> GuiListSort {
    match order {
        GuiLaunchDateOrder::Newest => GuiListSort::Newest,
        GuiLaunchDateOrder::Oldest => GuiListSort::Oldest,
    }
}

/// The saved identity of one Service library.
fn library_identity(kind: ServiceKind, library_id: &str) -> TabIdentity {
    TabIdentity::ServiceLibrary {
        kind,
        library_id: library_id.to_string(),
    }
}
