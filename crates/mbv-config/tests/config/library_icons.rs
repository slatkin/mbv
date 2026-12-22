//! The `[library_icons]` table (change `add-miniview-navigation-rail`, design
//! D6): one icon key per `"<service>:<library id>"`, kept as text so an icon
//! key this build does not know stays saved and acts as the automatic icon.
use mbv_config::{parse_config, save_library_icons_at};
use std::path::PathBuf;

/// A unique scratch directory that removes itself on drop. No test here reads
/// a real config directory.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("mbv-library-icons-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn config(&self) -> PathBuf {
        self.0.join("config.toml")
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Contract: `[library_icons]` loads one entry per overridden library, and its
/// save writes the table back beside every other table.
#[test]
fn the_table_round_trips_beside_the_other_tables() {
    let dir = ScratchDir::new("round-trip");
    std::fs::write(
        dir.config(),
        concat!(
            "[library_routes]\n",
            "music = \"tcp://192.168.0.104:47788\"\n\n",
            "[library_icons]\n",
            "\"emby:1234\" = \"trophy\"\n",
            "\"audiobookshelf:books\" = \"audiobooks\"\n",
        ),
    )
    .unwrap();

    let cfg = parse_config(&std::fs::read_to_string(dir.config()).unwrap()).unwrap();
    assert_eq!(
        cfg.library_icons.get("emby:1234").map(String::as_str),
        Some("trophy")
    );

    save_library_icons_at(&dir.config(), &cfg.library_icons).unwrap();

    let saved = std::fs::read_to_string(dir.config()).unwrap();
    let reparsed = parse_config(&saved).unwrap();
    assert_eq!(reparsed.library_icons, cfg.library_icons);
    assert_eq!(
        reparsed.library_routes.get("music").map(String::as_str),
        Some("tcp://192.168.0.104:47788"),
        "[library_icons] keeps every other table:\n{saved}"
    );
}

/// Contract: an icon key this build does not know is kept as text, so it stays
/// saved and reads as the automatic icon downstream.
#[test]
fn an_unknown_icon_key_stays_saved() {
    let dir = ScratchDir::new("unknown-key");
    std::fs::write(
        dir.config(),
        "[library_icons]\n\"emby:1234\" = \"not-a-known-icon\"\n",
    )
    .unwrap();

    let cfg = parse_config(&std::fs::read_to_string(dir.config()).unwrap()).unwrap();
    save_library_icons_at(&dir.config(), &cfg.library_icons).unwrap();

    let saved = std::fs::read_to_string(dir.config()).unwrap();
    assert!(
        saved.contains("\"emby:1234\" = \"not-a-known-icon\""),
        "an unknown icon key stays saved:\n{saved}"
    );
}
