#[cfg(test)]
use super::TEST_DEFAULT_STATE_DIR;
use super::{
    AudiobookshelfSetup, EmbySetup, FeedSubscription, OpdsSetup, OutputPriority, PanelConfig,
    ReaderSettings, SnapcastSetup, SubsonicSetup,
};
#[cfg(any(test, feature = "test"))]
use super::{TEST_CACHE_DIR_OVERRIDE, TEST_CONFIG_DIR_OVERRIDE, TEST_STATE_DIR_OVERRIDE};
use std::env;
use std::path::PathBuf;

#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "configuration options are independent user-controlled settings (design analysis, issue #804)"
)]
pub struct Config {
    /// Singleton Emby setup. `server_url` remains only as a legacy projection
    /// for callers that still construct provider clients.
    pub emby_setup: Option<EmbySetup>,
    /// Singleton Audiobookshelf setup. Its API key lives only in the
    /// Audiobookshelf Service secret file.
    pub audiobookshelf_setup: Option<AudiobookshelfSetup>,
    /// Singleton Snapcast setup from `[snapcast]` (change
    /// `add-snapcast-service`, design D7). There is no secret file: the
    /// Snapcast API is unauthenticated.
    pub snapcast_setup: Option<SnapcastSetup>,
    /// The saved Output priority ranking from `[output_priority]` (change
    /// `output-priority`, design D5). The GUI Client is its only writer; the
    /// Owner reads it and never writes it.
    pub output_priority: OutputPriority,
    /// Singleton Subsonic setup from `[subsonic]` (change
    /// `add-subsonic-service`, design D8). Its password lives only in the
    /// Subsonic Service secret file.
    pub subsonic_setup: Option<SubsonicSetup>,
    /// The Subsonic Music library's settings from `[subsonic.music]` (change
    /// `add-subsonic-service`, design D6 and D8).
    pub subsonic_music: SubsonicMusicSettings,
    /// The Filesystem folders and settings from `[filesystem]` (change
    /// `add-filesystem-service`, design D2). There is no secret file: the
    /// Service has no credential.
    pub filesystem: FilesystemSettings,
    /// Singleton OPDS setup from `[opds]` (change `add-opds-ebook-reader`,
    /// design D3). Its password lives only in the OPDS Service secret file.
    pub opds_setup: Option<OpdsSetup>,
    /// The OPDS reader's display preferences from `[reader]` (change
    /// `add-opds-ebook-reader`, design D3). They name no server item, so an
    /// OPDS replacement or removal keeps them.
    pub reader: ReaderSettings,
    /// Per-Service enabled flags from `[services]` (change
    /// `per-source-settings-pages`, design D2). Read and write one flag
    /// through [`Config::service_enabled`] / [`Config::set_service_enabled`],
    /// never by matching on this table.
    pub services: ServicesEnabled,
    pub server_url: String,
    pub username: String,
    pub password: String,
    pub api_key: String,
    pub hidden_libraries: Vec<String>,
    pub show_audio_window: bool,
    /// Play video in the GUI window through the window video route (change
    /// `add-gui-inline-video`, design D13). The Owner never reads it: the
    /// Client offers a route only while this is on.
    pub video_in_window: bool,
    pub use_mpv_config: bool,
    pub video_cache_forward_mb: u32,
    pub video_cache_back_mb: u32,
    pub audio_pipe_enabled: bool,
    pub audio_pipe_path: String,
    pub audio_pipe_samplerate: u32, // fixed output rate forced on the pipe (Hz); mpv resamples everything to this
    pub audio_pipe_bitdepth: u8,    // fixed PCM bit depth for the pipe (16|24|32)
    /// Optional user-calibrated estimate of buffering after mbv starts
    /// writing PCM to the pipe. This is deliberately not a downstream
    /// consumer setting: mbv never queries or controls that consumer.
    pub audio_pipe_playout_delay_ms: Option<u64>,
    /// mpv's complete ALSA device identifier for packaged-daemon clocked
    /// output: `alsa` for the default endpoint, or `alsa/<device>` for an
    /// exact one. Restart-required and owner-local; bare mode and the Local
    /// daemon never apply it. An absent value resolves to `alsa`.
    pub audio_device: String,
    pub always_play_next: bool,
    pub consume_videos: bool,
    pub consume_audio: bool,
    pub always_skip_intro: bool,
    pub show_systray_icon: bool,
    pub no_scripts: bool,
    /// Stay-alive mode (issue #156): survive the controlling terminal
    /// closing while still playing, via an owned pty relay. Consulted only
    /// at launch (`-a`/`--alive` forces it for one launch regardless); a
    /// running bare session is never live-promoted. Default off.
    pub stay_alive: bool,
    /// On any quit with a dirty saved-playlist queue: `true` (default)
    /// silently pushes the edits to Emby; `false` silently discards them.
    /// `queue_state.json` local persistence is unconditional either way.
    pub save_playlist_on_quit: bool,
    pub autoload: bool,
    pub music_levels: Vec<String>,
    pub system_notifications: bool,
    /// Gates terminal mouse capture (ADR 0024): when off, capture is never
    /// enabled and no mouse events are delivered. Editable via the F2
    /// Settings panel's Display section; default on.
    pub mouse_support: bool,
    pub save_playlist_on_consume: bool,
    pub save_playlist_on_consume_audio: bool,
    // [playback] — client-only subtitle/audio preferences (never pushed to Emby server)
    pub subtitle_mode: String, // "Default"|"Always"|"Smart"|"OnlyForced"|"None"|"HearingImpaired"; "" = inherit from Emby
    pub subtitle_lang: String, // full language name, e.g. "English"; "" = any
    pub audio_lang: String,    // full language name, e.g. "English"; "" = any
    pub my_languages: Vec<String>, // user's relevant languages; filters subtitle/audio lang cycling
    pub feed_view_libraries: Vec<String>, // libraries treated as feed view (unplayed, date-sorted)
    /// Per-collection-type aggregation settings from `[library.<type>]`
    /// (change `aggregate-libraries`, design D8). Only the GUI Client reads
    /// them; the TUI ignores them. A type with no entry resolves to
    /// `LibraryAggregation::default()` through [`Config::aggregation_for`].
    pub library_aggregation: std::collections::BTreeMap<String, LibraryAggregation>,
    /// Library name (lowercased) -> resolved `tcp://host:port` daemon
    /// endpoint, from `[library_routes]` (#256, replacing #239's
    /// device-name values). Playback/enqueue resolved to one of these
    /// libraries connects straight to this stored endpoint -- no
    /// `/Sessions` lookup on the play/enqueue path at all. No device name
    /// is stored; a device's friendly name is used only transiently by
    /// the F2 "Library Routes" picker to let the user *pick* a device,
    /// then immediately resolved to an endpoint before being written here.
    /// A value that isn't a valid `tcp://` endpoint (including a stale
    /// pre-#256 device-name string) is malformed: logged and skipped by
    /// `resolve_library_route`, never routed. No `"*"` wildcard. Editable
    /// via the F2 Settings "Library routes" row, and hand-editable in
    /// `config.toml`.
    pub library_routes: std::collections::BTreeMap<String, String>,
    /// `"<service>:<library id>"` -> chosen icon key, from `[library_icons]`
    /// (change `add-miniview-navigation-rail`, design D6), for example
    /// `"emby:1234" = "trophy"`. The value is kept as text: an icon key this
    /// build does not know stays saved and reads as the automatic icon. Only
    /// the GUI Client reads and writes it; Reset UI State does not touch it.
    pub library_icons: std::collections::BTreeMap<String, String>,
    pub progress_interval_secs: u64, // how often to report playback progress to Emby (seconds)
    pub quit_timeout_secs: u64,      // how long quit waits for local player teardown (seconds)
    pub daemon_broadcast_ms: u64, // how often the daemon broadcasts status to connected TUIs (ms)
    pub daemon_server_tcp_listen: String, // [daemon.server] tcp_listen; empty = unix-only unless system instance default applies
    /// Reconnect at startup to whatever remote connection (a #223 library
    /// route, or a Sessions-panel direct-remote/attached session) was
    /// active when mbv last exited (issue #236 -- #222's original
    /// "auto-reconnect" intent, which #222's own lazy-connect-only design
    /// never actually implemented). Client-side setting: deliberately
    /// under `[general]`, not `[daemon.client]`/`[daemon.server]`, since
    /// this is a routing/reconnect *preference*, not daemon configuration.
    /// Default off; editable from config.toml or the F2 Settings panel.
    pub auto_reconnect: bool,
    /// RSS feed URL displayed in the playback panel when idle.
    pub idle_feed_rss_url: String,
    /// Seconds between idle feed item rotations (minimum 1).
    pub idle_feed_rotation_secs: u64,
    /// ── Feed subscriptions (#471) ─────────────────────────────────
    /// User-configured RSS/Atom subscriptions shown in the Feeds tab
    /// (`[[feeds]]` array-of-tables in config.toml). The only persisted
    /// feed data: per-entry playback state is never saved.
    pub feeds: Vec<FeedSubscription>,
    /// Compiled `[keys]` configuration (change `add-configurable-keybinds`,
    /// D3): the optional prefix chord plus per-section router overrides and
    /// prefix-namespace assignments, validated against the keybind registry
    /// at parse time. Absent section resolves to the all-defaults value.
    pub keybinds: mbv_keybinds::Keybinds,
    /// `[panel]` layout for `--pin` (change `pin-mbv-in-pinwin`, design D6).
    /// Read and preserved by every build; applied only by a pinned launch.
    pub panel: PanelConfig,
}

