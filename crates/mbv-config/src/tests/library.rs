#[cfg(test)]
use crate::tests::SYS_ENV_LOCK;
#[cfg(test)]
use crate::{
    EmbySetup, FeedKind, LibraryAggregation, TestStateDirGuard, config_path, load_config,
    load_queue_state, parse_config, save_config_settings, save_emby_setup,
};
#[cfg(test)]
use std::time::{SystemTime, UNIX_EPOCH};

// The pure parse tests own the crate's public contract and live in the
// `tests/config` integration binary; these stay because they need
// `SYS_ENV_LOCK`, the `cfg(test)`-only env helpers or `TestStateDirGuard`.

#[test]
fn load_queue_state_backfills_missing_cursor() {
    let _g = SYS_ENV_LOCK.lock().unwrap();
    crate::remove_test_env_var("MBV_SYSTEM");
    let temp = std::env::temp_dir().join(format!(
        "mbv-config-test-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let state_dir = temp.join("mbv");
    std::fs::create_dir_all(&state_dir).unwrap();
    crate::set_test_env_var("XDG_STATE_HOME", &temp);
    std::fs::write(
            state_dir.join("queue_state.json"),
            r#"{"source":{"type":"unknown"},"last_played_item_id":null,"last_played_completed":false,"positions":{}}"#,
        )
        .unwrap();

    // Pre-"full items" on-disk files have no `items` field at all; it must
    // default to empty rather than fail to load.
    let state = load_queue_state().expect("queue state missing newer fields should still load");
    assert!(state.items.is_empty());
    assert_eq!(state.cursor, 0);

    crate::remove_test_env_var("XDG_STATE_HOME");
    let _ = std::fs::remove_dir_all(temp);
}

#[test]
fn save_config_settings_round_trips_feeds_and_preserves_rest() {
    let _g = SYS_ENV_LOCK.lock().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "mbv-config-test-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(dir.join("mbv")).unwrap();
    crate::set_test_env_var("XDG_CONFIG_HOME", &dir);
    crate::remove_test_env_var("MBV_SYSTEM");
    std::fs::write(
        config_path(),
        r#"
[server]
url = "http://localhost:8096"

[session]
auto_reconnect = true

[[feeds]]
name = "Nova"
url = "https://novaramedia.com/feed/"
kind = "video"
"#,
    )
    .unwrap();

    let cfg = load_config().unwrap();
    assert!(cfg.auto_reconnect);
    assert_eq!(cfg.feeds.len(), 1);
    assert_eq!(cfg.feeds[0].name, "Nova");
    assert_eq!(cfg.feeds[0].kind, FeedKind::Video);

    save_config_settings(&cfg).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    let reparsed = parse_config(&saved).unwrap();
    assert!(reparsed.auto_reconnect, "unrelated keys preserved");
    assert_eq!(reparsed.feeds.len(), 1);
    assert_eq!(reparsed.feeds[0].name, "Nova");
    assert_eq!(reparsed.feeds[0].kind, FeedKind::Video);

    crate::remove_test_env_var("XDG_CONFIG_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_config_settings_removes_feeds_key_when_empty() {
    let _g = SYS_ENV_LOCK.lock().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "mbv-config-test-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(dir.join("mbv")).unwrap();
    crate::set_test_env_var("XDG_CONFIG_HOME", &dir);
    crate::remove_test_env_var("MBV_SYSTEM");
    std::fs::write(
        config_path(),
        r#"
[server]
url = "http://localhost:8096"
[[feeds]]
name = "Nova"
url = "https://example.com/feed/"
"#,
    )
    .unwrap();

    let mut cfg = load_config().unwrap();
    assert_eq!(cfg.feeds.len(), 1);
    cfg.feeds.clear();
    save_config_settings(&cfg).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(
        !saved.contains("feeds"),
        "empty feeds must remove the key:\n{saved}"
    );
    let reparsed = parse_config(&saved).unwrap();
    assert!(reparsed.feeds.is_empty());
    assert_eq!(reparsed.server_url, "http://localhost:8096");

    crate::remove_test_env_var("XDG_CONFIG_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_config_settings_writes_library_aggregation_only_when_not_default() {
    let _guard = TestStateDirGuard::new();
    std::fs::write(config_path(), "[server]\nurl = \"http://localhost:8096\"\n").unwrap();

    let mut cfg = load_config().unwrap();
    cfg.library_aggregation.insert(
        "movies".to_string(),
        LibraryAggregation {
            aggregate_libraries: false,
            aggregate_name: Some("Films".to_string()),
        },
    );
    cfg.library_aggregation
        .insert("music".to_string(), LibraryAggregation::default());
    save_config_settings(&cfg).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(saved.contains("aggregate_libraries = false"), "{saved}");
    assert!(saved.contains("aggregate_name = \"Films\""), "{saved}");
    assert!(
        saved.contains("[emby.movies]"),
        "aggregation writes to [emby.<type>]:\n{saved}"
    );
    assert!(
        !saved.contains("[library.music]"),
        "a default entry writes no [library] section:\n{saved}"
    );
    assert!(
        saved.contains("[emby]"),
        "hidden_libraries writes [emby]:\n{saved}"
    );
    let reparsed = parse_config(&saved).unwrap();
    let movies = reparsed.aggregation_for("movies");
    assert!(!movies.aggregate_libraries);
    assert_eq!(movies.aggregate_name.as_deref(), Some("Films"));
    assert!(reparsed.aggregation_for("music").aggregate_libraries);

    // Returning a setting to its default clears the stored key.
    cfg.library_aggregation
        .insert("movies".to_string(), LibraryAggregation::default());
    save_config_settings(&cfg).unwrap();
    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(!saved.contains("aggregate_libraries"), "{saved}");
    assert!(!saved.contains("aggregate_name"), "{saved}");
}

#[test]
fn save_migrates_legacy_library_keys_to_emby_tables() {
    let _guard = TestStateDirGuard::new();
    std::fs::write(
        config_path(),
        r#"
[server]
url = "http://localhost:8096"

[library]
hidden_libraries = ["Movies"]
feed_view_libraries = ["YouTube"]

[library.music]
levels = ["album"]

[library.movies]
aggregate_libraries = false
aggregate_name = "Films"
custom_note = "kept"

[library_routes]
music = "tcp://192.168.0.104:47788"
"#,
    )
    .unwrap();

    let cfg = load_config().unwrap();
    assert_eq!(cfg.hidden_libraries, vec!["movies"]);
    assert_eq!(cfg.music_levels, vec!["album"]);
    save_config_settings(&cfg).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(saved.contains("[emby]"), "{saved}");
    assert!(saved.contains("hidden_libraries = [\"movies\"]"), "{saved}");
    assert!(
        saved.contains("feed_view_libraries = [\"youtube\"]"),
        "{saved}"
    );
    assert!(saved.contains("[emby.music]"), "{saved}");
    assert!(saved.contains("levels = [\"album\"]"), "{saved}");
    assert!(saved.contains("[emby.movies]"), "{saved}");
    assert!(saved.contains("aggregate_libraries = false"), "{saved}");
    assert!(
        !saved.contains("[library]") && !saved.contains("[library.music]"),
        "migrated old keys are removed, and an empty [library] goes too:\n{saved}"
    );
    assert!(
        saved.contains("[library_routes]\nmusic = \"tcp://192.168.0.104:47788\""),
        "[library_routes] is byte-equal:\n{saved}"
    );

    let reparsed = parse_config(&saved).unwrap();
    assert_eq!(reparsed.hidden_libraries, vec!["movies"]);
    assert_eq!(reparsed.feed_view_libraries, vec!["youtube"]);
    assert_eq!(reparsed.music_levels, vec!["album"]);
    assert!(!reparsed.aggregation_for("movies").aggregate_libraries);
    assert_eq!(
        reparsed.aggregation_for("movies").aggregate_name.as_deref(),
        Some("Films")
    );
    assert_eq!(
        reparsed.library_routes.get("music").map(String::as_str),
        Some("tcp://192.168.0.104:47788")
    );
}

#[test]
fn save_keeps_unknown_key_under_emby_music() {
    let _guard = TestStateDirGuard::new();
    std::fs::write(
        config_path(),
        r#"
[server]
url = "http://localhost:8096"

[emby.music]
levels = ["album"]
future_key = "survives"

[library.music]
levels = ["group", "album"]
"#,
    )
    .unwrap();

    // The new place wins on read, so the save writes ["album"] and keeps the
    // unknown key in the same [emby.music] table.
    let cfg = load_config().unwrap();
    assert_eq!(cfg.music_levels, vec!["album"]);
    save_config_settings(&cfg).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(saved.contains("future_key = \"survives\""), "{saved}");
    assert!(saved.contains("levels = [\"album\"]"), "{saved}");
    assert!(!saved.contains("[library.music]"), "{saved}");
}

// ── Service-independent startup tests (tasks 1.1–1.4) ────────────────────

#[test]
fn non_emby_config_sections_parse_and_save_without_server() {
    // Non-[server] sections (idle_feed, mbvd, library, playback, feeds,
    // library_routes) must survive both parse and save+reparse when
    // no [server] section is present.
    let toml = r#"
[idle_feed]
rss_url = "https://custom.example/feed"
rotation_interval_secs = 30

[library]
feed_view_libraries = ["YouTube"]

[mbvd]
broadcast_ms = 250

[playback]
show_systray_icon = false

[[feeds]]
name = "Feed A"
url = "https://a.example/feed"
kind = "audio"
"#;

    let cfg = parse_config(toml).unwrap();
    assert_eq!(cfg.server_url, "", "no [server] means empty server_url");
    assert_eq!(cfg.idle_feed_rss_url, "https://custom.example/feed");
    assert_eq!(cfg.idle_feed_rotation_secs, 30);
    assert_eq!(cfg.feed_view_libraries, vec!["youtube"]);
    assert_eq!(cfg.daemon_broadcast_ms, 250);
    assert!(!cfg.show_systray_icon);
    assert_eq!(cfg.feeds.len(), 1);
    assert_eq!(cfg.feeds[0].name, "Feed A");

    // Save and reparse: all non-Emby fields must survive.
    let _g = SYS_ENV_LOCK.lock().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "mbv-no-server-test-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(dir.join("mbv")).unwrap();
    crate::set_test_env_var("XDG_CONFIG_HOME", &dir);
    crate::remove_test_env_var("MBV_SYSTEM");

    save_config_settings(&cfg).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    // The saved file must NOT contain a [server] section.
    assert!(
        !saved.contains("[server]"),
        "config without server_url must not write [server]:\n{saved}"
    );

    let reparsed = parse_config(&saved).unwrap();
    assert_eq!(reparsed.server_url, "");
    assert_eq!(reparsed.idle_feed_rss_url, "https://custom.example/feed");
    assert_eq!(reparsed.idle_feed_rotation_secs, 30);
    assert_eq!(reparsed.feed_view_libraries, vec!["youtube"]);
    assert_eq!(reparsed.daemon_broadcast_ms, 250);
    assert!(!reparsed.show_systray_icon);
    assert_eq!(reparsed.feeds.len(), 1);
    assert_eq!(reparsed.feeds[0].name, "Feed A");

    crate::remove_test_env_var("XDG_CONFIG_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn non_emby_config_sections_including_library_routes_round_trip_without_server() {
    let toml = r#"
[library_routes]
music = "tcp://192.168.0.104:47788"

[queue]
consume_audio = true
"#;

    let cfg = parse_config(toml).unwrap();
    assert_eq!(cfg.server_url, "");
    assert!(cfg.consume_audio);
    assert_eq!(
        cfg.library_routes.get("music").map(String::as_str),
        Some("tcp://192.168.0.104:47788")
    );

    let _g = SYS_ENV_LOCK.lock().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "mbv-no-server-routes-test-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(dir.join("mbv")).unwrap();
    crate::set_test_env_var("XDG_CONFIG_HOME", &dir);
    crate::remove_test_env_var("MBV_SYSTEM");

    save_config_settings(&cfg).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(
        !saved.contains("[server]"),
        "config with library_routes but no server must not write [server]:\n{saved}"
    );
    assert!(
        saved.contains("library_routes"),
        "library_routes must survive"
    );
    assert!(
        saved.contains("consume_audio"),
        "queue section must survive"
    );

    let reparsed = parse_config(&saved).unwrap();
    assert_eq!(reparsed.server_url, "");
    assert!(reparsed.consume_audio);
    assert_eq!(
        reparsed.library_routes.get("music").map(String::as_str),
        Some("tcp://192.168.0.104:47788")
    );

    crate::remove_test_env_var("XDG_CONFIG_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn emby_setup_round_trips_url_and_user_id_without_secret_in_config() {
    let _guard = TestStateDirGuard::new();
    let setup = EmbySetup::new("http://emby.example/", "user-42");
    save_emby_setup(&setup).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(saved.contains("user_id = \"user-42\""));
    assert!(!saved.contains("token"));
    let config = load_config().unwrap();
    assert_eq!(
        config.emby_setup,
        Some(EmbySetup::new("http://emby.example", "user-42"))
    );
}
