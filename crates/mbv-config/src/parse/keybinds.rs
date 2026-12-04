//! The `[keys]` table, parsed into the registry's raw section-outer shape.
use crate::ConfigError;

fn parse_prefix_chord<'a>(
    chord: &'a toml::Value,
    name: &str,
    action_id: &str,
) -> Result<&'a str, ConfigError> {
    chord.as_str().ok_or_else(|| {
        ConfigError::parse(format!(
            "keys.{name}.prefix.{action_id} must be a string chord"
        ))
    })
}

/// Parse the `[keys]` table into the raw section-outer shape:
/// `prefix` is a string chord, each other entry a per-section table whose
/// string keys are router-scope overrides and whose `prefix` sub-table
/// holds prefix-namespace assignments. Shape errors are reported here;
/// semantic validation is the registry's (`keybinds::load`).
pub(super) fn parse_raw_keybinds(
    keys: &toml::Value,
) -> Result<mbv_keybinds::RawKeybinds, ConfigError> {
    use mbv_keybinds::{RawKeybinds, RawSection};

    let table = keys
        .as_table()
        .ok_or_else(|| ConfigError::parse("keys must be a table"))?;
    let mut raw = RawKeybinds::default();
    for (name, entry) in table {
        if name == "prefix" {
            let chord = entry
                .as_str()
                .ok_or_else(|| ConfigError::parse("keys.prefix must be a string chord"))?;
            raw.prefix = Some(chord.to_string());
            continue;
        }
        let section_table = entry
            .as_table()
            .ok_or_else(|| ConfigError::parse(format!("keys.{name} must be a table")))?;
        let mut section = RawSection::default();
        for (key, value) in section_table {
            if key == "prefix" {
                let prefix_table = value.as_table().ok_or_else(|| {
                    ConfigError::parse(format!("keys.{name}.prefix must be a table"))
                })?;
                for (action_id, chord) in prefix_table {
                    let chord = parse_prefix_chord(chord, name, action_id)?;
                    section.prefix.push((action_id.clone(), chord.to_string()));
                }
                continue;
            }
            let chord = value.as_str().ok_or_else(|| {
                ConfigError::parse(format!("keys.{name}.{key} must be a string chord"))
            })?;
            section.router.push((key.clone(), chord.to_string()));
        }
        raw.sections.push((name.clone(), section));
    }
    Ok(raw)
}
