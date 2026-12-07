//! The `[services]` enabled-table contract: the saved file and the parser
//! agree on which Services are on (change `per-source-settings-pages`, design
//! D2). The parse side lives in the `tests/config` binary; this file owns the
//! save round trip, which needs the crate's `cfg(test)`-only save helper.

use crate::{Config, Service};

/// Contract: the settings save writes a `[services]` key only for a Service
/// the user turned off, so the table first appears with the first toggle, an
/// all-enabled save writes no table, and the flag survives a reload.
#[test]
fn a_settings_save_round_trips_the_services_enabled_flags() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    crate::save_config_settings_at(&Config::default(), &path).unwrap();
    let all_enabled = std::fs::read_to_string(&path).unwrap();
    assert!(
        !all_enabled.contains("[services]"),
        "an all-enabled save writes no table:\n{all_enabled}"
    );

    let mut cfg = Config::default();
    cfg.set_service_enabled(Service::Snapcast, false);
    cfg.set_service_enabled(Service::Subsonic, false);
    crate::save_config_settings_at(&cfg, &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    let saved: toml::Value = toml::from_str(&text).unwrap();
    let services = saved["services"]
        .as_table()
        .expect("the first toggle writes [services]");
    assert_eq!(services["snapcast"].as_bool(), Some(false));
    assert_eq!(services["subsonic"].as_bool(), Some(false));
    assert_eq!(services.get("emby"), None);

    let reparsed = crate::parse_config(&text).unwrap();
    assert!(!reparsed.service_enabled(Service::Snapcast));
    assert!(!reparsed.service_enabled(Service::Subsonic));
    assert!(reparsed.service_enabled(Service::Emby));

    // Turning the Service back on removes its key, then the empty table.
    crate::save_config_settings_at(&Config::default(), &path).unwrap();
    let reenabled = std::fs::read_to_string(&path).unwrap();
    assert!(
        !reenabled.contains("[services]"),
        "no table remains:\n{reenabled}"
    );
}

/// Contract: design D9 — the daemon's committed read of one `[services]`
/// flag answers enabled when the file or the table is absent, so a
/// `config.toml` written before the table existed keeps every Service on.
#[test]
fn the_committed_flag_read_is_enabled_without_a_file() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");

    assert!(crate::committed_service_enabled_at(Service::Snapcast, &path).unwrap());
}

/// Contract: design D9 — the committed flag read serves the flag the file
/// holds, for each Service separately.
#[test]
fn the_committed_flag_read_serves_the_saved_flag() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    let mut cfg = Config::default();
    cfg.set_service_enabled(Service::Snapcast, false);
    crate::save_config_settings_at(&cfg, &path).unwrap();

    assert!(!crate::committed_service_enabled_at(Service::Snapcast, &path).unwrap());
    assert!(crate::committed_service_enabled_at(Service::Emby, &path).unwrap());
}
