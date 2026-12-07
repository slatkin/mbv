//! The `[subsonic]` table and its `[subsonic.music]` settings (change
//! `add-subsonic-service`, design D6 and D8).
use super::section;
use crate::{Config, SubsonicMusicSettings};

/// The `[subsonic]` table: the setup's URL, username, and revision, then its
/// `[subsonic.music]` settings. Without a setup the whole table goes, as
/// removal leaves it — the Subsonic settings describe a library that no stored
/// setup can reach.
pub(super) fn write_subsonic_section(
    table: &mut toml::map::Map<String, toml::Value>,
    cfg: &Config,
) {
    let setup = cfg
        .subsonic_setup
        .as_ref()
        .filter(|setup| !setup.server_url.is_empty());
    let Some(setup) = setup else {
        table.remove("subsonic");
        return;
    };
    let subsonic = section(table, "subsonic");
    subsonic.insert(
        "url".to_string(),
        toml::Value::String(setup.server_url.clone()),
    );
    subsonic.insert(
        "username".to_string(),
        toml::Value::String(setup.username.clone()),
    );
    subsonic.insert(
        "revision".to_string(),
        toml::Value::Integer(i64::try_from(setup.revision).unwrap_or(i64::MAX)),
    );
    write_subsonic_music_section(subsonic, &cfg.subsonic_music);
}

/// Writes `[subsonic.music]` keys only where a setting differs from its default
/// (design D6 and D8), so the default library settings write no table at all.
/// Keys this save does not own stay in the file.
fn write_subsonic_music_section(
    subsonic: &mut toml::map::Map<String, toml::Value>,
    music: &SubsonicMusicSettings,
) {
    let music_table = section(subsonic, "music");
    if music.is_album_only() {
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
