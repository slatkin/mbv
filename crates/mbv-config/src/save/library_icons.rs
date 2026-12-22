//! The `[library_icons]` table: one icon key per `"<service>:<library id>"`
//! (change `add-miniview-navigation-rail`, design D6).
use std::collections::BTreeMap;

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