pub const DEFAULT_SYSTEM_DAEMON_TCP_LISTEN: &str = "0.0.0.0:47788";

pub const DEFAULT_VIDEO_CACHE_FORWARD_MB: u32 = 50;
pub const DEFAULT_VIDEO_CACHE_BACK_MB: u32 = 100;

impl Default for Config {
    fn default() -> Self {
        Config {
            emby_setup: None,
            audiobookshelf_setup: None,
            snapcast_setup: None,
            output_priority: OutputPriority::default(),
            subsonic_setup: None,
            subsonic_music: SubsonicMusicSettings::default(),
            filesystem: FilesystemSettings::default(),
            opds_setup: None,
            reader: ReaderSettings::default(),
            services: ServicesEnabled::default(),
            server_url: String::new(),
            username: String::new(),
            password: String::new(),
            api_key: String::new(),
            hidden_libraries: vec!["live tv".into()],
            show_audio_window: false,
            video_in_window: false,
            use_mpv_config: false,
            video_cache_forward_mb: DEFAULT_VIDEO_CACHE_FORWARD_MB,
            video_cache_back_mb: DEFAULT_VIDEO_CACHE_BACK_MB,
            audio_pipe_enabled: false,
            audio_pipe_path: super::default_audio_pipe_path(),
            audio_pipe_samplerate: 192_000,
            audio_pipe_bitdepth: 32,
            audio_pipe_playout_delay_ms: None,
            audio_device: "alsa".to_string(),
            always_play_next: false,
            consume_videos: false,
            consume_audio: false,
            always_skip_intro: false,
            show_systray_icon: false,
            no_scripts: false,
            stay_alive: false,
            save_playlist_on_quit: true,
            autoload: false,
            music_levels: vec![],
            system_notifications: false,
            mouse_support: true,
            save_playlist_on_consume: false,
            save_playlist_on_consume_audio: false,
            subtitle_mode: String::new(),
            subtitle_lang: String::new(),
            audio_lang: String::new(),
            my_languages: vec![],
            feed_view_libraries: vec![],
            library_aggregation: std::collections::BTreeMap::new(),
            library_routes: std::collections::BTreeMap::new(),
            library_icons: std::collections::BTreeMap::new(),
            progress_interval_secs: 10,
            quit_timeout_secs: 5,
            daemon_broadcast_ms: 500,
            daemon_server_tcp_listen: String::new(),
            auto_reconnect: false,
            idle_feed_rss_url: "https://novaramedia.com/feed/".to_string(),
            idle_feed_rotation_secs: 10,
            feeds: vec![],
            keybinds: mbv_keybinds::Keybinds::default(),
            panel: PanelConfig::default(),
        }
    }
}

