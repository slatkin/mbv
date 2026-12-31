//! Application configuration: parsing, paths, credentials, and persisted state.
//!
//! `config.toml` handling, per-Service secret files, the GUI launch location,
//! queue and library-position snapshots, and Service setup lifecycle helpers live here.
//! Service clients and playback consume these values; they never parse them.

use mbv_queue::{FeedKind, LibraryPositionState, QueueState, ServiceKind};

mod error;
#[doc(inline)]
pub use error::ConfigError;
mod atomic_replace;
mod types_paths;
pub(crate) use types_paths::config_dir;
#[doc(inline)]
pub use types_paths::{
    Config, DEFAULT_SYSTEM_DAEMON_TCP_LISTEN, DEFAULT_VIDEO_CACHE_BACK_MB,
    DEFAULT_VIDEO_CACHE_FORWARD_MB, FilesystemMusicSettings, FilesystemSettings,
    LibraryAggregation, Service, ServicesEnabled, SubsonicMusicSettings, cache_dir,
    default_daemon_server_tcp_listen, is_system_instance, is_valid_audio_device, state_dir,
};
mod types_setup;
#[doc(inline)]
pub use types_setup::{
    AudiobookshelfSetup, DEFAULT_EPUB_FONT_SIZE_PX, DEFAULT_PAGE_ZOOM_PERCENT,
    DEFAULT_SNAPCAST_PORT, DEFAULT_SNAPCLIENT_PORT, EmbySetup, MAX_EPUB_FONT_SIZE_PX,
    MAX_PAGE_ZOOM_PERCENT, MAX_SNAPCLIENT_LATENCY_MS, MIN_EPUB_FONT_SIZE_PX, MIN_PAGE_ZOOM_PERCENT,
    Mixer, OpdsSetup, PageFitMode, Player, ReaderSettings, ReaderTheme, SnapcastSetup,
    SubsonicSetup, normalize_server_url, same_server_url,
};
mod snapcast_tls;
#[doc(inline)]
pub use snapcast_tls::{DEFAULT_SNAPCAST_TLS_PORT, SnapcastClientCert, SnapcastTls};
mod launch_state;
#[doc(inline)]
pub use launch_state::LaunchStateError;
mod gui_panel_widths;
#[doc(inline)]
pub use gui_panel_widths::{
    GuiPanelWidths, gui_panel_widths_path, load_gui_panel_widths, save_gui_panel_widths,
};
mod gui_launch_state;
#[cfg(test)]
pub(crate) use gui_launch_state::clear_gui_launch_state_at;
#[doc(inline)]
pub use gui_launch_state::{
    GUI_LAUNCH_STATE_VERSION, GuiDestinationCollections, GuiGroupPick, GuiLaunchCollectionTarget,
    GuiLaunchDateOrder, GuiLaunchIncomingDays, GuiLaunchIncomingWindow, GuiLaunchLayout,
    GuiLaunchListLayout, GuiLaunchListPick, GuiLaunchListSort, GuiLaunchPickScope, GuiLaunchSort,
    GuiLaunchState, GuiLaunchSummaryMode, GuiLaunchSummaryPrefs, GuiRailPin, TabIdentity,
    clear_gui_launch_state, first_launch, gui_launch_state_path, load_gui_launch_state,
    save_gui_launch_state,
};
mod test_support;
#[cfg(test)]
pub(crate) use test_support::TEST_DEFAULT_STATE_DIR;
#[cfg(any(test, feature = "test"))]
pub(crate) use test_support::{
    TEST_CACHE_DIR_OVERRIDE, TEST_CONFIG_DIR_OVERRIDE, TEST_STATE_DIR_OVERRIDE,
};
#[cfg(any(test, feature = "test"))]
#[doc(inline)]
pub use test_support::{TestStateDirGuard, TestTempDir, remove_test_env_var, set_test_env_var};
mod types_feed;
#[doc(inline)]
pub use types_feed::FeedSubscription;
mod paths;
#[doc(inline)]
pub use paths::{
    RuntimeDirError, RuntimeDirErrorReason, ScriptSource, config_path, control_socket_path,
    data_dir_system_or_local, default_audio_pipe_path, ensure_runtime_dir, home_latest_launch_path,
    library_position_state_path, mpv_config_dir, mpv_ipc_path, named_queues_state_path,
    osc_fonts_dir, osc_fonts_source, osc_script_source, owner_lock_path, prefs_path,
    queue_state_path, resolve_script_source, stay_alive_queue_state_path, token_cache_path,
};
#[cfg(test)]
pub(crate) use paths::{checkout_fonts_dir, checkout_scripts_entry};
mod state;
#[doc(inline)]
pub use state::{
    LastRemoteConnection, StayAliveQueueState, clear_queue_state, legacy_queue_for_owner_if_absent,
    load_home_latest_launch, load_last_remote_connection, load_library_position_state,
    load_queue_state, load_stay_alive_queue_state, load_stay_alive_queue_state_at,
    save_home_latest_launch, save_last_remote_connection, save_library_position_state,
    save_library_position_state_result, save_queue_state, save_stay_alive_queue_state,
    save_stay_alive_queue_state_at,
};
#[cfg(test)]
pub(crate) use state::{load_last_remote_connection_at, save_last_remote_connection_at};
mod named_queues;
#[doc(inline)]
pub use named_queues::{
    DEFAULT_NAMED_QUEUE_NAME, FIRST_QUEUE_RAW_ID, NamedQueue, NamedQueuesState,
    converted_named_queues_state, load_named_queues_state, load_named_queues_state_at,
    load_or_migrate_named_queues_state, load_or_migrate_named_queues_state_at,
    save_named_queues_state, save_named_queues_state_at,
};
mod image_cache;
#[doc(inline)]
pub use image_cache::{
    clear_image_disk_cache_prefix, image_disk_cache_dir, read_image_disk_cache,
    write_image_disk_cache,
};
#[cfg(not(test))]
#[doc(inline)]
pub use image_cache::{evict_old_image_cache, image_disk_cache_path};
mod credentials;
pub(crate) use credentials::save_service_secret_at;
#[doc(inline)]
pub use credentials::{
    OpdsSecret, clear_control_credential, clear_control_credential_result,
    clear_opds_secret_result, clear_service_secret, clear_service_secret_result,
    control_credential_path, load_control_credential, load_opds_secret,
    load_or_create_control_credential, load_service_secret, opds_secret_path,
    save_control_credential, save_opds_secret, save_service_secret, service_secret_path,
    service_secret_saved,
};
mod emby_admin;
#[cfg(test)]
pub(crate) use emby_admin::{
    clear_emby_setup_at, persist_emby_setup_and_secret_at, save_emby_setup_at,
    save_emby_setup_unlocked_at,
};
#[doc(inline)]
pub use emby_admin::{
    migrate_legacy_emby_token, persist_emby_setup_and_secret, remove_emby_setup_and_secret,
    save_emby_setup,
};
mod panel;
#[doc(inline)]
pub use panel::{
    DEFAULT_PANEL_ACCENT_COLOR, DEFAULT_PANEL_ACCENT_WIDTH, PanelAccentColor, PanelConfig,
    PanelSide,
};
mod output_priority;
#[doc(inline)]
pub use output_priority::{OutputPriority, PriorityDevice, save_output_priority_at};
mod parse;
#[doc(inline)]
pub use parse::{load_config, parse_config, parse_feeds};
mod save;
pub(crate) use save::write_config_text_at;
#[doc(inline)]
pub use save::{
    ConfigSection, UiDisplay, save_config_section, save_config_settings, save_display_settings,
    save_library_icon,
};
#[cfg(test)]
pub(crate) use save::{
    save_config_section_at, save_config_settings_at, save_display_settings_at, save_library_icon_at,
};
mod audiobookshelf_lifecycle;
#[cfg(test)]
pub(crate) use audiobookshelf_lifecycle::{
    audiobookshelf_transaction, save_audiobookshelf_setup_unlocked_at,
};
#[doc(inline)]
pub use audiobookshelf_lifecycle::{
    persist_audiobookshelf_setup_and_secret, remove_audiobookshelf_setup_and_secret,
    remove_audiobookshelf_setup_and_secret_with_owned_state,
    replace_audiobookshelf_setup_and_secret,
};
mod subsonic_lifecycle;
#[doc(inline)]
pub use subsonic_lifecycle::{
    persist_subsonic_setup_and_secret, remove_subsonic_setup_and_secret,
    remove_subsonic_setup_and_secret_with_owned_state, replace_subsonic_setup_and_secret,
};
#[cfg(test)]
pub(crate) use subsonic_lifecycle::{save_subsonic_setup_unlocked_at, subsonic_transaction};
mod service_lifecycle;
#[cfg(test)]
pub(crate) use service_lifecycle::transaction_at;
mod opds_lifecycle;
#[doc(inline)]
pub use opds_lifecycle::{remove_opds_setup, save_opds_setup};
mod snapcast_setup;
#[doc(inline)]
pub use snapcast_setup::{
    committed_service_enabled, committed_service_enabled_at, committed_snapcast_setup,
    committed_snapcast_setup_at, remove_snapcast_setup, remove_snapcast_setup_at,
    save_snapcast_setup, save_snapcast_setup_at, try_update_snapcast_setup,
    try_update_snapcast_setup_at, update_snapcast_setup, update_snapcast_setup_at,
};
mod emby_lifecycle;
#[doc(inline)]
pub use emby_lifecycle::{
    EmbyOwnedStateSnapshot, clear_emby_owned_state, commit_emby_setup,
    replace_emby_setup_and_secret, restore_emby_owned_state, snapshot_emby_owned_state,
};

#[cfg(any(test, feature = "test"))]
pub mod tests;
