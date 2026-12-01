//! `[panel]` layout settings for the pinned panel.
//!
//! Values are validated here with plain Rust range checks only; whether a
//! layout actually fits the output needs live monitor metrics, so it is
//! `pinwin`'s call (`Panel::start` / `Panel::apply_layout_animated`), never
//! `mbv-config`'s.

use std::num::NonZeroU16;

/// The screen edge the pinned panel docks to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PanelSide {
    /// Docked to the left edge.
    #[default]
    Left,
    /// Docked to the right edge.
    Right,
}

impl PanelSide {
    /// The `[panel] side` value as written to `config.toml`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            PanelSide::Left => "left",
            PanelSide::Right => "right",
        }
    }

    /// Parse a `side` value from config; unknown values yield `None` so
    /// callers fall back to `PanelSide::default()`.
    #[must_use]
    pub fn parse(s: &str) -> Option<PanelSide> {
        match s.trim().to_ascii_lowercase().as_str() {
            "left" => Some(PanelSide::Left),
            "right" => Some(PanelSide::Right),
            _ => None,
        }
    }
}

/// The `[panel] accent_color` default.
pub const DEFAULT_PANEL_ACCENT_COLOR: PanelAccentColor = PanelAccentColor([0xda, 0xbc, 0x7f]);
/// The `[panel] accent_width` default in pixels (`pinned-panel-focus-accent`).
pub const DEFAULT_PANEL_ACCENT_WIDTH: NonZeroU16 = NonZeroU16::MIN;

/// The `[panel] accent_color` value: an RGB triple parsed from `"#RRGGBB"` or
/// `"RRGGBB"` and displayed as `#rrggbb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelAccentColor(pub [u8; 3]);

impl PanelAccentColor {
    /// Parse an `accent_color` value from config; a malformed value yields
    /// `None` so callers fall back to `DEFAULT_PANEL_ACCENT_COLOR`.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        let hex = s.strip_prefix('#').unwrap_or(s);
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
        Some(Self([r, g, b]))
    }
}

impl std::fmt::Display for PanelAccentColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.0[0], self.0[1], self.0[2])
    }
}

/// The `[panel]` section: docking side, whether the collapsed panel reserves
/// its strip, four gutters in logical pixels (negative values are allowed),
/// and the focus accent stroke (flag, colour, width in pixels). Every value is
/// already validated; an out-of-range or malformed TOML value was replaced
/// with its default while parsing. The pinned widths and the terminal argv
/// are TUI-only, so they are not parsed here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanelConfig {
    /// The edge the panel docks to.
    pub side: PanelSide,
    /// Whether the collapsed panel reserves a strip beside it (pushes the
    /// tiled windows); `false` makes it cover them instead. The expanded
    /// width always covers. The `Reserve space` F2 row edits this.
    pub reserve: bool,
    /// Inset from the output's top edge.
    pub gutter_top: i32,
    /// Inset from the output's bottom edge.
    pub gutter_bottom: i32,
    /// Inset from the output's left edge.
    pub gutter_left: i32,
    /// Inset from the output's right edge.
    pub gutter_right: i32,
    /// Whether the focus accent stroke is drawn.
    pub accent: bool,
    /// The focus accent stroke's colour.
    pub accent_color: PanelAccentColor,
    /// The focus accent stroke's width in pixels.
    pub accent_width: NonZeroU16,
}

impl Default for PanelConfig {
    fn default() -> Self {
        Self {
            side: PanelSide::Left,
            reserve: true,
            gutter_top: 0,
            gutter_bottom: 0,
            gutter_left: 0,
            gutter_right: 0,
            accent: true,
            accent_color: DEFAULT_PANEL_ACCENT_COLOR,
            accent_width: DEFAULT_PANEL_ACCENT_WIDTH,
        }
    }
}
