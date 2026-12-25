//! The flat `[queue]`, `[session]`, `[playback]`, `[display]`, `[mbvd]`,
//! `[idle_feed]`, and `[reader]` sections: every key is an optional scalar, so
//! each parser only resolves defaults.
use super::{
    DisplaySettings, IdleFeedSettings, MbvdSettings, PlaybackSettings, QueueSettings,
    SessionSettings,
};
use crate::{PageFitMode, ReaderSettings, ReaderTheme, default_daemon_server_tcp_listen};

pub(super) fn parse_queue_section(queue: Option<&toml::Value>) -> QueueSettings {
    let get_bool = |key: &str| {
        queue
            .and_then(|q| q.get(key))
            .and_then(toml::Value::as_bool)
            .unwrap_or(false)
    };
    QueueSettings {
        always_play_next: get_bool("always_play_next"),
        consume_videos: get_bool("consume_videos"),
        consume_audio: get_bool("consume_audio"),
        save_playlist_on_consume: get_bool("save_playlist_on_consume"),
        save_playlist_on_consume_audio: get_bool("save_playlist_on_consume_audio"),
    }
}

pub(super) fn parse_session_section(session: Option<&toml::Value>) -> SessionSettings {
    let get_bool = |key: &str| {
        session
            .and_then(|m| m.get(key))
            .and_then(toml::Value::as_bool)
            .unwrap_or(false)
    };
    SessionSettings {
        always_skip_intro: get_bool("always_skip_intro"),
        stay_alive: get_bool("stay_alive"),
        auto_reconnect: get_bool("auto_reconnect"),
        save_playlist_on_quit: get_bool("save_playlist_on_quit"),
        progress_interval_secs: session
            .and_then(|m| m.get("progress_interval_secs"))
            .and_then(toml::Value::as_integer)
            .map_or(10, |v| u64::try_from(v.max(1)).unwrap_or(u64::MAX)),
        quit_timeout_secs: session
            .and_then(|m| m.get("quit_timeout_secs"))
            .and_then(toml::Value::as_integer)
            .map_or(5, |v| u64::try_from(v.max(1)).unwrap_or(u64::MAX)),
    }
}

pub(super) fn parse_playback_section(playback: Option<&toml::Value>) -> PlaybackSettings {
    let get_str = |key: &str| {
        playback
            .and_then(|p| p.get(key))
            .and_then(toml::Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    PlaybackSettings {
        show_systray_icon: playback
            .and_then(|d| d.get("show_systray_icon"))
            .and_then(toml::Value::as_bool)
            .unwrap_or(false),
        subtitle_mode: get_str("subtitle_mode"),
        subtitle_lang: get_str("subtitle_lang"),
        audio_lang: get_str("audio_lang"),
        my_languages: playback
            .and_then(|p| p.get("my_languages"))
            .and_then(toml::Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str())
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default(),
    }
}

pub(super) fn parse_display_section(display: Option<&toml::Value>) -> DisplaySettings {
    DisplaySettings {
        system_notifications: display
            .and_then(|m| m.get("system_notifications"))
            .and_then(toml::Value::as_bool)
            .unwrap_or(false),
        mouse_support: display
            .and_then(|m| m.get("mouse_support"))
            .and_then(toml::Value::as_bool)
            .unwrap_or(true),
    }
}

pub(super) fn parse_mbvd_section(mbvd: Option<&toml::Value>) -> MbvdSettings {
    warn_removed_client_endpoint(mbvd);
    MbvdSettings {
        broadcast_ms: mbvd
            .and_then(|d| d.get("broadcast_ms"))
            .and_then(toml::Value::as_integer)
            .map_or(500, |v| {
                u64::try_from(v.clamp(100, 60_000)).unwrap_or(u64::MAX)
            }),
        server_tcp_listen: mbvd
            .and_then(|d| d.get("server"))
            .and_then(|s| s.get("tcp_listen"))
            .and_then(toml::Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map_or_else(default_daemon_server_tcp_listen, str::to_string),
    }
}

/// The removed `[mbvd.client] endpoint` key of the explicit daemon-endpoint
/// mode (issue #972): read only to log one warning, then ignored. A save
/// drops the whole `[mbvd.client]` table, like the old `[panel]` column keys.
fn warn_removed_client_endpoint(mbvd: Option<&toml::Value>) {
    let stale = mbvd
        .and_then(|d| d.get("client"))
        .and_then(|c| c.get("endpoint"))
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty());
    if stale.is_none() {
        return;
    }
    tracing::warn!(
        name: "config.mbvd.client_endpoint",
        target: "config",
        "ignoring removed [mbvd.client] endpoint; mbv attaches to the per-user local Owner automatically"
    );
}

/// Parse `[reader]` (change `add-opds-ebook-reader`, design D3): the OPDS
/// reader's display preferences. An absent, unrecognized, or out-of-range value
/// resolves to the default in its own range, so a hand-edited file cannot push
/// the reader off its scale.
pub(super) fn parse_reader_section(reader: Option<&toml::Value>) -> ReaderSettings {
    let defaults = ReaderSettings::default();
    ReaderSettings {
        epub_font_size_px: reader
            .and_then(|s| s.get("epub_font_size_px"))
            .and_then(toml::Value::as_integer)
            .and_then(|v| u16::try_from(v).ok())
            .unwrap_or(defaults.epub_font_size_px),
        epub_theme: reader
            .and_then(|s| s.get("epub_theme"))
            .and_then(toml::Value::as_str)
            .and_then(ReaderTheme::parse)
            .unwrap_or(defaults.epub_theme),
        page_fit_mode: reader
            .and_then(|s| s.get("page_fit_mode"))
            .and_then(toml::Value::as_str)
            .and_then(PageFitMode::parse)
            .unwrap_or(defaults.page_fit_mode),
        page_zoom_percent: reader
            .and_then(|s| s.get("page_zoom_percent"))
            .and_then(toml::Value::as_integer)
            .and_then(|v| u16::try_from(v).ok())
            .unwrap_or(defaults.page_zoom_percent),
    }
    .clamped()
}

pub(super) fn parse_idle_feed_section(idle_feed: Option<&toml::Value>) -> IdleFeedSettings {
    IdleFeedSettings {
        rss_url: idle_feed
            .and_then(|s| s.get("rss_url"))
            .and_then(toml::Value::as_str)
            .unwrap_or("https://novaramedia.com/feed/")
            .to_string(),
        rotation_secs: idle_feed
            .and_then(|s| s.get("rotation_interval_secs"))
            .and_then(toml::Value::as_integer)
            .map_or(10, |v| u64::try_from(v.max(1)).unwrap_or(u64::MAX)),
    }
}
