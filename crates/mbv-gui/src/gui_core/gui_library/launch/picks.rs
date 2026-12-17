//! Per-list selected-item persistence and restore for [`GuiLaunchState`]: every
//! GUI list (Home, Feeds, Music — both album and artist page, Shows, plain and
//! feed-view Emby libraries including Favourites, Audiobooks, Podcasts, and the
//! Playlists screen) saves and restores its selected item by stable identity.

use mbv_config::{GuiLaunchListPick, GuiLaunchPickScope, GuiLaunchState, TabIdentity};
use mbv_queue::ServiceKind;

use super::destinations::{destination_identity, presented_destinations};
use super::{GuiCore, LaunchDestination};
use crate::gui_core::gui_library::home::GuiHomeRowId;
use crate::gui_core::gui_library::music::{
    GuiMusicArtistPagePick, album_row_id, artist_row_id, in_collection, parse_artist_row_id,
    row_in_collection,
};
use crate::gui_core::gui_library::podcasts_projection::saved_row;
use crate::gui_core::gui_library::shows_projection::keys::{ShowsPick, row_pick};
use crate::gui_core::gui_library::tabs::{GuiDestinationKind, MusicDestination};
use crate::gui_core::gui_library::tv::GuiTvSectionSeed;

impl GuiCore {
    /// Collect the persisted selected item of every list in the GUI, plus any
    /// retained picks for destinations whose catalog has not landed yet.
    pub(super) fn gui_launch_picks(&self) -> Vec<GuiLaunchListPick> {
        let mut picks = Vec::new();
        if let Some(row) = self.gui.home_selection.saved() {
            picks.push(GuiLaunchListPick {
                destination: TabIdentity::Home,
                scope: GuiLaunchPickScope::Primary,
                item_key: row.row_key(),
            });
        }
        if let Some(entry) = self.gui.feeds_selection.picked_entry.saved() {
            picks.push(GuiLaunchListPick {
                destination: TabIdentity::Feeds,
                scope: GuiLaunchPickScope::Primary,
                item_key: entry.clone(),
            });
        }
        let presented = presented_destinations(&self.app);
        let mut presented_ids = vec![TabIdentity::Home, TabIdentity::Feeds];
        for kind in presented {
            let Some(destination) = destination_identity(&self.app, kind) else {
                continue;
            };
            presented_ids.push(destination.clone());
            self.push_destination_picks(kind, &destination, &mut picks);
        }
        // Carry forward Favourites picks keyed by Emby library id whose library
        // is not yet presented in this session.
        for (library_id, pick) in &self.gui.favourites_picks {
            let Some(item_key) = pick.saved() else {
                continue;
            };
            let destination = TabIdentity::ServiceLibrary {
                kind: ServiceKind::Emby,
                library_id: library_id.clone(),
            };
            if !has_pick(&picks, &destination, GuiLaunchPickScope::Favourites) {
                picks.push(GuiLaunchListPick {
                    destination,
                    scope: GuiLaunchPickScope::Favourites,
                    item_key: item_key.clone(),
                });
            }
        }
        // Preserve retained picks for destinations not currently presented
        // (e.g. an offline or still-connecting Service) so saving on change
        // never drops another Service's saved pick.
        for retained in &self.gui.retained_launch_picks {
            if !presented_ids.contains(&retained.destination)
                && !has_pick(&picks, &retained.destination, retained.scope)
            {
                picks.push(retained.clone());
            }
        }
        picks
    }

