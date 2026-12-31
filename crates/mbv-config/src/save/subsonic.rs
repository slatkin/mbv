//! The `[subsonic]` table and its `[subsonic.music]` settings (change
//! `add-subsonic-service`, design D6 and D8).
use super::{remove_setup_keys, section, write_setup_url_and_revision};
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
        remove_setup_keys(table, "subsonic", &SUBSONIC_SETUP_KEYS);
        return;
    };
    let subsonic = section(table, "subsonic");
    write_setup_url_and_revision(subsonic, &setup.server_url, setup.revision);
    subsonic.insert(
        "username".to_string(),
        toml::Value::String(setup.username.clone()),
    );
    write_folder_music_section(
        subsonic,
        &cfg.subsonic_music.levels,
        cfg.subsonic_music.aggregate_libraries,
        &cfg.subsonic_music.aggregate_name,
        &SubsonicMusicSettings::default().levels,
        &SubsonicMusicSettings::default().aggregate_name,
    );
}

/// Writes `[<service>.music]` keys only where a setting differs from its
/// default (Subsonic design D6/D8; Filesystem design D2), so the default
/// library settings write no table at all. Keys this save does not own stay in
/// the file.
pub(super) fn write_folder_music_section(
    parent: &mut toml::map::Map<String, toml::Value>,
    levels: &[String],
    aggregate_libraries: bool,
    aggregate_name: &str,
    default_levels: &[String],
    default_aggregate_name: &str,
) {
    let music_table = section(parent, "music");
    if levels == default_levels {
        music_table.remove("levels");
    } else {
        music_table.insert(
            "levels".to_string(),
            toml::Value::Array(
                levels
                    .iter()
                    .map(|level| toml::Value::String(level.clone()))
                    .collect(),
            ),
        );
    }
    if aggregate_libraries {
        music_table.remove("aggregate_libraries");
    } else {
        music_table.insert(
            "aggregate_libraries".to_string(),
            toml::Value::Boolean(false),
        );
    }
    if aggregate_name == default_aggregate_name {
        music_table.remove("aggregate_name");
    } else {
        music_table.insert(
            "aggregate_name".to_string(),
            toml::Value::String(aggregate_name.to_owned()),
        );
    }
    if music_table.is_empty() {
        parent.remove("music");
    }
}
