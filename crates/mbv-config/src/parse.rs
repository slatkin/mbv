//! `config.toml` parsing: `[server]` and setup assembly here, one child module
//! per section family beside it.
use super::{Config, ConfigError, config_path};

mod feeds;
mod keybinds;
mod library;
mod mpv;
mod output_priority;
mod panel;
mod sections;
mod service_sections;

pub use feeds::parse_feeds;
pub(crate) use service_sections::{parse_services_section, parse_snapcast_section};

use keybinds::parse_raw_keybinds;
use library::{
    parse_library_aggregation, parse_library_icons_section, parse_library_routes_section,
    parse_library_section, warn_legacy_library_keys,
};
use mpv::parse_mpv_section;
use output_priority::parse_output_priority_section;
use panel::parse_panel_section;
use sections::{
    parse_display_section, parse_idle_feed_section, parse_mbvd_section, parse_playback_section,
    parse_queue_section, parse_reader_section, parse_session_section,
};
use service_sections::{
    parse_audiobookshelf_section, parse_filesystem_section, parse_opds_section,
    parse_server_section, parse_subsonic_music_section, parse_subsonic_section,
};

pub fn load_config() -> Result<Config, ConfigError> {
    let path = config_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(Config::default());
    };
    parse_config(&text)
        .map_err(|e| ConfigError::parse(format!("Config parse error in {}: {e}", path.display())))
}

pub fn parse_config(text: &str) -> Result<Config, ConfigError> {
    let doc: toml::Value = toml::from_str(text)?;

    // All non-Emby sections are parsed unconditionally, even when
    // [server] is absent (feed-only / service-independent startup).
    let feeds = parse_feeds(doc.get("feeds"));
    let mpv = parse_mpv_section(doc.get("mpv"))?;
    let queue = parse_queue_section(doc.get("queue"));
    let session = parse_session_section(doc.get("session"));
    let playback = parse_playback_section(doc.get("playback"));
    let display = parse_display_section(doc.get("display"));
    let mbvd = parse_mbvd_section(doc.get("mbvd"));
    let mut legacy_library_keys: Vec<String> = Vec::new();
    let library = parse_library_section(
        doc.get("emby"),
        doc.get("library"),
        &mut legacy_library_keys,
    );
    let library_aggregation = parse_library_aggregation(
        doc.get("emby"),
        doc.get("library"),
        &mut legacy_library_keys,
    );
    warn_legacy_library_keys(&legacy_library_keys);
    let idle_feed = parse_idle_feed_section(doc.get("idle_feed"));
    let panel = parse_panel_section(doc.get("panel"));
    let (server_url, emby_setup) = parse_server_section(doc.get("server"));
    let audiobookshelf_setup = parse_audiobookshelf_section(doc.get("audiobookshelf"));
    let subsonic_setup = parse_subsonic_section(doc.get("subsonic"));
    let subsonic_music = parse_subsonic_music_section(doc.get("subsonic"));
    let opds_setup = parse_opds_section(doc.get("opds"));
    let reader = parse_reader_section(doc.get("reader"));
    let snapcast_setup = parse_snapcast_section(doc.get("snapcast"));
    let output_priority = parse_output_priority_section(doc.get("output_priority"));
    let services = parse_services_section(doc.get("services"));
    let library_routes = parse_library_routes_section(doc.get("library_routes"));
    let library_icons = parse_library_icons_section(doc.get("library_icons"));

    // `[keys]`: parsed into the raw
    // section-outer shape, then compiled through the keybind registry so
    // every entry — unknown sections and actions, section mismatches,
    // reserved chords, and both collision classes — is rejected here, at
    // the existing config error path, before the process starts.
    let keybinds = match doc.get("keys") {
        None => mbv_keybinds::Keybinds::default(),
        Some(keys) => {
            let raw = parse_raw_keybinds(keys)?;
            mbv_keybinds::load(&raw)?
        }
    };

    Ok(Config {
        emby_setup,
        audiobookshelf_setup,
        subsonic_setup,
        subsonic_music,
        filesystem: parse_filesystem_section(doc.get("filesystem")),
        opds_setup,
        reader,
        snapcast_setup,
        output_priority,
        services,
        server_url,
        username: String::new(),
        password: String::new(),
        api_key: String::new(),
        hidden_libraries: library.hidden_libraries,
        show_audio_window: mpv.show_audio_window,
        video_in_window: mpv.video_in_window,
        use_mpv_config: mpv.use_mpv_config,
        video_cache_forward_mb: mpv.video_cache_forward_mb,
        video_cache_back_mb: mpv.video_cache_back_mb,
        audio_pipe_enabled: mpv.audio_pipe_enabled,
        audio_pipe_path: mpv.audio_pipe_path,
        audio_pipe_samplerate: mpv.audio_pipe_samplerate,
        audio_pipe_bitdepth: mpv.audio_pipe_bitdepth,
        audio_pipe_playout_delay_ms: mpv.audio_pipe_playout_delay_ms,
        audio_device: mpv.audio_device,
        always_play_next: queue.always_play_next,
        consume_videos: queue.consume_videos,
        consume_audio: queue.consume_audio,
        always_skip_intro: session.always_skip_intro,
        show_systray_icon: playback.show_systray_icon,
        no_scripts: mpv.no_scripts,
        stay_alive: session.stay_alive,
        save_playlist_on_quit: session.save_playlist_on_quit,
        autoload: mpv.autoload,
        music_levels: library.music_levels,
        system_notifications: display.system_notifications,
        mouse_support: display.mouse_support,
        save_playlist_on_consume: queue.save_playlist_on_consume,
        save_playlist_on_consume_audio: queue.save_playlist_on_consume_audio,
        subtitle_mode: playback.subtitle_mode,
        subtitle_lang: playback.subtitle_lang,
        audio_lang: playback.audio_lang,
        my_languages: playback.my_languages,
        feed_view_libraries: library.feed_view_libraries,
        library_aggregation,
        library_routes,
        library_icons,
        progress_interval_secs: session.progress_interval_secs,
        quit_timeout_secs: session.quit_timeout_secs,
        daemon_broadcast_ms: mbvd.broadcast_ms,
        daemon_server_tcp_listen: mbvd.server_tcp_listen,
        auto_reconnect: session.auto_reconnect,
        idle_feed_rss_url: idle_feed.rss_url,
        idle_feed_rotation_secs: idle_feed.rotation_secs,
        feeds,
        keybinds,
        panel,
    })
}