    /// Append the live picks of one presented destination.
    fn push_destination_picks(
        &self,
        kind: GuiDestinationKind,
        destination: &TabIdentity,
        picks: &mut Vec<GuiLaunchListPick>,
    ) {
        match kind {
            GuiDestinationKind::Home | GuiDestinationKind::Feeds => {}
            GuiDestinationKind::Music { dest } => {
                if let Some(item_key) = self.music_saved_pick_key(dest) {
                    picks.push(GuiLaunchListPick {
                        destination: destination.clone(),
                        scope: GuiLaunchPickScope::Primary,
                        item_key,
                    });
                }
            }
            GuiDestinationKind::Shows { lib_idx } => {
                if let Some(row) = self
                    .gui
                    .tv_shows
                    .get(&lib_idx)
                    .and_then(|selection| selection.row.saved())
                {
                    picks.push(GuiLaunchListPick {
                        destination: destination.clone(),
                        scope: GuiLaunchPickScope::Primary,
                        item_key: row.clone(),
                    });
                }
            }
            GuiDestinationKind::Library { lib_idx } => {
                if let Some(item_key) = self
                    .gui
                    .emby_libs
                    .get(&lib_idx)
                    .and_then(|selection| selection.picked_row.saved())
                {
                    picks.push(GuiLaunchListPick {
                        destination: destination.clone(),
                        scope: GuiLaunchPickScope::Primary,
                        item_key: item_key.clone(),
                    });
                }
                if let Some(library_id) = self.app.emby_library_id(lib_idx)
                    && let Some(item_key) = self
                        .gui
                        .favourites_picks
                        .get(library_id)
                        .and_then(|pick| pick.saved())
                {
                    picks.push(GuiLaunchListPick {
                        destination: destination.clone(),
                        scope: GuiLaunchPickScope::Favourites,
                        item_key: item_key.clone(),
                    });
                }
            }
            GuiDestinationKind::Audiobooks { lib_idx } => {
                if let Some(book_id) = self
                    .gui
                    .abs_libs
                    .get(&lib_idx)
                    .and_then(|selection| selection.picked_book.saved())
                {
                    picks.push(GuiLaunchListPick {
                        destination: destination.clone(),
                        scope: GuiLaunchPickScope::Primary,
                        item_key: book_id.clone(),
                    });
                }
            }
            GuiDestinationKind::Podcasts { lib_idx } => {
                // The branch-scoped row key is the pick (change
                // `podcasts-grouped-tree-view` design D3, D5), so a restart
                // marks the row the user selected, under its own band.
                if let Some(row) = self
                    .gui
                    .podcast_libs
                    .get(&lib_idx)
                    .and_then(|selection| selection.picked_row.saved())
                {
                    picks.push(GuiLaunchListPick {
                        destination: destination.clone(),
                        scope: GuiLaunchPickScope::Primary,
                        item_key: row.clone(),
                    });
                }
            }
        }
    }

    /// The stable pick key for a Music destination: its artist page pick when
    /// one is active, else its kept album.
    fn music_saved_pick_key(&self, dest: MusicDestination) -> Option<String> {
        if let Some(page) = self
            .gui
            .music_artist_pages
            .get(&dest)
            .and_then(|pick| pick.saved())
        {
            return Some(in_collection(
                &page.collection,
                &artist_row_id(&page.artist_key),
            ));
        }
        let album_id = self
            .gui
            .music_kept_albums
            .get(&dest)
            .and_then(|pick| pick.saved())
            .or_else(|| self.gui.music_launch_albums.get(&dest)?.first())?;
        Some(album_row_id(album_id))
    }

    /// Install the launch picks that do not depend on a Service library catalog
    /// (Home, Feeds, Emby Favourites by library id, and Playlists), and retain
    /// the raw saved collections and picks for destinations whose catalog may
    /// not land in this session.
    pub(super) fn restore_immediate_launch_picks(&mut self, state: &GuiLaunchState) {
        if self.gui.retained_launch_collections.is_empty() && !state.collections.is_empty() {
            self.gui
                .retained_launch_collections
                .clone_from(&state.collections);
        }
        if self.gui.retained_launch_picks.is_empty() && !state.picks.is_empty() {
            self.gui.retained_launch_picks.clone_from(&state.picks);
        }
        if self.gui.playlists_pick.saved().is_none()
            && let Some(key) = state.playlists_pick.as_ref()
        {
            self.gui.playlists_pick.set(key.clone());
        }
        for pick in &state.picks {
            match (&pick.destination, pick.scope) {
                (TabIdentity::Home, GuiLaunchPickScope::Primary) => {
                    if self.gui.home_selection.saved().is_none()
                        && let Some(row) = GuiHomeRowId::from_row_key(&pick.item_key)
                    {
                        self.gui.home_selection.set(row);
                    }
                }
                (TabIdentity::Feeds, GuiLaunchPickScope::Primary) => {
                    if self.gui.feeds_selection.picked_entry.saved().is_none() {
                        self.gui
                            .feeds_selection
                            .picked_entry
                            .set(pick.item_key.clone());
                    }
                }
                (
                    TabIdentity::ServiceLibrary {
                        kind: ServiceKind::Emby,
                        library_id,
                    },
                    GuiLaunchPickScope::Favourites,
                ) => {
                    let slot = self
                        .gui
                        .favourites_picks
                        .entry(library_id.clone())
                        .or_default();
                    if slot.saved().is_none() {
                        slot.set(pick.item_key.clone());
                    }
                }
                _ => {}
            }
        }
    }

