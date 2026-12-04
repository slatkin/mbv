//! The `[panel]` section: every key optional, an invalid value falling back to
//! its own default with one logged warning.
use crate::{PanelAccentColor, PanelConfig, PanelSide};
use std::num::NonZeroU16;

/// Parse `[panel]` into validated values: every key is optional,
/// and an out-of-range or malformed value falls back to its own default with
/// a logged warning while the other keys keep their values. No geometry
/// validation happens here — that needs live monitor metrics (pinwin's job).
pub(super) fn parse_panel_section(panel: Option<&toml::Value>) -> PanelConfig {
    let defaults = PanelConfig::default();
    let Some(panel) = panel else {
        return defaults;
    };
    warn_old_panel_width_keys(panel);
    PanelConfig {
        side: panel_side(panel, defaults.side),
        reserve: panel_bool(panel, "reserve", defaults.reserve),
        gutter_top: panel_gutter(panel, "gutter_top", defaults.gutter_top),
        gutter_bottom: panel_gutter(panel, "gutter_bottom", defaults.gutter_bottom),
        gutter_left: panel_gutter(panel, "gutter_left", defaults.gutter_left),
        gutter_right: panel_gutter(panel, "gutter_right", defaults.gutter_right),
        accent: panel_bool(panel, "accent", defaults.accent),
        accent_color: panel_accent_color(panel, "accent_color", defaults.accent_color),
        accent_width: panel_accent_width(panel, "accent_width", defaults.accent_width),
    }
}

/// The `[panel] cols` and `cols_expanded` keys of an earlier version: read
/// only to log one warning that names whichever of the two the file
/// still sets, then ignored, because `width` and `width_expanded` are logical
/// pixels. A save writes `[panel]` in full, so it drops them.
fn warn_old_panel_width_keys(panel: &toml::Value) {
    let present: Vec<&str> = ["cols", "cols_expanded"]
        .into_iter()
        .filter(|key| panel.get(*key).is_some())
        .collect();
    if present.is_empty() {
        return;
    }
    tracing::warn!(
        name: "config.panel.old_width_keys",
        target: "config",
        keys = %present.join(", "),
        "ignoring old [panel] column keys; they no longer set the panel width"
    );
}

fn panel_side(panel: &toml::Value, default: PanelSide) -> PanelSide {
    match panel.get("side") {
        None => default,
        Some(value) => value
            .as_str()
            .and_then(PanelSide::parse)
            .unwrap_or_else(|| panel_fallback("side", value, default)),
    }
}

fn panel_gutter(panel: &toml::Value, key: &str, default: i32) -> i32 {
    match panel.get(key) {
        None => default,
        Some(value) => value
            .as_integer()
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or_else(|| panel_fallback(key, value, default)),
    }
}

fn panel_bool(panel: &toml::Value, key: &str, default: bool) -> bool {
    match panel.get(key) {
        None => default,
        Some(value) => value
            .as_bool()
            .unwrap_or_else(|| panel_fallback(key, value, default)),
    }
}

fn panel_accent_color(
    panel: &toml::Value,
    key: &str,
    default: PanelAccentColor,
) -> PanelAccentColor {
    match panel.get(key) {
        None => default,
        Some(value) => value
            .as_str()
            .and_then(PanelAccentColor::parse)
            .unwrap_or_else(|| panel_fallback(key, value, default)),
    }
}

fn panel_accent_width(panel: &toml::Value, key: &str, default: NonZeroU16) -> NonZeroU16 {
    match panel.get(key) {
        None => default,
        Some(value) => value
            .as_integer()
            .and_then(|v| u16::try_from(v).ok())
            .and_then(NonZeroU16::new)
            .unwrap_or_else(|| panel_fallback(key, value, default)),
    }
}

fn panel_fallback<T>(key: &str, value: &toml::Value, default: T) -> T {
    tracing::warn!(
        name: "config.panel.invalid",
        target: "config",
        key = key,
        value = %value,
        "invalid [panel] value; using default"
    );
    default
}