/// One of the singleton Services (`CONTEXT.md`: *Service*). The `[services]`
/// table holds one enabled flag per kind (change `per-source-settings-pages`,
/// design D2). This crate names its own identifier for the flags: the Client's
/// `ServiceEntry` row set names its own subset (Snapcast has its own settings
/// path), and `mbv-ui-model` depends on this crate, so the row type cannot be
/// named here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    Emby,
    Audiobookshelf,
    Subsonic,
    /// The Filesystem Service (change `add-filesystem-service`, design D2): the
    /// local folder libraries. It has no secret file.
    Filesystem,
    /// The OPDS catalog (change `add-opds-ebook-reader`, design D3). Its books
    /// destination is not a playback Service, so it has no
    /// `mbv_queue::ServiceKind`.
    Opds,
    Feeds,
    Snapcast,
}

impl Service {
    /// Every Service kind, in the order the `[services]` table writes them.
    pub(crate) const ALL: [Self; 7] = [
        Self::Emby,
        Self::Audiobookshelf,
        Self::Subsonic,
        Self::Filesystem,
        Self::Opds,
        Self::Feeds,
        Self::Snapcast,
    ];

    /// The `[services]` key naming this Service.
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Emby => "emby",
            Self::Audiobookshelf => "audiobookshelf",
            Self::Subsonic => "subsonic",
            Self::Filesystem => "filesystem",
            Self::Opds => "opds",
            Self::Feeds => "feeds",
            Self::Snapcast => "snapcast",
        }
    }
}

