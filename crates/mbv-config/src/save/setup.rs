//! The setup keys every Service's `[<service>]` table carries, shared by the
//! settings save and the transactional setup saves.
use super::section;

/// Writes the two keys both Service setups own — the `url` and the committed
/// `revision` — into an already-resolved section table. A caller that also
/// owns other keys (Subsonic's and OPDS's `username`) writes them itself.
pub(crate) fn write_setup_url_and_revision(
    section: &mut toml::map::Map<String, toml::Value>,
    server_url: &str,
    revision: u64,
) {
    section.insert(
        "url".to_string(),
        toml::Value::String(server_url.to_string()),
    );
    section.insert(
        "revision".to_string(),
        toml::Value::Integer(i64::try_from(revision).unwrap_or(i64::MAX)),
    );
}

/// Drop a Service's setup keys from its existing `[<section_name>]` table, and
/// the table itself when nothing else is left in it. A key this save does not
/// own — another Service's settings inside the same table above all — stays.
/// A section that is not a table is not one this save wrote: it goes whole.
pub(crate) fn remove_setup_keys(
    table: &mut toml::map::Map<String, toml::Value>,
    section_name: &str,
    keys: &[&str],
) {
    if !table.get(section_name).is_some_and(toml::Value::is_table) {
        table.remove(section_name);
        return;
    }
    let setup = section(table, section_name);
    for key in keys {
        setup.remove(*key);
    }
    if setup.is_empty() {
        table.remove(section_name);
    }
}
