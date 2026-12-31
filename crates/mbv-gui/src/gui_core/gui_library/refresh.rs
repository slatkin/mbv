//! The GUI Library's one refresh dispatcher (gui-list-header-buttons design
//! D7): the header's refresh control sends one `Refresh` command, and this
//! module resolves the active destination to the refresh site that keeps the
//! rows it paints.
//!
//! A tree refresh reloads the children of the open parent rows in view (spec
//! "A tree refresh reloads the children of the open rows in view"): Music takes
//! the open album ids from the last in-view report the tree painted
//! (`gui-component-architecture`), and Shows takes the open series and seasons
//! from the same kind of report, which the tree keeps current on each scroll.
//! No refresh starts a load for an open row out of view. A series the tree
//! flattens into its one empty season paints no open control and so no report
//! names it, so a Shows refresh reloads that series' detail and that season
//! itself, or a second season or a new episode never appears.
//!
//! The reused paths keep their own failure reporting: a failed refresh keeps
//! the content the destination paints, and each path keeps its published
//! behaviour.

use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;
use mbv_music_model::MusicService;

use super::GuiDestinationKind;
use super::tabs::MusicDestination;
use super::{emby, emby_aggregate, favourites, projection, shows, shows_open_loads, store};

impl GuiCore {
    /// Store one Music in-view report (`gui-component-architecture`): the
    /// open album rows the tree paints in view, which the header's Refresh
    /// reloads the tracks of. Each report replaces the last, so an album that
    /// left the view leaves the set with it. A report while the active
    /// destination is not Music is an ignored command, because the report
    /// then describes a list the Client no longer paints.
    pub(crate) fn apply_gui_music_open_in_view(&mut self, album_ids: Vec<String>) {
        if !matches!(
            self.gui_active_destination(),
            Some(GuiDestinationKind::Music { .. })
        ) {
            super::log_ignored_library_command(
                "musicOpenInView",
                format_args!("the active destination is not Music"),
            );
            return;
        }
        self.gui.music_open_albums_in_view = album_ids;
    }

    /// Whether the active destination's refresh is in flight: the Library
    /// list header's refresh busy fact, which its refresh glyph spins on
    /// (design D7). Each destination's own refresh path keeps the fact — the
    /// GUI store's refetch marks where the store keeps its list in place,
    /// the App's own fetch flags where the App paths do — and no destination
    /// other than the active one reports.
    #[must_use]
    pub fn gui_destination_refreshing(&self) -> bool {
        match self.gui_active_destination() {
            None => false,
            // The catalog's refresh is the browse request in flight (change
            // `add-opds-ebook-reader`, review fix for PR #1166, finding 5).
            Some(GuiDestinationKind::Books) => self.app.opds_catalog_loading(),
            // The Home refresh's Continue Watching half runs synchronously
            // inside the dispatch, so only the two Services' Recently added
            // workers can still be out.
            Some(GuiDestinationKind::Home) => self.app.home_recent_refresh_pending(),
            Some(GuiDestinationKind::Music { dest }) => {
                if self.gui.filesystem_folders_shown(dest) {
                    super::filesystem_folders::is_refreshing(&self.app, dest)
                } else {
                    self.gui
                        .music_albums_refreshing
                        .iter()
                        .any(|(refresh_dest, _)| *refresh_dest == dest)
                }
            }
            Some(GuiDestinationKind::Shows { lib_idx }) => {
                shows_refreshing(&self.app, &self.gui, lib_idx)
            }
            Some(GuiDestinationKind::Library { lib_idx }) => {
                if self.app.is_feed_home_video_library(lib_idx) {
                    self.gui.emby_feed_refresh_targets.contains_key(&lib_idx)
                } else {
                    // The summary panel's `Favourites` tab refetches beside the
                    // root lists (change `library-summary-panel` design D4).
                    favourites_refreshing(&self.app, &self.gui, lib_idx)
                        || emby_aggregate::scope_members(&self.app, &self.gui, lib_idx)
                            .iter()
                            .any(|member| self.gui.emby_roots_refreshing.contains(member))
                }
            }
            Some(GuiDestinationKind::Audiobooks { lib_idx }) => self
                .app
                .audiobookshelf_book_browse_state(lib_idx)
                .is_some_and(|state| state.replacement.is_some()),
            Some(GuiDestinationKind::Podcasts { lib_idx }) => self
                .app
                .audiobookshelf_browse_state(lib_idx)
                .is_some_and(|state| state.replacement.is_some()),
            Some(GuiDestinationKind::Feeds) => self.app.feeds_state().loading,
        }
    }
}