/// The `[services]` enabled flags, one per Service kind (change
/// `per-source-settings-pages`, design D2). Every Service starts enabled, and
/// an absent `[services]` table is the all-enabled value, so a `config.toml`
/// written before the table existed keeps every Service enabled. The struct
/// holds the Services the user turned off, which is also the key set `save.rs`
/// writes. Read and write one flag through [`Config::service_enabled`] /
/// [`Config::set_service_enabled`], never by matching on this struct.
#[derive(Debug, Clone, Default)]
pub struct ServicesEnabled {
    /// The Services the user turned off. Empty means every Service is on, so
    /// the derived default is the all-enabled value.
    disabled: Vec<Service>,
}

impl ServicesEnabled {
    /// Whether `service` is enabled.
    pub(crate) fn enabled(&self, service: Service) -> bool {
        !self.disabled.contains(&service)
    }

    /// Turn `service` on or off. Nothing is persisted here: the caller saves
    /// through the config save path.
    pub(crate) fn set_enabled(&mut self, service: Service, enabled: bool) {
        if enabled {
            self.disabled.retain(|disabled| *disabled != service);
        } else if !self.disabled.contains(&service) {
            self.disabled.push(service);
        }
    }
}

/// One Emby collection type's library aggregation settings, read from its
/// `[library.<type>]` section (change `aggregate-libraries`, design D8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryAggregation {
    /// Whether the GUI presents the type's visible libraries as one
    /// destination. Default on.
    pub aggregate_libraries: bool,
    /// The aggregate destination's label. `None` leaves the label to the
    /// Client, which shows the collection type name.
    pub aggregate_name: Option<String>,
}

impl Default for LibraryAggregation {
    fn default() -> Self {
        Self {
            aggregate_libraries: true,
            aggregate_name: None,
        }
    }
}

impl LibraryAggregation {
    /// True when every setting holds its default, so `save.rs` writes
    /// nothing for it.
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The Subsonic Music library's settings from `[subsonic.music]` (change
/// `add-subsonic-service`, design D6 and D8): which levels the folder view
/// presents, whether its folders become one destination, and that
/// destination's label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubsonicMusicSettings {
    /// `["group", "album"]` (the default) or `["album"]` (one implicit group).
    /// The parser answers the default for any other list, so no other shape
    /// reaches a reader.
    pub levels: Vec<String>,
    /// Whether the folders are presented as one destination. Default on.
    pub aggregate_libraries: bool,
    /// The aggregate destination's label. Default `Subsonic`.
    pub aggregate_name: String,
}