/// The `[mpv]` section, resolved in `mpv`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "mpv settings are independent configuration options (design analysis, issue #804)"
)]
struct MpvSettings {
    show_audio_window: bool,
    video_in_window: bool,
    use_mpv_config: bool,
    video_cache_forward_mb: u32,
    video_cache_back_mb: u32,
    audio_pipe_enabled: bool,
    audio_pipe_path: String,
    audio_pipe_samplerate: u32,
    audio_pipe_bitdepth: u8,
    audio_pipe_playout_delay_ms: Option<u64>,
    audio_device: String,
    no_scripts: bool,
    autoload: bool,
}

/// The `[queue]` section, resolved in `sections`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "queue settings control independent behaviors and may be enabled together (design analysis, issue #804)"
)]
struct QueueSettings {
    always_play_next: bool,
    consume_videos: bool,
    consume_audio: bool,
    save_playlist_on_consume: bool,
    save_playlist_on_consume_audio: bool,
}

/// The `[session]` section, resolved in `sections`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "session settings control independent behaviors and may be enabled together (design analysis, issue #804)"
)]
struct SessionSettings {
    always_skip_intro: bool,
    stay_alive: bool,
    auto_reconnect: bool,
    save_playlist_on_quit: bool,
    progress_interval_secs: u64,
    quit_timeout_secs: u64,
}

/// The `[playback]` section, resolved in `sections`.
struct PlaybackSettings {
    show_systray_icon: bool,
    subtitle_mode: String,
    subtitle_lang: String,
    audio_lang: String,
    my_languages: Vec<String>,
}

/// The `[display]` section, resolved in `sections`.
struct DisplaySettings {
    system_notifications: bool,
    mouse_support: bool,
}

/// The `[mbvd]` section, resolved in `sections`.
struct MbvdSettings {
    broadcast_ms: u64,
    server_tcp_listen: String,
}

/// The `[emby]` library settings, resolved in `library`.
struct LibrarySettings {
    hidden_libraries: Vec<String>,
    music_levels: Vec<String>,
    feed_view_libraries: Vec<String>,
}

/// The `[idle_feed]` section, resolved in `sections`.
struct IdleFeedSettings {
    rss_url: String,
    rotation_secs: u64,
}
