//! The `[subsonic]` table and its `[subsonic.music]` settings (change
//! `add-subsonic-service`, design D6 and D8).
use super::{section, write_setup_url_and_revision};
use crate::{Config, SubsonicMusicSettings, subsonic_lifecycle::SUBSONIC_SETUP_KEYS};

/// The `[subsonic]` table: the setup's URL, username, and revision, then its
/// `[subsonic.music]` settings. Without a setup only the setup keys go, as a
/// removal leaves them: `[subsonic.music]` holds settings the user set on
/// purpose, and they outlive the setup they were entered with.
pub(super) fn write_subsonic_section(
    table: &mut toml::map::Map<String, toml::Value>,
    cfg: &Config,
) {
    let setup = cfg
        .subsonic_setup
        .as_ref()
        .filter(|setup| !setup.server_url.is_empty());
    let Some(setup) = setup else {
        remove_subsonic_setup_keys(table);
        return;
    };
    let subsonic = section(table, "subsonic");
    write_setup_url_and_revision(subsonic, &setup.server_url, setup.revision);
    subsonic.insert(
        "username".to_string(),
        toml::Value::String(setup.username.clone()),
    );
    write_subsonic_music_section(subsonic, &cfg.subsonic_music);
}

/// Drop the setup keys from an existing `[subsonic]` table, and the table
/// itself when nothing else is left in it. Every other key — the
/// `[subsonic.music]` sub-table above all — stays.
fn remove_subsonic_setup_keys(table: &mut toml::map::Map<String, toml::Value>) {
    if !table.get("subsonic").is_some_and(toml::Value::is_table) {
        table.remove("subsonic");
        return;
    }
    let subsonic = section(table, "subsonic");
    for key in SUBSONIC_SETUP_KEYS {
        subsonic.remove(key);
    }
    if subsonic.is_empty() {
        table.remove("subsonic");
    }
}

/// Writes `[subsonic.music]` keys only where a setting differs from its default
/// (design D6 and D8), so the default library settings write no table at all.
/// Keys this save does not own stay in the file.
fn write_subsonic_music_section(
    subsonic: &mut toml::map::Map<String, toml::Value>,
    music: &SubsonicMusicSettings,
) {
    let music_table = section(subsonic, "music");
    if music.levels == SubsonicMusicSettings::default().levels {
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
    if music.aggregate_name == SubsonicMusicSettings::default().aggregate_name {
        music_table.remove("aggregate_name");
    } else {
        music_table.insert(
            "aggregate_name".to_string(),
            toml::Value::String(music.aggregate_name.clone()),
        );
    }
    if music_table.is_empty() {
        subsonic.remove("music");
    }
}
