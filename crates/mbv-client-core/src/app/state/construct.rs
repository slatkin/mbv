use crate::app::state::app_struct::{FilesystemMusic, SubsonicMusicCache};
use crate::app::state::playback::HomeContent;
use crate::app::state::service_setup::FilesystemMusicReads;
use crate::app::{App, AppInit, spawn_waking_relay};
use indexmap::IndexMap;
use mbv_ui_model::layout::LEFT_WIDTH_DEFAULT;
use mbv_ui_model::settings::{PanelFocus, PanelMode};
use mbv_ui_model::tab_selection::TabSelection;
use std::sync::mpsc;
use std::time::{Duration, Instant};

mod remote;

fn list_pane_width_from_prefs(prefs: &serde_json::Value) -> Option<u16> {
    prefs["list_pane_width"]
        .as_u64()
        .and_then(|value| u16::try_from(value).ok())
}

fn visual_slot_hidden_from_prefs(prefs: &serde_json::Value) -> bool {
    prefs["visual_slot_hidden"].as_bool().unwrap_or(false)
}

/// Load the legacy per-library position document with its pill fields
/// cleared. The document is a startup migration reader only — it is never
/// written — so its letter-filter, TV content mode, and feed-group fields
/// would otherwise resurrect a pill from an old run forever. Pill choices
/// are session memory; restart always resolves the destination's default.
fn load_position_state_without_pills() -> mbv_queue::LibraryPositionState {
    let mut state = crate::app::config::load_library_position_state();
    for position in state.libraries.values_mut() {
        position.feed_selected_group = 0;
        for level in &mut position.levels {
            level.letter_filter_index = None;
            level.tv_content_mode = None;
        }
    }
    state
}

fn detached_socket_rx() -> mpsc::Receiver<mbv_audiobookshelf::socket::SocketEvent> {
    let (_, rx) = mpsc::channel();
    rx
}

