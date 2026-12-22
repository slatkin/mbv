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

/// Write one `key` of the `[name]` table to `value`, or remove that one key
/// when `value` is `None`, and leave every other key of the table exactly as
/// the file holds it: the entries are read back from the document, so a key
/// another window wrote stays. A table this leaves empty is removed, as
/// [`write_string_table`] removes an empty one.
pub(super) fn write_string_table_entry(
    table: &mut toml::map::Map<String, toml::Value>,
    name: &str,
    key: &str,
    value: Option<&str>,
) {
    let mut entries: std::collections::BTreeMap<String, String> = table
        .get(name)
        .and_then(toml::Value::as_table)
        .map(|on_disk| {
            on_disk
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default();
    match value {
        Some(value) => {
            entries.insert(key.to_string(), value.to_string());
        }
        None => {
            entries.remove(key);
        }
    }
    write_string_table(table, name, &entries);
}
