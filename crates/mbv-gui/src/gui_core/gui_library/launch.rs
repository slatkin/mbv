//! The GUI's launch location (add-gui-library-panel design D9): the
//! destination and the selected collections of each destination, saved at
//! orderly exit and restored after the catalog lands.
//!
//! The GUI keeps its own file ([`mbv_config::save_gui_launch_state`]): the TUI
//! launch state never moves this Client's tab, and this file never holds a TUI
//! launch location. Identities are stable Service ids, so a resolution that
//! finds no match opens nothing instead of a stale position or another
//! destination the saved location did not name.

use mbv_config::{
    GUI_LAUNCH_STATE_VERSION, GuiDestinationCollections, GuiLaunchCollectionTarget,
    GuiLaunchDateOrder, GuiLaunchLayout, GuiLaunchListLayout, GuiLaunchListSort,
    GuiLaunchShowsView, GuiLaunchSort, GuiLaunchState, TabIdentity,
};
use mbv_queue::ServiceKind;
use mbv_ui_model::browse::BrowseLevel;
use mbv_ui_model::tab_selection::TabSelection;

use super::collection::{GuiCollectionSet, GuiCollectionTarget};
use super::collection_command::{CollectionOp, GuiCollectionSite};
use super::emby_aggregate::is_member_aggregate;
use super::library_view::GuiLibraryView;
use super::list_layout::{GuiListLayout, install_list_layout, list_layout_stored};
use super::list_sort::GuiListSort;
use super::tabs::{GuiDestinationKind, MusicDestination};
use super::{
    GuiEmbyAggregateCollectionSite, GuiEmbyFeedCollectionSite, GuiFeedsCollectionSite,
    GuiMusicCollectionSite, GuiPodcastsCollectionSite,
};
use crate::gui_core::GuiCore;
use mbv_client_core::App;

