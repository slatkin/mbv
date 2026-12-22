//! The `[emby]` library settings, their per-type aggregation sub-tables, the
//! legacy `[library]` fallback, `[library_routes]`, and `[library_icons]`.
use super::LibrarySettings;
use crate::LibraryAggregation;

/// Emby library settings live in `[emby]` and `[emby.<type>]`; the old
/// `[library]` keys are a per-key fallback (add-subsonic-service D8). Every
/// legacy read is recorded in `legacy_keys` for the single warning below.
pub(super) fn parse_library_section(
    emby: Option<&toml::Value>,
    legacy: Option<&toml::Value>,
    legacy_keys: &mut Vec<String>,
) -> LibrarySettings {
    let emby_music = emby.and_then(|e| e.get("music"));
    let legacy_music = legacy.and_then(|l| l.get("music"));
    LibrarySettings {
        hidden_libraries: library_string_array(
            emby.and_then(|e| e.get("hidden_libraries")),
            legacy.and_then(|l| l.get("hidden_libraries")),
            "hidden_libraries",
            "[library]",
            legacy_keys,
        )
        .map_or_else(
            || vec!["live tv".into()],
            |arr| arr.iter().map(|s| s.to_lowercase()).collect(),
        ),
        music_levels: library_string_array(
            emby_music.and_then(|m| m.get("levels")),
            legacy_music.and_then(|m| m.get("levels")),
            "levels",
            "[library.music]",
            legacy_keys,
        )
        .unwrap_or_default(),
        feed_view_libraries: library_string_array(
            emby.and_then(|e| e.get("feed_view_libraries")),
            legacy.and_then(|l| l.get("feed_view_libraries")),
            "feed_view_libraries",
            "[library]",
            legacy_keys,
        )
        .map(|arr| arr.iter().map(|s| s.to_lowercase()).collect())
        .unwrap_or_default(),
    }
}

/// One warning for every legacy `[library]` key the parse used, naming each
/// old key: a save writes only `[emby]`, so the file shows the migration once.
pub(super) fn warn_legacy_library_keys(legacy_keys: &[String]) {
    if legacy_keys.is_empty() {
        return;
    }
    tracing::warn!(
        name: "config.library.legacy_key",
        target: "config",
        keys = %legacy_keys.join(", "),
        "reading Emby library settings from old [library] keys; a save moves them to [emby]"
    );
}

/// Reads one string-array key from the new `[emby]` place first and the legacy
/// `[library]` place second; a legacy read is recorded as `"<table>.<key>"`.
/// A present but unreadable new value takes the default, not the old value.
fn library_string_array(
    new_value: Option<&toml::Value>,
    legacy_value: Option<&toml::Value>,
    key: &str,
    legacy_table: &str,
    legacy_keys: &mut Vec<String>,
) -> Option<Vec<String>> {
    if let Some(value) = new_value {
        return value.as_array().map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .map(String::from)
                .collect()
        });
    }
    legacy_value.and_then(toml::Value::as_array).map(|arr| {
        legacy_keys.push(format!("{legacy_table}.{key}"));
        arr.iter()
            .filter_map(|v| v.as_str())
            .map(String::from)
            .collect()
    })
}

/// Per-type aggregation settings from the `[emby.<type>]` sub-tables, with the
/// `[library.<type>]` sub-tables as the per-key fallback. Every sub-table of
/// either place is a collection-type section (`music` also carries `levels`);
/// a non-table value or an unreadable setting keeps the default.
pub(super) fn parse_library_aggregation(
    emby: Option<&toml::Value>,
    legacy: Option<&toml::Value>,
    legacy_keys: &mut Vec<String>,
) -> std::collections::BTreeMap<String, LibraryAggregation> {
    let mut types: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for place in [emby, legacy] {
        if let Some(table) = place.and_then(toml::Value::as_table) {
            types.extend(
                table
                    .iter()
                    .filter(|(_, value)| value.is_table())
                    .map(|(key, _)| key.clone()),
            );
        }
    }
    types
        .into_iter()
        .map(|collection_type| {
            let new_section = emby
                .and_then(|e| e.get(&collection_type))
                .and_then(toml::Value::as_table);
            let old_section = legacy
                .and_then(|l| l.get(&collection_type))
                .and_then(toml::Value::as_table);
            let mut legacy_read = false;
            let aggregate_libraries = aggregation_bool(
                new_section.and_then(|s| s.get("aggregate_libraries")),
                old_section.and_then(|s| s.get("aggregate_libraries")),
                &mut legacy_read,
            )
            .unwrap_or(true);
            let aggregate_name = aggregation_str(
                new_section.and_then(|s| s.get("aggregate_name")),
                old_section.and_then(|s| s.get("aggregate_name")),
                &mut legacy_read,
            );
            if legacy_read {
                legacy_keys.push(format!("[library.{collection_type}]"));
            }
            (
                collection_type,
                LibraryAggregation {
                    aggregate_libraries,
                    aggregate_name,
                },
            )
        })
        .collect()
}

fn aggregation_bool(
    new_value: Option<&toml::Value>,
    legacy_value: Option<&toml::Value>,
    legacy_read: &mut bool,
) -> Option<bool> {
    if let Some(value) = new_value {
        return value.as_bool();
    }
    match legacy_value.and_then(toml::Value::as_bool) {
        Some(value) => {
            *legacy_read = true;
            Some(value)
        }
        None => None,
    }
}

fn aggregation_str(
    new_value: Option<&toml::Value>,
    legacy_value: Option<&toml::Value>,
    legacy_read: &mut bool,
) -> Option<String> {
    if let Some(value) = new_value {
        return value
            .as_str()
            .filter(|name| !name.is_empty())
            .map(String::from);
    }
    match legacy_value.and_then(toml::Value::as_str) {
        Some(name) if !name.is_empty() => {
            *legacy_read = true;
            Some(String::from(name))
        }
        _ => None,
    }
}

/// Read one `[name]` table of string keys to string values, with `key` mapping
/// a written key to the key the map is looked up by: `[library_routes]`
/// lowercases its library names and `[library_icons]` keeps its keys exactly as
/// written. A non-string value is dropped.
fn parse_string_table(
    value: Option<&toml::Value>,
    key: impl Fn(&str) -> String,
) -> std::collections::BTreeMap<String, String> {
    value
        .and_then(|v| v.as_table())
        .map(|table| {
            table
                .iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (key(k), s.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn parse_library_routes_section(
    value: Option<&toml::Value>,
) -> std::collections::BTreeMap<String, String> {
    parse_string_table(value, str::to_lowercase)
}

/// Reads `[library_icons]`: `"<service>:<library id>"` to an icon key. Both the
/// key and the value stay exactly as written, so an icon key this build does not
/// know stays saved and acts as the automatic icon.
pub(super) fn parse_library_icons_section(
    value: Option<&toml::Value>,
) -> std::collections::BTreeMap<String, String> {
    parse_string_table(value, str::to_string)
}
