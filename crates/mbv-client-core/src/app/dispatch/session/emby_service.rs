use crate::app::dispatch::notify::ToastSeverity;
use crate::app::{App, LibEvent, ModelContentEvent};
use mbv_core::service_runtime::SetupGeneration;
use mbv_queue::{QueueItem, ServiceKind};

impl App {
    fn restore_emby_setup(setup: Option<&mbv_config::EmbySetup>, token: Option<&str>) {
        match (setup, token) {
            (Some(setup), Some(token)) => {
                let _ = mbv_config::persist_emby_setup_and_secret(setup, token);
            }
            (Some(setup), None) => {
                let _ = mbv_config::save_emby_setup(setup);
            }
            (None, _) => {}
        }
    }

    fn clear_emby_memory(&mut self) {
        let active_index = self.player.status_snapshot().current_idx;
        let active_is_feed = self
            .playback_queue()
            .item_at(active_index)
            .is_some_and(|item| matches!(item, QueueItem::Feed(_)));
        if !active_is_feed {
            self.player.stop();
        }
        self.remove_queue_slots_where(QueueItem::is_emby);
        self.queue_dirty = false;
        self.queue_undo_stack.clear();
        self.remote_queue_undo_stack.clear();
        self.pending_delete_slot = None;
        self.pending_delete_selection = None;
        self.next_up_item = None;
        // Home content is stored on the App (row 6.1): clearing it is
        // delivered through lib_tx; the shell wipes `home_content` (items, cursor,
        // latest — the `loading` flag is intentionally left alone, matching
        // the legacy clear) and re-projects.
        let _ = self.channels.lib_tx.send(LibEvent::ModelContent(
            ModelContentEvent::HomeContentCleared,
        ));
        self.libs.clear();
        self.sessions.clear();
        self.playlists.clear();
        self.playlists_open = None;
        self.playlists_open_items.clear();
        self.library_route_cache.clear();
        self.library_routes.clear();
        // The album-artist cache and its level fills key by `MusicKey`, so
        // Subsonic's rows share them: only Emby's go, as `clear_subsonic_catalog`
        // keeps only Emby's (change `add-subsonic-service`, design D7).
        self.album_artist_cache
            .retain(|key, _| key.service != ServiceKind::Emby);
        self.artist_name_item_ids.clear();
        self.artist_name_lookups.clear();
        self.album_artist_levels
            .retain(|key, _| key.service != ServiceKind::Emby);
        self.pending_level_artist_warmups
            .retain(|(library, _)| library.service != ServiceKind::Emby);
        self.level_artist_warmups_in_flight
            .retain(|key| key.service != ServiceKind::Emby);
        self.album_tracks_cache.clear();
        self.album_tracks_loading.clear();
        self.album_tracks_failed.clear();
        self.pending_album_track_fetches.clear();
        self.album_track_fetches_in_flight.clear();
        self.series_detail_cache.clear();
        self.series_detail_loading.clear();
        self.series_detail_fetches_in_flight.clear();
        self.series_detail_stale.clear();
        self.series_season_loading.clear();
        self.series_season_stale.clear();
        self.pending_series_season_expansions.clear();
        // The shell's protocol store drops what this cleared at its next
        // drain (`Model::prune_image_protocols`): encodings never outlive
        // their cache entry (invariant 38), so no record is needed here.
        self.images.clear_session_image_work();
        self.library_position_state = mbv_queue::LibraryPositionState::default();
        self.active_route = None;
        self.direct_remote_connected = false;
        self.direct_remote_label = None;
        self.direct_remote_session_id = None;
        self.ws_send_tx = None;
        self.emby_runtime.committed = None;
        let mut config = self.config.lock().unwrap();
        config.emby_setup = None;
        config.server_url.clear();
        config.username.clear();
        config.password.clear();
        config.api_key.clear();
        config.library_routes.clear();
    }

    /// Write the Library layout a Save carried to `[emby.music]` and adopt it
    /// as the shape every Emby Music library browses by (change
    /// `unify-service-setup-lifecycle`, design D9; spec
    /// `service-library-config`). A failed write keeps the shape that was in
    /// force and reports it in a toast.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned, as
    /// every core reader of it already does.
    pub(in crate::app) fn commit_emby_layout(&mut self, levels: Vec<String>) {
        let (previous, snapshot) = {
            let mut config = self.config.lock().unwrap();
            let previous = std::mem::replace(&mut config.music_levels, levels);
            (previous, config.clone())
        };
        if let Err(error) = mbv_config::save_config_settings(&snapshot) {
            self.config.lock().unwrap().music_levels = previous;
            self.flash(
                format!("Could not save the Emby library layout: {error}"),
                ToastSeverity::Warning,
            );
            return;
        }
        if previous != snapshot.music_levels {
            self.apply_emby_layout(snapshot.music_levels);
        }
    }