/// The Shows destination's refresh busy fact (design D7): any of the tree's
/// fetches — a series root, the Recent refetch, the Upcoming snapshot, or the
/// favourites.
fn shows_refreshing(app: &App, gui: &GuiClientState, lib_idx: usize) -> bool {
    favourites_refreshing(app, gui, lib_idx)
        || emby_aggregate::scope_members(app, gui, lib_idx)
            .iter()
            .any(|member| {
                app.emby_library_level(*member)
                    .is_some_and(|level| level.loading)
                    || app.emby_library_id(*member).is_some_and(|library_id| {
                        gui.shows_new_refreshing.contains(library_id)
                            || app.tv_upcoming_fetch_in_flight(library_id)
                    })
            })
}

/// Whether `lib_idx`'s favourites refetch is in flight (emby-favourites design
/// D6; change `library-summary-panel` design D4): the busy fact of the
/// favourites list every destination that paints one reports.
fn favourites_refreshing(app: &App, gui: &GuiClientState, lib_idx: usize) -> bool {
    app.emby_library_id(lib_idx)
        .is_some_and(|library_id| gui.favourites_refreshing.contains(library_id))
}

impl GuiCore {
    /// Refresh the active destination, keeping the rows it paints (design D7):
    /// `album_ids` are the open Music album rows the window paints in view, so
    /// their tracks reload in place. A session that presents no destination is
    /// an ignored command.
    pub(crate) fn refresh_gui_destination(&mut self, album_ids: &[String]) {
        let Some(mut kind) = self.gui_active_destination() else {
            super::log_ignored_library_command("refresh", format_args!("no destination is active"));
            return;
        };
        // An Emby destination's refresh also refetches the library catalog, so
        // a library added on the server joins the drop-down. The rebuild can
        // move library indices, so the destination resolves again afterwards.
        // A Subsonic destination names no Emby library, so its refresh never
        // rebuilds that catalog.
        if matches!(
            kind,
            GuiDestinationKind::Shows { .. } | GuiDestinationKind::Library { .. }
        ) || matches!(
            kind,
            GuiDestinationKind::Music { dest } if rebuilds_library_catalog(dest.service)
        ) {
            self.app.refresh_library_catalog();
            let Some(resolved) = self.gui_active_destination() else {
                return;
            };
            kind = resolved;
        }
        match kind {
            GuiDestinationKind::Home => self.app.refresh_home_content(),
            // The catalog reloads the whole catalog in place, so the bands, the
            // authors, and the pick the user made stay while the pages land
            // (spec `opds-book-browsing` *Refresh reloads the whole OPDS
            // catalog in place*).
            GuiDestinationKind::Books => self.app.opds_refresh_catalog(),
            GuiDestinationKind::Music { dest } => {
                refresh_music(&mut self.app, &mut self.gui, dest, album_ids);
            }
            GuiDestinationKind::Shows { lib_idx } => {
                refresh_shows(&mut self.app, &mut self.gui, lib_idx);
            }
            GuiDestinationKind::Library { lib_idx } => {
                if self.app.is_feed_home_video_library(lib_idx) {
                    // A feed-view library's rows come from the targets' own
                    // lists, so the refresh refetches the summary panel's lists,
                    // the open folder band's, and the root folder listing the
                    // closed bands read (design D7a; change
                    // `library-summary-panel` design D4).
                    self.refresh_gui_feed_group(lib_idx);
                } else {
                    for member in emby_aggregate::scope_members(&self.app, &self.gui, lib_idx) {
                        emby::refetch_emby_root_items(&mut self.app, &mut self.gui, member);
                    }
                    // The summary panel's `Favourites` tab refetches its own
                    // list in place, once per press, beside the root lists
                    // (change `library-summary-panel` design D4).
                    if super::emby_projection::summary::panel_offers_favourites(&self.app, lib_idx)
                    {
                        favourites::refetch_favourites(&mut self.app, &mut self.gui, lib_idx);
                    }
                }
            }
            // The Audiobookshelf destinations' root steps read the active
            // tab's browse state, and a collection command can name a library
            // the tab is not on, so both run under the driver's own guard.
            GuiDestinationKind::Audiobooks { lib_idx } => {
                if book_library_active(&self.app, lib_idx) {
                    self.app.audiobookshelf_book_refresh();
                } else {
                    log_inactive_audiobookshelf(lib_idx);
                }
            }
            GuiDestinationKind::Podcasts { lib_idx } => {
                if podcast_library_active(&self.app, lib_idx) {
                    // The show catalog refetches with the open group's own
                    // episodes alone (change `podcasts-grouped-tree-view`
                    // design D4).
                    super::podcasts::refresh_podcast_group(&mut self.app, &mut self.gui, lib_idx);
                } else {
                    log_inactive_audiobookshelf(lib_idx);
                }
            }
            GuiDestinationKind::Feeds => self.app.refresh_feeds(),
        }
    }
}