impl Default for SubsonicMusicSettings {
    fn default() -> Self {
        Self {
            levels: vec!["group".to_string(), "album".to_string()],
            aggregate_libraries: true,
            aggregate_name: "Subsonic".to_string(),
        }
    }
}

/// The Filesystem folders and settings from `[filesystem]` (change
/// `add-filesystem-service`, design D2): the folders the user added, the
/// revision raised for each add or remove, and the Music library's settings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilesystemSettings {
    /// The folders in the order the user added them, each an absolute path. The
    /// parser logs and skips a relative path or an entry that is not text, so
    /// neither reaches here.
    pub folders: Vec<PathBuf>,
    /// Optional display name override for the Filesystem library destination
    /// (both for a single folder and when multiple folders aggregate). When
    /// absent, a single folder uses its folder name and multiple aggregated
    /// folders use `music.aggregate_name` (default `Files`).
    pub name: Option<String>,
    /// Raised once for each folder add or remove, so the Client and the Owner
    /// notice a folder list they have not read. 0 when the file names none.
    pub revision: u64,
    /// The Filesystem Music library's settings from `[filesystem.music]`.
    pub music: FilesystemMusicSettings,
}

/// The Filesystem Music library's settings from `[filesystem.music]` (change
/// `add-filesystem-service`, design D2), read like `[subsonic.music]` (design
/// D6 and D8 of `add-subsonic-service`): which levels the folder view presents,
/// whether its folders become one destination, and that destination's label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilesystemMusicSettings {
    /// `["group", "album"]` (the default) or `["album"]` (one implicit group).
    /// The parser answers the default for any other list, so no other shape
    /// reaches a reader.
    pub levels: Vec<String>,
    /// Whether the folders are presented as one destination. Default on.
    pub aggregate_libraries: bool,
    /// The aggregate destination's label. Default `Files`.
    pub aggregate_name: String,
}

impl Default for FilesystemMusicSettings {
    fn default() -> Self {
        Self {
            levels: vec!["group".to_string(), "album".to_string()],
            aggregate_libraries: true,
            aggregate_name: "Files".to_string(),
        }
    }
}

impl Config {
    /// Whether the Service `service` is enabled in `[services]` (change
    /// `per-source-settings-pages`, design D2). An absent flag is on.
    #[must_use]
    pub fn service_enabled(&self, service: Service) -> bool {
        self.services.enabled(service)
    }

    /// Turn the Service `service` on or off in memory. The caller persists
    /// the change through the config save path.
    pub fn set_service_enabled(&mut self, service: Service, enabled: bool) {
        self.services.set_enabled(service, enabled);
    }

    /// Whether the library `name` is named in `hidden_libraries`. The list
    /// stores lowercase names, so the match is case-insensitive.
    #[must_use]
    pub fn is_hidden_library(&self, name: &str) -> bool {
        self.hidden_libraries.contains(&name.to_lowercase())
    }

    /// Whether the library `name` is named in `feed_view_libraries`. The list
    /// stores lowercase names, so the match is case-insensitive.
    #[must_use]
    pub fn is_feed_view_library(&self, name: &str) -> bool {
        self.feed_view_libraries.contains(&name.to_lowercase())
    }

    /// Aggregation settings for one Emby collection type. An absent type is
    /// the default: aggregation on, no explicit name.
    #[must_use]
    pub fn aggregation_for(&self, collection_type: &str) -> LibraryAggregation {
        self.library_aggregation
            .get(collection_type)
            .cloned()
            .unwrap_or_default()
    }

    /// Whether the Tray is enabled: always while stay-alive is on, whatever
    /// the stored `show_systray_icon` preference.
    #[must_use]
    pub fn tray_enabled(&self) -> bool {
        self.stay_alive || self.show_systray_icon
    }

    /// The mpv audio-pipe FIFO path to write to, or `None` when the feature
    /// is disabled. Centralizes the enabled/path pair so callers never need
    /// to re-derive this themselves.
    #[must_use]
    pub fn audio_pipe_target(&self) -> Option<String> {
        self.audio_pipe_enabled
            .then(|| self.audio_pipe_path.clone())
    }
}

