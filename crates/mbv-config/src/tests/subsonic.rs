//! The `[subsonic]` save path (change `add-subsonic-service`, design D8): a
//! settings save writes the setup and its music settings, a default music
//! section writes no table, and a save without a setup drops the setup keys
//! and keeps the music table. The save helper is `cfg(test)`-only, so these
//! stay beside it; the parse contract is in `tests/config/subsonic.rs`.

use crate::{Config, SubsonicMusicSettings, SubsonicSetup};

/// A configuration holding a Subsonic setup with its music settings off their
/// defaults.
fn subsonic_config() -> Config {
    Config {
        subsonic_setup: Some(SubsonicSetup::new(
            "https://music.example.test/",
            "  alice ",
        )),
        subsonic_music: SubsonicMusicSettings {
            levels: vec!["group".to_string(), "album".to_string()],
            aggregate_libraries: false,
            aggregate_name: "My Music".to_string(),
        },
        ..Config::default()
    }
}

/// Contract: the settings save round-trips the setup and its music settings
/// through a real file.
#[test]
fn a_settings_save_round_trips_the_subsonic_table() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    let cfg = subsonic_config();
    crate::save_config_settings_at(&cfg, &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    let reloaded = crate::parse_config(&text).unwrap();
    assert_eq!(reloaded.subsonic_setup, cfg.subsonic_setup);
    assert_eq!(reloaded.subsonic_music, cfg.subsonic_music);
}

/// Contract: the music defaults write no `[subsonic.music]` table, so the file
/// names only what the user changed, and the defaults read back.
#[test]
fn the_music_defaults_write_no_table() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    let cfg = Config {
        subsonic_setup: Some(SubsonicSetup::new("https://music.example.test", "alice")),
        ..Config::default()
    };
    crate::save_config_settings_at(&cfg, &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    let saved: toml::Value = toml::from_str(&text).unwrap();
    assert!(
        saved["subsonic"].get("music").is_none(),
        "no [subsonic.music] table is written:\n{text}"
    );
    let reloaded = crate::parse_config(&text).unwrap();
    assert_eq!(reloaded.subsonic_music, SubsonicMusicSettings::default());
}

/// Contract: the album-only choice is off the default, so the save writes it and
/// it reads back.
#[test]
fn the_album_only_layout_is_saved() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    let mut cfg = subsonic_config();
    cfg.subsonic_music.levels = vec!["album".to_string()];
    crate::save_config_settings_at(&cfg, &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    let reloaded = crate::parse_config(&text).unwrap();
    assert_eq!(reloaded.subsonic_music.levels, ["album"]);
}

/// Contract: a save without a setup drops the setup keys and keeps
/// `[subsonic.music]`, whose settings belong to the user and outlive the setup
/// they were entered with.
#[test]
fn a_save_without_a_setup_keeps_the_music_table() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    crate::save_config_settings_at(&subsonic_config(), &path).unwrap();
    crate::save_config_settings_at(&Config::default(), &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    let saved = crate::parse_config(&text).unwrap();
    assert!(
        saved.subsonic_setup.is_none(),
        "the setup keys rolled out:\n{text}"
    );
    assert_eq!(saved.subsonic_music.levels, ["group", "album"]);
    assert!(!saved.subsonic_music.aggregate_libraries);
}