    /// Adopt `levels` as the Emby Music shape and drop what the old shape
    /// listed: every Music library's browse levels, its album index, and the
    /// Emby artist levels the warm-up filled, so the next load lists into the
    /// new shape. The other Services' levels stay, as
    /// `clear_subsonic_listings` keeps Emby's.
    fn apply_emby_layout(&mut self, levels: Vec<String>) {
        self.music_levels = levels;
        for lib_idx in 0..self.libs.len() {
            if self.libs[lib_idx].library.collection_type != "music" {
                continue;
            }
            self.libs[lib_idx].nav_stack.clear();
            let library_id = self.libs[lib_idx].library.id.clone();
            self.album_indexes.remove(&library_id);
        }
        self.album_artist_cache
            .retain(|key, _| key.service != ServiceKind::Emby);
        self.album_artist_levels
            .retain(|key, _| key.service != ServiceKind::Emby);
        self.pending_level_artist_warmups
            .retain(|(library, _)| library.service != ServiceKind::Emby);
        self.level_artist_warmups_in_flight
            .retain(|key| key.service != ServiceKind::Emby);
    }

    pub(in crate::app) fn remove_emby_confirmed(&mut self) {
        let old_setup = self.config.lock().unwrap().emby_setup.clone();
        let old_token = mbv_config::load_service_secret(ServiceKind::Emby);
        if let Err(error) = mbv_config::remove_emby_setup_and_secret() {
            Self::restore_emby_setup(old_setup.as_ref(), old_token.as_deref());
            self.flash(
                format!("Could not remove Emby safely: {error}"),
                ToastSeverity::Error,
            );
            return;
        }
        self.clear_emby_memory();
        self.emby_runtime.remove_setup();
        // The confirmed removal dropped the saved setup, so the window refills
        // the fields it typed into (design D4).
        self.setup.emby_saved_count += 1;
        self.flash(
            "Emby removed; Feeds remain available".into(),
            ToastSeverity::Success,
        );
    }

    /// Commit `candidate` over a committed setup of a different server: the
    /// save the user pressed is the whole answer, so the previous server's
    /// state and credential go with it and no confirmation stands in between
    /// (spec `service-management`).
    pub(in crate::app) fn replace_emby_setup(
        &mut self,
        generation: SetupGeneration,
        candidate: crate::app::dispatch::session::service_startup::Startup,
        start_network: bool,
        levels: Option<Vec<String>>,
    ) {
        if !self.emby_runtime.accepts(generation) {
            return;
        }
        let old_setup = self.config.lock().unwrap().emby_setup.clone();
        let old_token = mbv_config::load_service_secret(ServiceKind::Emby);
        let replacement = candidate.setup.clone();
        let token = candidate.client.token.clone();
        let result = mbv_config::remove_emby_setup_and_secret()
            .and_then(|()| mbv_config::persist_emby_setup_and_secret(&replacement, &token));
        if let Err(error) = result {
            Self::restore_emby_setup(old_setup.as_ref(), old_token.as_deref());
            self.flash(
                format!("Could not replace Emby safely: {error}"),
                ToastSeverity::Error,
            );
            return;
        }
        self.clear_emby_memory();
        // The Save's Library layout lands with the setup it was saved beside
        // and before the post-Ready step rebuilds the library tabs (change
        // `unify-service-setup-lifecycle`, design D9).
        if let Some(levels) = levels {
            self.commit_emby_layout(levels);
        }
        // The replacement reaches Ready through the same one post-Ready step a
        // launch and a first setup use (design D1), with no restart and no
        // second credential check.
        let content =
            self.start_emby_after_ready(candidate.client, candidate.bootstrap, start_network);
        // The App-internal confirm path cannot run the shell's
        // assignment; deliver the freshly bootstrapped content through
        // lib_tx (the `clear_emby_memory` above already queued
        // `HomeContentCleared`, so the drain sees the wipe first, then this
        // full snapshot). The merge input is empty because the clear just
        // wiped the pills (task 5.3d).
        let _ = self.channels.lib_tx.send(LibEvent::ModelContent(
            ModelContentEvent::HomeContentRefreshed(Box::new(content)),
        ));
        let mut config = self.config.lock().unwrap();
        config.emby_setup = Some(replacement.clone());
        config.server_url.clone_from(&replacement.server_url);
        config.username.clear();
        config.password.clear();
        config.api_key.clear();
        drop(config);
        // The confirmed replacement saved a new setup, so the window refills
        // the fields it typed into (design D4).
        self.setup.emby_saved_count += 1;
        self.flash("Emby replaced and ready".into(), ToastSeverity::Success);
    }
}
