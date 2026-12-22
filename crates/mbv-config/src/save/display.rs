//! The `[display]` table: the keys a settings save owns, and the keys a UI
//! holds in its own state and saves through its own write.
use super::{Config, ConfigError, config_path, read_config_doc, section};
use crate::atomic_replace::write_bytes_atomically;
use crate::snapcast_setup::lock_config_at;

/// The `[display]` keys [`Config`] owns, written by a settings save. The keys
/// a UI writes from its own state (`image_cache_size`, `use_nerd_fonts`,
/// `indicator_style`, `visualizer_glyph`, `image_protocol`) are NOT written
/// here: [`save_display_settings`] owns them, as the Keys editor's section
/// write owns `[keys]` (PR 1091 review, 2026-12-03).
pub(super) fn write_display_section(table: &mut toml::map::Map<String, toml::Value>, cfg: &Config) {
    let display = section(table, "display");
    display.insert(
        "system_notifications".to_string(),
        toml::Value::Boolean(cfg.system_notifications),
    );
    display.insert(
        "mouse_support".to_string(),
        toml::Value::Boolean(cfg.mouse_support),
    );
}

/// The `[display]` keys a UI owns. Written only by
/// [`save_display_settings_at`], which holds the shared config lock, so a
/// settings save from another process can never put its stale copy of these
/// keys back over them.
///
/// `visualizer_glyph` is written as given: one printable cell wide is the
/// caller's contract (`mbv-client-core`'s `validated_visualizer_glyph`
/// normalises it, and the same normalisation applies on read, so a file
/// written with any other glyph still reads back as a valid one).
fn write_ui_display_section(
    table: &mut toml::map::Map<String, toml::Value>,
    display: &UiDisplay,
    path: &std::path::Path,
) -> Result<(), ConfigError> {
    let entry = table
        .entry("display".to_string())
        .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
    let Some(display_table) = entry.as_table_mut() else {
        return Err(ConfigError::save(format!(
            "update {}: display is not a table",
            path.display()
        )));
    };
    display_table.insert(
        "image_cache_size".to_string(),
        toml::Value::Integer(i64::try_from(display.image_cache_size).unwrap_or(i64::MAX)),
    );
    display_table.insert(
        "use_nerd_fonts".to_string(),
        toml::Value::Boolean(display.use_nerd_fonts),
    );
    display_table.insert(
        "indicator_style".to_string(),
        toml::Value::String(display.indicator_style.clone()),
    );
    display_table.insert(
        "visualizer_glyph".to_string(),
        toml::Value::String(display.visualizer_glyph.clone()),
    );
    if let Some(protocol) = &display.image_protocol {
        display_table.insert(
            "image_protocol".to_string(),
            toml::Value::String(protocol.clone()),
        );
    } else {
        // The retired per-surface key goes with it: both name the same
        // protocol, and a stale `card_image_protocol` would win the read
        // that falls back to it.
        display_table.remove("image_protocol");
        display_table.remove("card_image_protocol");
    }
    Ok(())
}

/// The `[display]` keys a UI holds in its own state and saves on their own,
/// rather than through [`Config`]: the image cache size, Nerd Font glyphs,
/// the indicator style, the visualizer glyph, and the cover-image protocol.
///
/// The write is [`save_display_settings`], which takes the shared config
/// lock; a settings save never writes these keys, so a stale settings save
/// from one Client cannot revert a display change another Client made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiDisplay {
    /// Decoded cover images the disk and memory caches keep.
    pub image_cache_size: usize,
    /// Whether Nerd Font icon glyphs are drawn.
    pub use_nerd_fonts: bool,
    /// The indicator style name, e.g. `"keyvalue"`.
    pub indicator_style: String,
    /// The visualizer glyph. One printable cell wide is the caller's
    /// contract: `mbv-client-core`'s `validated_visualizer_glyph` normalises
    /// it, and the same normalisation applies on read.
    pub visualizer_glyph: String,
    /// The cover-image protocol. `None` removes both `image_protocol` and the
    /// retired `card_image_protocol`.
    pub image_protocol: Option<String>,
}

/// Write only the [`UiDisplay`] keys of `[display]`, leaving every other key
/// in the file — including the settings save's own `[display]` keys — exactly
/// as another client last wrote it.
pub fn save_display_settings(display: &UiDisplay) -> Result<(), ConfigError> {
    save_display_settings_at(display, &config_path())
}

pub(crate) fn save_display_settings_at(
    display: &UiDisplay,
    path: &std::path::Path,
) -> Result<(), ConfigError> {
    // The same shared lock as the settings and section saves: this is a
    // whole-doc read-modify-write too, so a display save must not put a
    // `[snapcast]` table, a section, or a Server setup it read before
    // another process committed back over it (PR 1091 review, 2026-12-03).
    let _guard = lock_config_at(path)?;
    let mut doc = read_config_doc(path)?;
    let Some(table) = doc.as_table_mut() else {
        return Err(ConfigError::save(format!(
            "update {}: root is not a table",
            path.display()
        )));
    };
    write_ui_display_section(table, display, path)?;
    let s = toml::to_string(&doc)
        .map_err(|e| ConfigError::save(format!("serialize {}: {e}", path.display())))?;
    // The process-unique temporary path, not `write_config_text_at`'s shared
    // `config.toml.tmp`: the GUI Client and the Owner daemon both save here,
    // and two processes must never write through one temporary file even if
    // the lock file is lost or stale.
    write_bytes_atomically(path, s.as_bytes())
        .map_err(|error| ConfigError::save(format!("write {}: {error}", path.display())))
}