    /// Restore one catalog-backed list pick. Returns `false` while its Service
    /// catalog can still land so the caller retries.
    pub(super) fn restore_gui_launch_pick(&mut self, pick: &GuiLaunchListPick) -> bool {
        if matches!(pick.destination, TabIdentity::Home | TabIdentity::Feeds)
            || pick.scope == GuiLaunchPickScope::Favourites
        {
            return true;
        }
        let kind = match self.launch_destination(&pick.destination) {
            LaunchDestination::Open(kind) => kind,
            LaunchDestination::Pending => return false,
            LaunchDestination::Unmatched => return true,
        };
        match kind {
            GuiDestinationKind::Home | GuiDestinationKind::Feeds => {}
            GuiDestinationKind::Music { dest } => {
                self.restore_music_pick(dest, &pick.item_key);
            }
            GuiDestinationKind::Shows { lib_idx } => {
                self.restore_shows_pick(lib_idx, &pick.item_key);
            }
            GuiDestinationKind::Library { lib_idx } => {
                let slot = self.gui.emby_libs.entry(lib_idx).or_default();
                if slot.picked_row.saved().is_none() {
                    slot.picked_row.set(pick.item_key.clone());
                }
            }
            GuiDestinationKind::Audiobooks { lib_idx } => {
                let slot = self.gui.abs_libs.entry(lib_idx).or_default();
                if slot.picked_book.saved().is_none() {
                    slot.picked_book.set(pick.item_key.clone());
                }
            }
            GuiDestinationKind::Podcasts { lib_idx } => {
                let slot = self.gui.podcast_libs.entry(lib_idx).or_default();
                if slot.picked_row.saved().is_none()
                    && let Some(row) = saved_row(&pick.item_key)
                {
                    slot.picked_row.set(row);
                }
            }
        }
        true
    }

    /// Restore a saved Music album or artist page pick unless the session
    /// already picked one.
    fn restore_music_pick(&mut self, dest: MusicDestination, item_key: &str) {
        if self.gui.music_kept_albums.contains_key(&dest)
            || self.gui.music_artist_pages.contains_key(&dest)
        {
            return;
        }
        if let Some(album_id) = item_key.strip_prefix("album:") {
            self.gui
                .music_kept_albums
                .entry(dest)
                .or_default()
                .set(album_id.to_owned());
            return;
        }
        let (collection, row_id) = row_in_collection(item_key);
        if let Some(artist_key) = parse_artist_row_id(row_id) {
            self.gui
                .music_artist_pages
                .entry(dest)
                .or_default()
                .set(GuiMusicArtistPagePick {
                    collection: collection.to_owned(),
                    artist_key,
                });
        }
    }

    /// Restore a saved Shows row pick (series, season, Recent episode, or
    /// favourite episode) unless the session already picked one.
    fn restore_shows_pick(&mut self, lib_idx: usize, item_key: &str) {
        if self.gui.tv_shows.contains_key(&lib_idx) {
            return;
        }
        let Some(parsed) = row_pick(item_key) else {
            return;
        };
        let entry = self.gui.tv_shows.entry(lib_idx).or_default();
        match parsed {
            ShowsPick::Series(series_id) => {
                entry.series_id.set(series_id.to_owned());
                entry.row.set(item_key.to_owned());
            }
            ShowsPick::Season {
                series_id,
                season_id,
            } => {
                entry.series_id.set(series_id.to_owned());
                entry.row.set(item_key.to_owned());
                entry.section_seed = Some(GuiTvSectionSeed {
                    series_id: series_id.to_owned(),
                    season_id: season_id.to_owned(),
                    press: 1,
                });
            }
            ShowsPick::Recent(_) | ShowsPick::FavouriteEpisode(_) => {
                entry.row.set(item_key.to_owned());
            }
        }
    }
}

/// Whether `picks` already holds an entry for `(destination, scope)`.
fn has_pick(
    picks: &[GuiLaunchListPick],
    destination: &TabIdentity,
    scope: GuiLaunchPickScope,
) -> bool {
    picks
        .iter()
        .any(|pick| &pick.destination == destination && pick.scope == scope)
}
