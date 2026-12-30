//! The `[filesystem]` table and its `[filesystem.music]` settings (change
//! `add-filesystem-service`, design D2).
use super::{section, subsonic::write_folder_music_section};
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
    match cfg
        .filesystem
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        Some(name) => {
            filesystem.insert("name".to_string(), toml::Value::String(name.to_owned()));
        }
        None => {
            filesystem.remove("name");
        }
    }
    if cfg.filesystem.revision == 0 {
        filesystem.remove("revision");
    } else {
        filesystem.insert(
            "revision".to_string(),
            toml::Value::Integer(i64::try_from(cfg.filesystem.revision).unwrap_or(i64::MAX)),
        );
    }
    let defaults = FilesystemMusicSettings::default();
    write_folder_music_section(
        filesystem,
        &cfg.filesystem.music.levels,
        cfg.filesystem.music.aggregate_libraries,
        &cfg.filesystem.music.aggregate_name,
        &defaults.levels,
        &defaults.aggregate_name,
    );
    if filesystem.is_empty() {
        table.remove("filesystem");
    }
}
