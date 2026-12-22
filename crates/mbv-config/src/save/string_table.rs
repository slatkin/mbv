//! The plain `[name]` table of string keys to string values: `[library_routes]`
//! and `[library_icons]` write one shape and differ only in the keys they read.

/// Write one `[name]` table of string keys to string values, or remove it when
/// `entries` is empty: an empty map leaves no table behind. Every key and value
/// stays the text it is.
pub(super) fn write_string_table(
    table: &mut toml::map::Map<String, toml::Value>,
    name: &str,
    entries: &std::collections::BTreeMap<String, String>,
) {
    if entries.is_empty() {
        table.remove(name);
        return;
    }
    let mut entries_table = toml::map::Map::new();
    for (key, value) in entries {
        entries_table.insert(key.clone(), toml::Value::String(value.clone()));
    }
    table.insert(name.to_string(), toml::Value::Table(entries_table));
}
