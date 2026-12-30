//! The Filesystem Service in the configuration (change
//! `add-filesystem-service`, design D2): its `[services]` flag sits between
//! `subsonic` and `opds`, and one settings save writes `[filesystem]` without
//! dropping a key it does not own. The save helper is `cfg(test)`-only, so
//! these stay beside it; the folder parse contract is in `tests/config`.

use std::path::PathBuf;

use crate::{Config, Service};

/// Contract: design D2 — `[services]` names a `filesystem` flag between
/// `subsonic` and `opds`. A file that names none reads it as enabled, and the
/// save writes the flag the config holds.
#[test]
fn the_services_table_places_the_filesystem_flag() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");

    let absent = crate::parse_config("[services]\nsubsonic = false\n").unwrap();
    assert!(absent.service_enabled(Service::Filesystem));

    // The order the save follows: `Service::ALL`, which names Filesystem
    // between Subsonic and Opds.
    let rank = |service: Service| {
        Service::ALL
            .iter()
            .position(|kind| *kind == service)
            .unwrap()
    };
    assert_eq!(rank(Service::Filesystem), rank(Service::Subsonic) + 1);
    assert_eq!(rank(Service::Filesystem) + 1, rank(Service::Opds));

    let mut cfg = Config::default();
    cfg.set_service_enabled(Service::Filesystem, false);
    crate::save_config_settings_at(&cfg, &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    let saved: toml::Value = toml::from_str(&text).unwrap();
    assert_eq!(saved["services"]["filesystem"].as_bool(), Some(false));
    assert!(
        !crate::parse_config(&text)
            .unwrap()
            .service_enabled(Service::Filesystem)
    );
}

/// Contract: design D2 — one save writes the folders and the revision, and
/// keeps a `[filesystem]` key mbv does not own.
#[test]
fn a_settings_save_round_trips_the_filesystem_table_and_keeps_an_unknown_key() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    std::fs::write(
        &path,
        "[filesystem]\nfolders = [\"/home/u/Music\"]\nkeep_here = \"kept\"\n",
    )
    .unwrap();

    let mut cfg = crate::parse_config(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(cfg.filesystem.music.aggregate_name, "Files");
    cfg.filesystem.folders.push(PathBuf::from("/mnt/nas/flac"));
    cfg.filesystem.name = Some("Local Audio".to_owned());
    cfg.filesystem.revision = 1;
    crate::save_config_settings_at(&cfg, &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    let saved: toml::Value = toml::from_str(&text).unwrap();
    assert_eq!(
        saved["filesystem"]["keep_here"].as_str(),
        Some("kept"),
        "a key this save does not own stays in the file:\n{text}"
    );
    let reloaded = crate::parse_config(&text).unwrap();
    assert_eq!(
        reloaded.filesystem.folders,
        [
            PathBuf::from("/home/u/Music"),
            PathBuf::from("/mnt/nas/flac")
        ]
    );
    assert_eq!(reloaded.filesystem.name.as_deref(), Some("Local Audio"));
    assert_eq!(reloaded.filesystem.revision, 1);
}