impl GuiCore {
    /// The GUI's launch location (design D9, D10; gui-library-first-layout
    /// design D7): the active destination, the selected collections of each
    /// destination, each destination's list sort, and each flat list's List
    /// layout. Read at orderly exit only; nothing writes it while the window is
    /// open.
    #[must_use]
    pub fn gui_launch_state(&self) -> GuiLaunchState {
        GuiLaunchState {
            version: GUI_LAUNCH_STATE_VERSION,
            destination: self.gui_launch_destination(),
            collections: self.gui_launch_collections(),
            shows_view: self.gui_launch_shows_view(),
            sorts: self.gui_launch_sorts(),
            layouts: self.gui_launch_layouts(),
            pinned: self.gui.pin.pinned,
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
        // The saved sorts and List layouts key by destination identity, so they
        // install before any catalog lands, and a retry cannot clobber them
        // either.
        self.restore_gui_launch_sorts(state);
        self.restore_gui_launch_layouts(state);
        if presented_destinations(&self.app).is_empty() {
            return GuiLaunchOpen::Retry;
        }
        // The catalog has landed, so the Shows destination's two per-library
        // lists are requested now, once per launch (gui-collection-dropdown
        // design D9). Both requests are idempotent, so a later catalog landing
        // re-requests nothing.
        super::shows::spawn_shows_sections(&mut self.app, &mut self.gui);
        self.restore_gui_shows_view(state.shows_view);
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

    /// Apply the saved Shows view to every presented Shows destination
    /// (design D14): the file's field is separate from the collection
    /// entries, and Home is the opened destination, so no Shows destination
    /// is active to take it. A view the session already chose is not
    /// overwritten.
    fn restore_gui_shows_view(&mut self, view: GuiLaunchShowsView) {
        for kind in presented_destinations(&self.app) {
            let GuiDestinationKind::Shows { lib_idx } = kind else {
                continue;
            };
            if !self.gui.library_views.contains_key(&lib_idx) {
                self.set_gui_library_view(lib_idx, library_view(view));
            }
        }
    }

    /// The saved Shows view (design D14): the active Shows destination's
    /// choice when there is one, else the first presented Shows library's, so
    /// a session that changed a resting destination still saves its view.
    fn gui_launch_shows_view(&self) -> GuiLaunchShowsView {
        let active = match super::tabs::active_destination(&self.app) {
            Some(GuiDestinationKind::Shows { lib_idx }) => Some(lib_idx),
            _ => None,
        };
        let shows = active.or_else(|| {
            presented_destinations(&self.app)
                .into_iter()
                .find_map(|kind| {
                    let GuiDestinationKind::Shows { lib_idx } = kind else {
                        return None;
                    };
                    Some(lib_idx)
                })
        });
        shows.map_or(GuiLaunchShowsView::All, |lib_idx| {
            launch_shows_view(super::library_view::library_view(&self.gui, lib_idx))
        })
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
    /// under the user. Returns `false` while a saved entry's destination
    /// catalog can still land, so the caller retries.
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

    /// Apply one saved entry through `target`'s own site (design D13).
    fn restore_collection_for_target(
        &mut self,
        target: &GuiCollectionTarget,
        entry: &GuiDestinationCollections,
    ) {
        match target {
            GuiCollectionTarget::Music(dest) => {
                self.restore_collection_at(&GuiMusicCollectionSite(*dest), entry);
            }
            GuiCollectionTarget::Podcasts(lib_idx) => {
                self.restore_collection_at(&GuiPodcastsCollectionSite(*lib_idx), entry);
            }
            GuiCollectionTarget::Feeds => {
                self.restore_collection_at(&GuiFeedsCollectionSite, entry);
            }
            GuiCollectionTarget::EmbyFeed(lib_idx) => {
                self.restore_collection_at(&GuiEmbyFeedCollectionSite(*lib_idx), entry);
            }
            GuiCollectionTarget::EmbyLibraries(lib_idx) => {
                self.restore_collection_at(&GuiEmbyAggregateCollectionSite(*lib_idx), entry);
            }
        }
    }

    /// The identity of the active destination (design D9), as the saved file
    /// carries it: a stable Service library id, never a tab position.
    fn gui_launch_destination(&self) -> TabIdentity {
        match self.app.active_tab() {
            // Home names no Service library.
            TabSelection::Home => TabIdentity::Home,
            TabSelection::Feeds => TabIdentity::Feeds,
            // An aggregate destination is named by its lead member's library
            // id (design D5), so a core navigation that landed on a non-lead
            // member still saves the destination's own identity.
            TabSelection::EmbyLibrary(lib_idx) => {
                let lead = super::aggregate::destination_of(&self.app, lib_idx).unwrap_or(lib_idx);
                self.app
                    .emby_library(lead)
                    .map_or(TabIdentity::Home, |tab| {
                        library_identity(ServiceKind::Emby, &tab.library.id)
                    })
            }
            // A Subsonic Music tab is named by its folder id, and a member of
            // an aggregate destination by the aggregate lead's folder id, so
            // the saved identity is the destination's own (change
            // `add-subsonic-service`, design D13).
            TabSelection::SubsonicLibrary(index) => {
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
            TabSelection::AudiobookshelfLibrary(index) => self
                .app
                .audiobookshelf_library(index)
                .map_or(TabIdentity::Home, |library| {
                    library_identity(ServiceKind::Audiobookshelf, &library.id)
                }),
        }
    }

    /// The selected collections of the catalog's collection dropdowns
    /// (design D9, D10), in catalog order: one entry per destination whose
    /// choice the session holds, so a destination the session never touched
    /// saves nothing and opens on All. Every dropdown reads its own site's
    /// stored set and picks, so the destinations share one save path. The file
    /// keeps the list shape, and each entry holds the checked ids (an empty
    /// list is All), so the saved file is stable.
    fn gui_launch_collections(&self) -> Vec<GuiDestinationCollections> {
        presented_destinations(&self.app)
            .into_iter()
            .filter_map(|kind| {
                let target = self.gui_collection_target(kind)?;
                let destination = destination_identity(&self.app, kind)?;
                let launch_target = launch_collection_target(&target);
                match target {
                    GuiCollectionTarget::Music(dest) => self.gui_launch_collection_entry(
                        &GuiMusicCollectionSite(dest),
                        launch_target,
                        destination,
                    ),
                    GuiCollectionTarget::Podcasts(lib_idx) => self.gui_launch_collection_entry(
                        &GuiPodcastsCollectionSite(lib_idx),
                        launch_target,
                        destination,
                    ),
                    GuiCollectionTarget::Feeds => self.gui_launch_collection_entry(
                        &GuiFeedsCollectionSite,
                        launch_target,
                        destination,
                    ),
                    GuiCollectionTarget::EmbyFeed(lib_idx) => self.gui_launch_collection_entry(
                        &GuiEmbyFeedCollectionSite(lib_idx),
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
    /// D5): Music, Podcasts, and Feeds, a feed-view Emby library's folder
    /// dropdown, and a non-Music aggregate's member-library dropdown. A single
    /// Shows, Audiobooks, or plain Emby destination has no collection dropdown,
    /// so it saves and restores nothing.
    fn gui_collection_target(&self, kind: GuiDestinationKind) -> Option<GuiCollectionTarget> {
        match kind {
            GuiDestinationKind::Music { dest } => Some(GuiCollectionTarget::Music(dest)),
            GuiDestinationKind::Podcasts { lib_idx } => {
                Some(GuiCollectionTarget::Podcasts(lib_idx))
            }
            GuiDestinationKind::Feeds => Some(GuiCollectionTarget::Feeds),
            GuiDestinationKind::Library { lib_idx }
                if lib_idx < self.app.emby_library_count()
                    && self.app.is_feed_home_video_library(lib_idx) =>
            {
                Some(GuiCollectionTarget::EmbyFeed(lib_idx))
            }
            GuiDestinationKind::Library { lib_idx } | GuiDestinationKind::Shows { lib_idx }
                if is_member_aggregate(&self.app, lib_idx) =>
            {
                Some(GuiCollectionTarget::EmbyLibraries(lib_idx))
            }
            GuiDestinationKind::Home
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
            TabIdentity::Home | TabIdentity::Feeds => None,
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
            let matched = folder.subsonic_index().and_then(|index| {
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
        let matched = saved.and_then(|(saved_kind, library_id)| {
            presented.iter().copied().find(|kind| {
                kind.library_index().is_some_and(|lib_idx| {
                    self.gui_destination_library_id(saved_kind, lib_idx)
                        .is_some_and(|id| id == library_id)
                })
            })
        });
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

    /// The stable Service library id the presented destination `kind` names
    /// at `lib_idx` (design D9): the identity the launch file saves and the
    /// restore resolves against. An Emby kind's index names `App::libs`; the
    /// Audiobooks and Podcasts kinds' index names the Audiobookshelf
    /// libraries.
    fn gui_destination_library_id(&self, kind: ServiceKind, lib_idx: usize) -> Option<String> {
        match kind {
            ServiceKind::Audiobookshelf => {
                Some(self.app.audiobookshelf_library(lib_idx)?.id.clone())
            }
            ServiceKind::Emby => Some(self.app.emby_library_id(lib_idx)?.to_string()),
            // A Subsonic destination is named by its folder id, the library
            // id its listings and its queue items carry (change
            // `add-subsonic-service`, design D13).
            ServiceKind::Subsonic => self
                .app
                .subsonic_music_folder_id(lib_idx)
                .map(str::to_string),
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

/// The active Grouped Music library's group level: the library's root in
/// `nav_stack`, whose items are the collection groups the pills paint. It
/// reads only the core's library state, so it is a core function the Music
/// destination's collection site and projections share.
pub(crate) fn music_group_level(app: &App, lib_idx: usize) -> Option<&BrowseLevel> {
    let lib = app.emby_library(lib_idx)?;
    lib.nav_stack
        .iter()
        .find(|level| level.parent_id == lib.library.id)
}

/// The launch identity a presented destination carries: a stable Service
/// library id, or Feeds for the one synthetic tab. It reads only the core's
/// library catalog, so it is a core function the launch surface and the list
/// sort's target identity share.
pub(crate) fn destination_identity(app: &App, kind: GuiDestinationKind) -> Option<TabIdentity> {
    match kind {
        GuiDestinationKind::Home => Some(TabIdentity::Home),
        GuiDestinationKind::Feeds => Some(TabIdentity::Feeds),
        GuiDestinationKind::Music { dest } => dest
            .library_ref(app)
            .map(|library| library_identity(library.service, &library.library_id)),
        GuiDestinationKind::Shows { lib_idx } | GuiDestinationKind::Library { lib_idx } => app
            .emby_library(lib_idx)
            .map(|lib| library_identity(ServiceKind::Emby, &lib.library.id)),
        GuiDestinationKind::Audiobooks { lib_idx } | GuiDestinationKind::Podcasts { lib_idx } => {
            app.audiobookshelf_library(lib_idx)
                .map(|lib| library_identity(ServiceKind::Audiobookshelf, &lib.id))
        }
    }
}

/// The destinations the GUI presents, in catalog order (design D9, D2): the
/// Grouped Music libraries, the Emby TV (Shows) libraries, every other Emby
/// library (row 8.1's plain Emby-library destination), the Audiobookshelf
/// libraries — the book libraries' Audiobooks destination (row 9.1) and the
/// podcast libraries' Podcasts destination (row 10.1) — the Subsonic Music
/// folders (change `add-subsonic-service`, design D13), and the Feeds tab when
/// subscriptions are configured (row 11.1), as the destination-kind enum names
/// them. The launch restore's resolution, the frame's destination tabs, and the
/// tabs' destination positions read this one list, so they cannot disagree
/// about the presented set. It reads only the core's catalog, so it is a core
/// function.
pub(crate) fn presented_destinations(app: &App) -> Vec<GuiDestinationKind> {
    // The Emby destinations are the aggregate mapping's (design D1): one kind
    // per destination at its lead's index, so an aggregate's non-lead members
    // present no destination of their own.
    let mut presented: Vec<GuiDestinationKind> = super::aggregate::emby_destinations(app)
        .into_iter()
        .map(|destination| emby_destination_kind(app, destination.lead))
        .collect();
    // The Audiobookshelf libraries' tab positions follow the Emby ones, so
    // appending them keeps the catalog order. A library's browse kind picks its
    // destination: a book library presents Audiobooks and a podcast library
    // presents Podcasts.
    presented.extend(
        (0..app.audiobookshelf_libraries().len()).filter_map(|lib_idx| {
            match app.audiobookshelf_kind_at(lib_idx) {
                Some(mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseKind::Book) => {
                    Some(GuiDestinationKind::Audiobooks { lib_idx })
                }
                Some(mbv_ui_model::audiobookshelf_browse::AudiobookshelfBrowseKind::Podcast) => {
                    Some(GuiDestinationKind::Podcasts { lib_idx })
                }
                None => None,
            }
        }),
    );
    // The Subsonic Music folders follow the Audiobookshelf libraries and hold
    // the positions before Feeds (change `add-subsonic-service`, design D13):
    // one destination per folder, or one per aggregate of them.
    presented.extend(
        super::aggregate::subsonic_destinations(app)
            .into_iter()
            .map(|destination| GuiDestinationKind::Music {
                dest: MusicDestination::subsonic(destination.lead),
            }),
    );
    // The Feeds tab follows every Service library, and it presents while
    // subscriptions are configured (row 11.1): the TUI's own tab-strip rule, so
    // a subscription set the session emptied presents no tab.
    presented.extend(
        app.has_feeds_subscriptions()
            .then_some(GuiDestinationKind::Feeds),
    );
    presented
}

/// The destination kind one Emby library's index names (design D1, D2, D12):
/// a Grouped Music library is the Music destination, a TV library the Shows
/// one, and every other library the plain Emby-library destination. For an
/// aggregate, `lib_idx` is the lead member's index. The active destination's
/// kind and the presented destinations' kinds both read this one owner, so a
/// new kind is a compile error here rather than a silent fallback.
pub(in crate::gui_core::gui_library) fn emby_destination_kind(
    app: &App,
    lib_idx: usize,
) -> GuiDestinationKind {
    if app.is_grouped_music_library(lib_idx) {
        GuiDestinationKind::Music {
            dest: MusicDestination::emby(lib_idx),
        }
    } else if app.emby_library_collection_type(lib_idx) == Some("tvshows") {
        GuiDestinationKind::Shows { lib_idx }
    } else {
        GuiDestinationKind::Library { lib_idx }
    }
}

/// Whether an open-destination command's `position` names a destination the
/// GUI presents (design D2): Home, or one of the presented destinations' tab
/// positions. The command arm reads this one definition, so a stale frame's
/// position cannot activate a destination the top bar does not paint — an
/// unpresented destination opens nothing, as the absent digit key does. It
/// reads only the core's catalog, so it is a core function.
pub(crate) fn presents_open_position(app: &App, position: usize) -> bool {
    position == 0
        || presented_destinations(app)
            .iter()
            .any(|kind| super::tabs::destination_position(app, *kind) == Some(position))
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
        GuiCollectionTarget::Music(_) => GuiLaunchCollectionTarget::Music,
        GuiCollectionTarget::Podcasts(_) => GuiLaunchCollectionTarget::Podcasts,
        GuiCollectionTarget::Feeds => GuiLaunchCollectionTarget::Feeds,
        GuiCollectionTarget::EmbyFeed(_) => GuiLaunchCollectionTarget::EmbyFeed,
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

/// The on-disk form of the Shows view (design D14): a Favourites choice does
/// not survive a restart, so it saves as All (emby-favourites design D5).
fn launch_shows_view(view: GuiLibraryView) -> GuiLaunchShowsView {
    match view {
        GuiLibraryView::All
        | GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => GuiLaunchShowsView::All,
        GuiLibraryView::New => GuiLaunchShowsView::New,
        GuiLibraryView::Upcoming => GuiLaunchShowsView::Upcoming,
    }
}

/// The core form of the saved Shows view.
fn library_view(view: GuiLaunchShowsView) -> GuiLibraryView {
    match view {
        GuiLaunchShowsView::All => GuiLibraryView::All,
        GuiLaunchShowsView::New => GuiLibraryView::New,
        GuiLaunchShowsView::Upcoming => GuiLibraryView::Upcoming,
    }
}

/// The saved identity of one Service library.
fn library_identity(kind: ServiceKind, library_id: &str) -> TabIdentity {
    TabIdentity::ServiceLibrary {
        kind,
        library_id: library_id.to_string(),
    }
}