/// Refresh the Music destination (design D7; change `add-subsonic-service`
/// design D13): each selected collection's album list — a single library's
/// groups under the library's index, an aggregate's selected members under
/// each member's own index and library id (change `aggregate-libraries` design
/// D3) — then the tracks of each open album row the window paints in view. The
/// reload keeps the rows the destination holds until the reloaded ones land.
fn refresh_music(
    app: &mut App,
    gui: &mut GuiClientState,
    dest: MusicDestination,
    album_ids: &[String],
) {
    if gui.filesystem_folders_shown(dest) {
        super::filesystem_folders::refresh(app, dest);
        return;
    }
    for (store, key) in projection::music_source_keys(app, dest) {
        store::refetch_group_albums(app, gui, store, &key);
    }
    let Some(library) = dest.library_ref(app) else {
        return;
    };
    // A destination that names its own groups reloads that list too, so a
    // failed first read is retried by the user's refresh alone (change
    // `add-subsonic-service`, design D13).
    if super::aggregate::music_aggregate_members(app, dest).is_none() {
        app.music_refetch_groups(&library);
    }
    let members = super::aggregate::music_members(app, dest);
    for album_id in album_ids {
        let member =
            super::item_actions::member_holding_album(gui, &members, album_id).unwrap_or(dest);
        if let Some(member_library) = member.library_ref(app) {
            app.music_refetch_album_tracks(&member_library, album_id);
        }
    }
}

/// Refresh the Shows destination (design D7): the series roots' in-place
/// refresh and the open rows' stale marks, the flattened one-season rows'
/// own reload, and the Recent, Upcoming, and Favourites lists.
fn refresh_shows(app: &mut App, gui: &mut GuiClientState, lib_idx: usize) {
    for member in emby_aggregate::scope_members(app, gui, lib_idx) {
        app.refresh_lib(member);
        if let Some(library_id) = app.emby_library_id(member).map(str::to_string) {
            shows::refetch_shows_new(app, gui, library_id);
        }
        app.refetch_tv_upcoming_snapshot(member);
    }
    favourites::refetch_favourites(app, gui, lib_idx);
    mark_open_shows_rows_stale(app, gui, lib_idx);
    refetch_flattened_empty_seasons(app, gui, lib_idx);
    shows_open_loads::pump_shows_open_loads(app, gui);
}