impl App {
    #[expect(
        clippy::too_many_lines,
        reason = "App construction explicitly initializes heterogeneous fields after extracting four owned seams"
    )]
    pub(in crate::app) fn build(init: AppInit) -> Self {
        // Must run before `load_prefs()`: the guard redirects `config_dir()`/
        // `state_dir()` to an isolated tmpdir, and `load_prefs()` resolves
        // its path through that same lookup. Installing the guard after
        // reading prefs left tests reading (and initializing state from)
        // the real on-disk prefs.json instead of a fresh one. The `test`
        // feature installs it too: a dependent crate's test build (a GUI
        // Client program) compiles this crate without `cfg(test)`.
        #[cfg(any(test, feature = "test"))]
        let test_state_dir_guard = crate::app::config::TestStateDirGuard::new_if_unset();
        let prefs = Self::load_prefs();
        let setup = crate::app::state::service_setup::ServiceSetup::new();
        // The Owner-snapshot link relays share this wake handle (design D7
        // of `extract-client-core`); `ClientCore` adopts it so a Client's
        // installed waker reaches every relay, including the one below.
        let client_waker = crate::app::ClientWaker::new();
        // Design D2 of `expand-global-search-services`: each Global Search
        // worker answers on the search channel, so a landed Service's hits
        // wake the Client the way the Player's events below do instead of
        // waiting out the idle cadence.
        let channels = init.channels.with_waking_search(&client_waker);
        let mut app = App {
            snapclient_setup_signal: Box::new(|revision| {
                mbv_remote_player::signal_local_snapclient_setup(revision)
                    .map_err(|error| error.to_string())
            }),
            subsonic_setup_signal: Box::new(|revision| {
                mbv_remote_player::signal_local_daemon_service_setup(
                    mbv_queue::ServiceKind::Subsonic,
                    revision,
                )
                .map_err(|error| error.to_string())
            }),
            subsonic_setup_validation: Box::new(
                crate::app::dispatch::session::service_startup::start_subsonic_setup,
            ),
            subsonic_setup_test: Box::new(
                crate::app::dispatch::session::service_startup::start_subsonic_setup_test,
            ),
            subsonic_folder_load: Box::new(
                crate::app::dispatch::session::service_startup::start_subsonic_folder_load,
            ),
            filesystem_setup_signal: Box::new(|revision| {
                mbv_remote_player::signal_local_daemon_service_setup(
                    mbv_queue::ServiceKind::Filesystem,
                    revision,
                )
                .map_err(|error| error.to_string())
            }),
            filesystem_folder_read: Box::new(
                crate::app::dispatch::session::service_startup::start_filesystem_folder_read,
            ),
            opds_setup_validation: Box::new(
                crate::app::dispatch::session::service_startup::start_opds_setup,
            ),
            opds_setup_test: Box::new(
                crate::app::dispatch::session::service_startup::start_opds_setup_test,
            ),
            snapcast_setup_validation: Box::new(
                crate::app::dispatch::session::service_startup::start_snapcast_validation,
            ),
            emby_setup_test: Box::new(
                crate::app::dispatch::session::service_startup::start_emby_setup_test,
            ),
            audiobookshelf_setup_test: Box::new(
                crate::app::dispatch::session::service_startup::start_audiobookshelf_setup_test,
            ),
            snapcast_setup_test: Box::new(
                crate::app::dispatch::session::service_startup::start_snapcast_setup_test,
            ),
            #[cfg(any(test, feature = "test"))]
            _test_state_dir_guard: test_state_dir_guard,
            #[cfg(any(test, feature = "test"))]
            cast_discovery_starts: 0,
            config: init.config,
            emby_runtime: init.emby_runtime,
            audiobookshelf_runtime: init.audiobookshelf_runtime,
            snapcast_runtime: init.snapcast_runtime,
            subsonic_runtime: init.subsonic_runtime,
            opds_runtime: init.opds_runtime,
            filesystem_runtime: init.filesystem_runtime,
            setup,
            channels,
            inbox: init.inbox,
            audiobookshelf_libraries: Vec::new(),
            audiobookshelf_shelf_cache: std::collections::HashMap::new(),
            tv_upcoming_snapshots: std::collections::HashMap::new(),
            tv_upcoming_fetches: std::collections::HashMap::new(),
            audiobookshelf_browse: Vec::new(),
            audiobookshelf_book_browse: Vec::new(),
            opds_catalog: crate::app::state::opds_catalog::OpdsCatalogState::default(),
            opds_library: crate::app::state::opds_library::OpdsLibraryState::default(),
            player: init.player,
            client_waker: client_waker.clone(),
            library_fetch_events: crate::app::state::library_fetch_events::LibraryFetchEvents::new(
                client_waker.clone(),
            ),
            owner_exe: None,
            player_rx: spawn_waking_relay(init.player_rx, client_waker),
            deferred_player_events: std::collections::VecDeque::new(),
            deferred_home_events: std::collections::VecDeque::new(),
            ws_rx: init.ws_rx,
            transport_rx: init.transport_rx,
            ws_send_tx: init.ws_send_tx,
            audiobookshelf_socket_rx: init.audiobookshelf_socket_rx,
            audiobookshelf_socket_tx: init.audiobookshelf_socket_tx,
            audiobookshelf_socket_generation: init.audiobookshelf_socket_generation,
            local_view: init.local_view,
            remote_view: init.remote_view,
            named_queues: crate::app::state::named_queues::NamedQueueList::default(),
            shown_entry: None,
            shown_resting: None,
            pending_new_queue: None,
            pending_named_queue_ops: std::collections::HashSet::new(),
            pending_queue_rename: None,
            system_notifications: init.system_notifications,
            images: mbv_images::cache::ImageCache::new(
                init.image_cache_size,
                init.image_protocol,
                init.image_protocol_enabled,
                init.card_image_tx,
                init.card_image_rx,
            ),
            configured_protocol_suffix: "halfblock",
            pending_protocol_encodes: std::collections::VecDeque::new(),
            pending_protocol_clears: Vec::new(),
            halfblock_configured: false,
            image_pickers_ready: false,
            image_font_size: (10, 20),
            active_image_font_size: (10, 20),
            image_decode: init.image_decode,
            library_position_state: load_position_state_without_pills(),
            hidden_libraries: init.hidden_libraries,
            library_routes: init.library_routes,
            music_levels: init.music_levels,
            album_only_music_libraries: std::collections::HashSet::new(),
            album_indexes: std::collections::HashMap::new(),
            use_nerd_fonts: init.use_nerd_fonts,
            indicator_style: init.indicator_style,
            libs: Vec::new(),
            toasts: crate::app::state::toasts::ToastList::default(),
            left_panel_area: mbv_ui_model::geom::Rect::default(),
            single_panel: false,
            user_play_epoch: 0,
            accent_custom: None,

            pending_overlay: None,
            pending_exit_message: None,
            pending_delete_slot: None,
            pending_delete_selection: None,
            queue_undo_stack: Vec::new(),
            remote_queue_undo_stack: Vec::new(),
            pending_queue_cursor_reanchor: None,
            pending_queue_surface_reset: false,
            last_queue_projection: None,
            pending_queue_transfer: None,
            next_up_item: None,
            // #361: read the new prefs key, falling back to the pre-#361 one
            // for one release. `power_focus`/`power_left_tab`/`power_left_width`
            // on disk are renamed to `panel_focus`/`library_tab`/`queue_column_width`;
            // this fallback can be deleted a release after that lands.
            panel_focus: PanelFocus::from_pref(
                prefs["panel_focus"]
                    .as_str()
                    .or_else(|| prefs["power_focus"].as_str()),
            ),
            tab: TabSelection::Home,
            queue_column_width: prefs["queue_column_width"]
                .as_u64()
                .or_else(|| prefs["power_left_width"].as_u64())
                .map_or(LEFT_WIDTH_DEFAULT, |value| {
                    u16::try_from(value)
                        .unwrap_or(u16::MAX)
                        .max(LEFT_WIDTH_DEFAULT)
                }),
            list_pane_width: list_pane_width_from_prefs(&prefs),
            visual_slot_hidden: visual_slot_hidden_from_prefs(&prefs),
            panel_mode: PanelMode::default(),
            // The GUI Client sets this before its first step; a TUI Client
            // keeps the terminal-cell panel rules and the visual-slot
            // controls.
            client_capabilities:
                crate::app::state::client_capabilities::ClientCapabilities::default(),
            // Mini view always starts on the queue panel; not persisted.
            mini_view_focus: PanelFocus::Queue,
            letter_pills: true,
            pending_navigate_tab_switch: None,
            pending_series_landing: None,
            pending_series_handoff: None,
            pending_track_selection: None,
            ui_volume: prefs["ui_volume"].as_u64().unwrap_or(100).min(200) as u8,
            pre_mute_volume: prefs["pre_mute_volume"]
                .as_u64()
                .map(|value| u8::try_from(value).unwrap_or(u8::MAX)),
            mute_on: prefs["mute_on"].as_bool().unwrap_or(false),
            mute_reconcile: None,
            // Visualizer selection is session-local; every launch starts on
            // artwork so a stale visualizer choice never blanks the card.
            visualizer_enabled: false,
            visualizer_failed: false,
            visualizer: None,
            visualizer_window: mbv_visualizer::StereoSampleWindow::default(),
            visualizer_glyph: init.visualizer_glyph,
            // The local Owner sends its output-device state on the handshake
            // and on every change (design D7 of `output-priority`).
            audio_output_state: None,
            queue_card_projection: mbv_ui_model::playback::QueueCardProjection::default(),
            title_log_gate: crate::app::state::projection::card::artwork::TitleLogGate::default(),
            dim_backdrop_active: false,
            settings_destination: mbv_ui_model::settings::SettingsDestination::Main,
            settings_save_at: None,
            feeds_manage: None,
            mouse_capture_pending: None,
            confirm_logout: false,
            notif_failed: false,
            sessions: Vec::new(),
            cast_receivers: Vec::new(),
            panel_targets: Vec::new(),
            pending_playback_target_refresh: false,
            sessions_loading: false,
            cast_discovery_loading: false,
            playlists: Vec::new(),
            playlists_loading: false,
            playlists_open: None,
            playlists_open_items: Vec::new(),
            playlists_open_loading: false,
            queue_dirty: false,
            pending_owner_source_update: None,
            queue_deferrals: crate::app::QueueDeferrals::default(),
            last_keepalive: Instant::now(),
            last_capabilities: Instant::now(),
            playback_output: None,
            queue_epoch: crate::app::state::queue_owner::QueueEpoch::default(),
            playlist_mutations: std::collections::HashMap::new(),
            next_playlist_mutation: 1,
            direct_remote_connected: false,
            direct_remote_label: None,
            direct_remote_session_id: None,
            suspended_local: None,
            local_owner_connections: 0,
            window_video: crate::app::WindowVideoState::default(),
            focus_window_request: None,
            active_route: None,
            left_remote_this_run: false,
            pending_emby_auto_reconnect: false,
            library_route_cache: std::collections::HashMap::new(),
            force_clear: false,
            prefix_armed: false,
            queue_filter: String::new(),
            queue_filter_active: false,
            tab_reveal_requested: false,
            pending_library_find: None,
            tv_workspace_wide: std::collections::HashSet::new(),
            last_nav_at: Instant::now()
                .checked_sub(Duration::from_secs(1))
                .unwrap_or_else(Instant::now),
            refocus_at: None,
            album_artist_cache: std::collections::HashMap::new(),
            artist_name_item_ids: std::collections::HashMap::new(),
            artist_name_lookups: std::collections::HashMap::new(),
            album_artist_levels: std::collections::HashMap::new(),
            pending_level_artist_warmups: std::collections::VecDeque::new(),
            level_artist_warmups_in_flight: std::collections::HashSet::new(),
            album_tracks_cache: IndexMap::new(),
            subsonic_music: SubsonicMusicCache::default(),
            filesystem_music: FilesystemMusic::new(FilesystemMusicReads::disk()),
            album_tracks_loading: std::collections::HashSet::new(),
            album_tracks_failed: std::collections::HashSet::new(),
            pending_album_track_fetches: std::collections::VecDeque::new(),
            album_track_fetches_in_flight: std::collections::HashSet::new(),
            series_detail_cache: IndexMap::new(),
            series_detail_loading: std::collections::HashSet::new(),
            series_detail_fetches_in_flight: std::collections::HashSet::new(),
            series_detail_quiet: std::collections::HashSet::new(),
            series_detail_stale: std::collections::HashSet::new(),
            series_season_loading: std::collections::HashSet::new(),
            series_season_stale: std::collections::HashSet::new(),
            pending_series_season_expansions: std::collections::HashSet::new(),
            player_endpoint: None,
            idle_feed: init.idle_feed,
            home_content: HomeContent::default(),
            home_recently_added: std::collections::HashMap::new(),
            home_recent_refresh: std::collections::HashMap::new(),
            home_recent_refresh_epoch: 0,
            feed_seek_pending_slot: None,
            feed_tab: mbv_ui_model::feed_tab::FeedTabState::default(),
            feed_entry_state: mbv_feed::FeedEntryStore::load(),
        };
        // Construction never starts the Snapcast worker or holds server
        // state (change `add-snapcast-service`, design D3): the setup and
        // startup wiring of the later tasks do that after `build`.
        debug_assert!(
            app.snapcast_runtime.sender.is_none() && app.snapcast_runtime.snap_state.is_none(),
            "snapcast construction invariant"
        );
        app.sync_feed_subscriptions();
        app
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use mbv_queue::{LibraryPosition, LibraryPositionLevel, LibraryPositionState, TvContentMode};

    use super::load_position_state_without_pills;

    /// Owns the spec rule that the legacy position document cannot
    /// resurrect a pill: its letter-filter, TV mode, and feed-group fields
    /// are cleared at load, while the rest of the position survives.
    #[test]
    fn loading_the_legacy_position_document_clears_its_pill_fields() {
        let _guard = crate::app::config::TestStateDirGuard::new();
        mbv_config::save_library_position_state(&LibraryPositionState {
            libraries: HashMap::from([(
                "lib-movies".to_string(),
                LibraryPosition {
                    feed_selected_group: 2,
                    levels: vec![LibraryPositionLevel {
                        focused_item_id: Some("kept-item".into()),
                        cursor_index: 4,
                        letter_filter_index: Some(3),
                        tv_content_mode: Some(TvContentMode::Range(2)),
                        ..LibraryPositionLevel::default()
                    }],
                    ..LibraryPosition::default()
                },
            )]),
        });

        let loaded = load_position_state_without_pills();
        let position = loaded.libraries.get("lib-movies").expect("entry");
        assert_eq!(position.feed_selected_group, 0);
        let level = &position.levels[0];
        assert_eq!(level.letter_filter_index, None);
        assert_eq!(level.tv_content_mode, None);
        assert_eq!(level.focused_item_id.as_deref(), Some("kept-item"));
        assert_eq!(level.cursor_index, 4);
    }
}
