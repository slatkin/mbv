use crate::tests::SYS_ENV_LOCK;
use crate::{Config, config_path, load_config, parse_config, save_config_settings};
use std::time::{SystemTime, UNIX_EPOCH};

// The settings-save round trips. Each one writes and re-reads the real config
// path, so they take `SYS_ENV_LOCK` and the `cfg(test)`-only env helpers.

#[test]
fn save_config_settings_round_trips_consume_audio_flags() {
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

    let mut cfg = Config {
        server_url: "http://localhost:8096".into(),
        ..Default::default()
    };
    cfg.consume_audio = true;
    cfg.save_playlist_on_consume_audio = true;
    cfg.quit_timeout_secs = 7;
    cfg.audio_device = "alsa/hw:Loopback,0,0".into();
    std::fs::write(config_path(), "[shared_data]\nenabled = true\n").unwrap();
    save_config_settings(&cfg).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(!saved.contains("[shared_data]"));
    let reparsed = parse_config(&saved).unwrap();
    assert!(reparsed.consume_audio);
    assert!(reparsed.save_playlist_on_consume_audio);
    assert_eq!(reparsed.quit_timeout_secs, 7);
    assert_eq!(reparsed.audio_device, "alsa/hw:Loopback,0,0");

    crate::remove_test_env_var("XDG_CONFIG_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_config_settings_round_trips_auto_reconnect_values() {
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

    for auto_reconnect in [true, false] {
        let cfg = Config {
            server_url: "http://localhost:8096".into(),
            auto_reconnect,
            ..Default::default()
        };
        save_config_settings(&cfg).unwrap();

        let saved = std::fs::read_to_string(config_path()).unwrap();
        let reparsed = parse_config(&saved).unwrap();
        assert_eq!(reparsed.auto_reconnect, auto_reconnect);
    }

    crate::remove_test_env_var("XDG_CONFIG_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_config_settings_preserves_general_feed_view_when_auto_reconnect_exists() {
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

[library]
feed_view_libraries = ["YouTube"]
"#,
    )
    .unwrap();

    let cfg = load_config().unwrap();
    assert_eq!(cfg.feed_view_libraries, vec!["youtube"]);

    save_config_settings(&cfg).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    let reparsed = parse_config(&saved).unwrap();
    assert_eq!(reparsed.feed_view_libraries, vec!["youtube"]);
    assert!(
        !saved.contains("feed_view_libraries = []"),
        "saved config should not overwrite the feed view selection with none:\n{saved}"
    );

    crate::remove_test_env_var("XDG_CONFIG_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}