/// Reload the series the tree flattens and no in-view report can name (design
/// D9): a series whose cached detail holds exactly one season, with that
/// season's episode list landed empty, paints no open control (spec "A series
/// whose one season is known to hold no episode SHALL show no open control"),
/// so its row is never open and never reported. Nothing else would reload it,
/// and a second season or a new episode would never appear, so the refresh
/// reloads the detail and that season itself.
fn refetch_flattened_empty_seasons(app: &mut App, gui: &GuiClientState, lib_idx: usize) {
    for (series_id, season_id) in flattened_empty_seasons(app, gui, lib_idx) {
        app.mark_series_detail_stale(&series_id);
        app.mark_series_season_stale(&series_id, &season_id);
        app.refetch_series_detail(&series_id);
        app.refetch_series_season_episodes(series_id, season_id);
    }
}

/// The `(series_id, season_id)` pairs a Shows refresh reloads with no report:
/// each series of `lib_idx` whose cached detail holds exactly one season whose
/// episode list landed empty. A season whose list has not landed, and a series
/// whose detail holds another season, names nothing, because neither is the
/// flattened row the refresh cannot reach.
fn flattened_empty_seasons(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
) -> Vec<(String, String)> {
    emby_aggregate::scope_members(app, gui, lib_idx)
        .into_iter()
        .filter_map(|member| app.emby_library_level(member))
        .flat_map(|level| level.items.iter())
        .filter(|item| item.item_type == "Series")
        .filter_map(|item| {
            let detail = app.series_detail(&item.id)?;
            let [season] = detail.seasons.as_slice() else {
                return None;
            };
            let episodes = detail.episodes.get(&season.id)?;
            episodes
                .is_empty()
                .then(|| (item.id.clone(), season.id.clone()))
        })
        .collect()
}

/// Mark the open Shows rows the last in-view report names stale (design D7,
/// D9): their children reload in place, and a series the report does not name
/// starts no load. A report for another library describes a list this one does
/// not paint, so it marks nothing.
fn mark_open_shows_rows_stale(app: &mut App, gui: &GuiClientState, lib_idx: usize) {
    let Some(report) = gui
        .shows_open_in_view
        .as_ref()
        .filter(|report| report.lib_idx == lib_idx)
    else {
        return;
    };
    for series_id in &report.series {
        app.mark_series_detail_stale(series_id);
    }
    for (series_id, season_id) in &report.seasons {
        app.mark_series_season_stale(series_id, season_id);
    }
}

/// Whether `lib_idx` is an Audiobooks book library the active tab is on: the
/// guard the destination driver's Audiobooks arm holds.
fn book_library_active(app: &App, lib_idx: usize) -> bool {
    app.active_audiobookshelf_library_index() == Some(lib_idx)
        && super::audiobooks::abs_book_library(app, lib_idx)
}

/// Whether `lib_idx` is a Podcasts library the active tab is on: the guard the
/// destination driver's Podcasts arm holds.
fn podcast_library_active(app: &App, lib_idx: usize) -> bool {
    app.active_audiobookshelf_library_index() == Some(lib_idx)
        && super::podcasts::podcast_library(app, lib_idx)
}

/// Log a refresh of an Audiobookshelf library the active tab is not on: the
/// guard kept it from running.
fn log_inactive_audiobookshelf(lib_idx: usize) {
    super::log_ignored_library_command(
        "refresh",
        format_args!("the Audiobookshelf library {lib_idx} is not the active tab"),
    );
}

/// Whether a Music destination's refresh also rebuilds the Emby library
/// catalog: only an Emby library names one.
fn rebuilds_library_catalog(service: MusicService) -> bool {
    match service {
        MusicService::Emby => true,
        MusicService::Subsonic | MusicService::Filesystem => false,
    }
}
