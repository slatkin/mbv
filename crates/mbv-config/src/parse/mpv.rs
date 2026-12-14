//! The `[mpv]` section: every key optional, each resolving to its own default.
use super::MpvSettings;
use crate::{
    ConfigError, DEFAULT_VIDEO_CACHE_BACK_MB, DEFAULT_VIDEO_CACHE_FORWARD_MB,
    default_audio_pipe_path, is_valid_audio_device,
};

pub(super) fn parse_mpv_section(misc: Option<&toml::Value>) -> Result<MpvSettings, ConfigError> {
    Ok(MpvSettings {
        show_audio_window: mpv_bool(misc, "show_audio_window"),
        video_in_window: mpv_bool(misc, "video_in_window"),
        use_mpv_config: mpv_bool(misc, "use_mpv_config"),
        video_cache_forward_mb: mpv_cache_size(
            misc,
            "video_cache_forward_mb",
            DEFAULT_VIDEO_CACHE_FORWARD_MB,
        ),
        video_cache_back_mb: mpv_cache_size(
            misc,
            "video_cache_back_mb",
            DEFAULT_VIDEO_CACHE_BACK_MB,
        ),
        audio_pipe_enabled: mpv_bool(misc, "audio_pipe_enabled"),
        audio_pipe_path: mpv_audio_pipe_path(misc),
        audio_pipe_samplerate: mpv_audio_pipe_samplerate(misc),
        audio_pipe_bitdepth: mpv_audio_pipe_bitdepth(misc),
        audio_pipe_playout_delay_ms: mpv_audio_pipe_playout_delay(misc)?,
        audio_device: mpv_audio_device(misc)?,
        no_scripts: mpv_bool(misc, "no_scripts"),
        autoload: mpv_bool(misc, "autoload"),
    })
}

fn mpv_bool(misc: Option<&toml::Value>, key: &str) -> bool {
    misc.and_then(|m| m.get(key))
        .and_then(toml::Value::as_bool)
        .unwrap_or(false)
}

fn mpv_cache_size(misc: Option<&toml::Value>, key: &str, default: u32) -> u32 {
    misc.and_then(|m| m.get(key))
        .and_then(toml::Value::as_integer)
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| *v > 0)
        .unwrap_or(default)
}

fn mpv_audio_pipe_path(misc: Option<&toml::Value>) -> String {
    misc.and_then(|m| m.get("audio_pipe_path"))
        .and_then(toml::Value::as_str)
        .map_or_else(default_audio_pipe_path, str::to_string)
}

fn mpv_audio_pipe_samplerate(misc: Option<&toml::Value>) -> u32 {
    misc.and_then(|m| m.get("audio_pipe_samplerate"))
        .and_then(toml::Value::as_integer)
        .map_or(192_000, |v| u32::try_from(v.max(1)).unwrap_or(u32::MAX))
}

fn mpv_audio_pipe_bitdepth(misc: Option<&toml::Value>) -> u8 {
    misc.and_then(|m| m.get("audio_pipe_bitdepth"))
        .and_then(toml::Value::as_integer)
        .map_or(32, |v| match v {
            16 | 24 | 32 => u8::try_from(v).expect("bit depth is bounded to 16, 24, or 32"),
            _ => 32,
        })
}

fn mpv_audio_pipe_playout_delay(misc: Option<&toml::Value>) -> Result<Option<u64>, ConfigError> {
    match misc
        .and_then(|m| m.get("audio_pipe_playout_delay_ms"))
        .and_then(toml::Value::as_integer)
    {
        Some(value) if value < 0 => Err(ConfigError::parse(
            "mpv.audio_pipe_playout_delay_ms must be nonnegative",
        )),
        Some(value) => Ok(Some(
            u64::try_from(value).expect("negative values were rejected"),
        )),
        None => Ok(None),
    }
}

fn mpv_audio_device(misc: Option<&toml::Value>) -> Result<String, ConfigError> {
    match misc.and_then(|m| m.get("audio_device")) {
        None => Ok("alsa".to_string()),
        Some(value) => match value.as_str() {
            Some(value) if is_valid_audio_device(value) => Ok(value.to_string()),
            _ => Err(ConfigError::parse(format!(
                "mpv.audio_device must be \"alsa\" or start with \"alsa/\", got {value:?}"
            ))),
        },
    }
}