/// True when `value` is a valid `audio_device` identifier: exactly `alsa`,
/// or `alsa/<device>` naming an exact ALSA endpoint.
#[must_use]
pub fn is_valid_audio_device(value: &str) -> bool {
    value == "alsa" || value.starts_with("alsa/")
}

#[must_use]
pub fn is_system_instance() -> bool {
    env::var("MBV_SYSTEM").ok().as_deref() == Some("1")
}

#[must_use]
pub fn default_daemon_server_tcp_listen() -> String {
    if is_system_instance() {
        DEFAULT_SYSTEM_DAEMON_TCP_LISTEN.to_string()
    } else {
        String::new()
    }
}

pub(crate) fn config_dir() -> PathBuf {
    // See `TEST_CONFIG_DIR_OVERRIDE` / `TestStateDirGuard`: without this,
    // `config_dir()` (and therefore `config_path()`/`save_config_settings`)
    // had no test isolation at all -- unlike `state_dir()`, *every* call in
    // a test build hit the real `$XDG_CONFIG_HOME`/`~/.config/mbv` on disk.
    // Any App-level test that reached a synchronous config-saving path
    // (e.g. `cycle_subtitle_mode`, `handle_library_routes_enter`, closing a multiselect
    // settings popup) would silently clobber the developer's real
    // config.toml. `TestStateDirGuard` already attaches to every `App`
    // built in test mode, so piggybacking the override there closes this
    // for the whole suite at once.
    #[cfg(any(test, feature = "test"))]
    if let Some(dir) = TEST_CONFIG_DIR_OVERRIDE.with(|c| c.borrow().clone()) {
        return dir;
    }
    if is_system_instance() {
        return PathBuf::from("/etc/mbv");
    }
    let base = env::var("XDG_CONFIG_HOME").map_or_else(
        |_| {
            let home = env::var("HOME").unwrap_or_else(|_| "/root".to_string());
            PathBuf::from(home).join(".config")
        },
        PathBuf::from,
    );
    base.join("mbv")
}

pub fn cache_dir() -> PathBuf {
    // See `TEST_CACHE_DIR_OVERRIDE` / `TestStateDirGuard`: the image disk cache
    // lives under this path, and a Service setup change clears its entries. A
    // test build that reaches that clear must not delete the developer's real
    // cached covers.
    #[cfg(any(test, feature = "test"))]
    if let Some(dir) = TEST_CACHE_DIR_OVERRIDE.with(|c| c.borrow().clone()) {
        return dir;
    }
    if is_system_instance() {
        return PathBuf::from("/var/cache/mbv");
    }
    let base = env::var("XDG_CACHE_HOME").map_or_else(
        |_| {
            let home = env::var("HOME").unwrap_or_else(|_| "/root".to_string());
            PathBuf::from(home).join(".cache")
        },
        PathBuf::from,
    );
    base.join("mbv")
}

pub fn state_dir() -> PathBuf {
    #[cfg(any(test, feature = "test"))]
    if let Some(dir) = TEST_STATE_DIR_OVERRIDE.with(|c| c.borrow().clone()) {
        return dir;
    }
    #[cfg(test)]
    {
        if env::var_os("XDG_STATE_HOME").is_none() && env::var_os("MBV_SYSTEM").is_none() {
            return TEST_DEFAULT_STATE_DIR
                .get_or_init(|| {
                    std::env::temp_dir().join(format!("mbv-test-{}", uuid::Uuid::new_v4()))
                })
                .clone();
        }
    }
    if is_system_instance() {
        return PathBuf::from("/var/lib/mbv");
    }
    let base = env::var("XDG_STATE_HOME").map_or_else(
        |_| {
            let home = env::var("HOME").unwrap_or_else(|_| "/root".to_string());
            PathBuf::from(home).join(".local").join("state")
        },
        PathBuf::from,
    );
    base.join("mbv")
}

// Path helper functions (config_dir, cache_dir, state_dir) remain above.
// Path-related public functions have been extracted to config_paths.rs,
// included in this module via config.rs.
