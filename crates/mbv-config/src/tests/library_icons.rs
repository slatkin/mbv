//! `[library_icons]` config save (change `add-miniview-navigation-rail`, design
//! D6).
//!
//! The table is its own `ConfigSection`: only `App::set_library_icon`'s write
//! touches it, so a settings save from a stale snapshot neither rewrites
//! another window's choice nor erases the table. The section write needs the
//! `cfg(test)`-only temp config directory and `save_config_section_at`, so
//! these tests live here, as the `[keys]` section save's do.

#[cfg(test)]
use crate::{ConfigSection, TestStateDirGuard, config_path, parse_config, save_config_section_at};

/// Contract (design D6): `[library_icons]` loads one entry per overridden
/// library, and its section save writes the table back beside every other
/// table.
#[test]
fn the_table_round_trips_beside_the_other_tables() {
    let _guard = TestStateDirGuard::new();
    std::fs::write(
        config_path(),
        concat!(
            "[library_routes]\n",
            "music = \"tcp://192.168.0.104:47788\"\n\n",
            "[library_icons]\n",
            "\"emby:1234\" = \"trophy\"\n",
            "\"audiobookshelf:books\" = \"audiobooks\"\n",
        ),
    )
    .unwrap();

    let cfg = parse_config(&std::fs::read_to_string(config_path()).unwrap()).unwrap();
    assert_eq!(
        cfg.library_icons.get("emby:1234").map(String::as_str),
        Some("trophy")
    );

    save_config_section_at(&cfg, &config_path(), ConfigSection::LibraryIcons).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    let reparsed = parse_config(&saved).unwrap();
    assert_eq!(reparsed.library_icons, cfg.library_icons);
    assert_eq!(
        reparsed.library_routes.get("music").map(String::as_str),
        Some("tcp://192.168.0.104:47788"),
        "[library_icons] keeps every other table:\n{saved}"
    );
}

/// Contract (design D6): an icon key this build does not know is kept as text,
/// so it stays saved and reads as the automatic icon downstream.
#[test]
fn an_unknown_icon_key_stays_saved() {
    let _guard = TestStateDirGuard::new();
    std::fs::write(
        config_path(),
        "[library_icons]\n\"emby:1234\" = \"not-a-known-icon\"\n",
    )
    .unwrap();

    let cfg = parse_config(&std::fs::read_to_string(config_path()).unwrap()).unwrap();
    save_config_section_at(&cfg, &config_path(), ConfigSection::LibraryIcons).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(
        saved.contains("\"emby:1234\" = \"not-a-known-icon\""),
        "an unknown icon key stays saved:\n{saved}"
    );
}
