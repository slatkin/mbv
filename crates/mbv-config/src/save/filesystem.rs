//! The `[filesystem]` table and its `[filesystem.music]` settings (change
//! `add-filesystem-service`, design D2).
use super::section;
use crate::{Config, FilesystemMusicSettings};

/// The `[filesystem]` table: the folders, the revision raised once for each
/// folder add or remove, then its `[filesystem.music]` settings. An absent
/// folder list and an absent revision write no key, which is the value the
/// parser reads back, and a table left empty goes whole. Keys this save does
/// not own stay in the file, as they do in the Subsonic tables.
pub(super) fn write_filesystem_section(
    table: &mut toml::map::Map<String, toml::Value>,
    cfg: &Config,
) {
    let filesystem = section(table, "filesystem");
    if cfg.filesystem.folders.is_empty() {
        filesystem.remove("folders");
    } else {
        filesystem.insert(
            "folders".to_string(),
            toml::Value::Array(
                cfg.filesystem
                    .folders
                    .iter()
                    .map(|folder| toml::Value::String(folder.to_string_lossy().into_owned()))
                    .collect(),
            ),
        );
    }
    if cfg.filesystem.revision == 0 {
        filesystem.remove("revision");
    } else {
        filesystem.insert(
            "revision".to_string(),
            toml::Value::Integer(i64::try_from(cfg.filesystem.revision).unwrap_or(i64::MAX)),
        );
    }
    write_filesystem_music_section(filesystem, &cfg.filesystem.music);
    if filesystem.is_empty() {
        table.remove("filesystem");
    }
}

/// Writes `[filesystem.music]` keys only where a setting differs from its
/// default (design D2), so the default library settings write no table at all.
/// Keys this save does not own stay in the file.
fn write_filesystem_music_section(
    filesystem: &mut toml::map::Map<String, toml::Value>,
    music: &FilesystemMusicSettings,
) {
    let music_table = section(filesystem, "music");
    if music.levels == FilesystemMusicSettings::default().levels {
        music_table.remove("levels");
    } else {
        music_table.insert(
            "levels".to_string(),
            toml::Value::Array(
                music
                    .levels
                    .iter()
                    .map(|level| toml::Value::String(level.clone()))
                    .collect(),
            ),
        );
    }
    if music.aggregate_libraries {
        music_table.remove("aggregate_libraries");
    } else {
        music_table.insert(
            "aggregate_libraries".to_string(),
            toml::Value::Boolean(false),
        );
    }
    if music.aggregate_name == FilesystemMusicSettings::default().aggregate_name {
        music_table.remove("aggregate_name");
    } else {
        music_table.insert(
            "aggregate_name".to_string(),
            toml::Value::String(music.aggregate_name.clone()),
        );
    }
    if music_table.is_empty() {
        filesystem.remove("music");
    }
}
