//! The `[library_icons]` table: one icon key per `"<service>:<library id>"`
//! (change `add-miniview-navigation-rail`, design D6).
use super::rewrite_config_doc_at;
use crate::ConfigError;
use std::collections::BTreeMap;

/// Write only `[library_icons]` at `path`, leaving every other table as another
/// process last wrote it. An empty map removes the table.
pub fn save_library_icons_at(
    path: &std::path::Path,
    icons: &BTreeMap<String, String>,
) -> Result<(), ConfigError> {
    rewrite_config_doc_at(path, |table| write_library_icons_table(table, icons))
}

/// Write the table whole: the value stays the text that was read, so an icon key
/// this build does not know stays saved and acts as the automatic icon.
pub(super) fn write_library_icons_table(
    table: &mut toml::map::Map<String, toml::Value>,
    icons: &BTreeMap<String, String>,
) {
    if icons.is_empty() {
        table.remove("library_icons");
        return;
    }
    let mut icons_table = toml::map::Map::new();
    for (library, icon) in icons {
        icons_table.insert(library.clone(), toml::Value::String(icon.clone()));
    }
    table.insert("library_icons".to_string(), toml::Value::Table(icons_table));
}
