#[cfg(test)]
use crate::tests::SYS_ENV_LOCK;
#[cfg(test)]
use crate::{
    Config, EmbySetup, PanelAccentColor, PanelConfig, PanelSide, config_path, load_config,
    parse_config, save_config_settings,
};
#[cfg(test)]
use std::num::NonZeroU16;
#[cfg(test)]
use std::time::{SystemTime, UNIX_EPOCH};

// The pure `[section]`-parsing tests own the crate's public contract and
// live in the `tests/config` integration binary; these stay because they
// need `SYS_ENV_LOCK` and the `cfg(test)`-only env helpers.

#[cfg(test)]
#[test]
fn parse_video_cache_settings_and_save_round_trip() {
    let cases = [
        ("", 50, 100),
        (
            "video_cache_forward_mb = 75\nvideo_cache_back_mb = 125",
            75,
            125,
        ),
        (
            "video_cache_forward_mb = \"75\"\nvideo_cache_back_mb = 0",
            50,
            100,
        ),
        (
            "video_cache_forward_mb = 0\nvideo_cache_back_mb = -1",
            50,
            100,
        ),
        (
            "video_cache_forward_mb = -1\nvideo_cache_back_mb = 9223372036854775807",
            50,
            100,
        ),
    ];
    for (body, forward, back) in cases {
        let cfg = parse_config(&format!("[mpv]\n{body}")).unwrap();
        assert_eq!(cfg.video_cache_forward_mb, forward, "toml: {body:?}");
        assert_eq!(cfg.video_cache_back_mb, back, "toml: {body:?}");
    }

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
        "[library]\nhidden_libraries = [\"Live TV\"]\nhidden_latest = [\"Movies\"]\n",
    )
    .unwrap();
    let legacy = parse_config(&std::fs::read_to_string(config_path()).unwrap()).unwrap();
    assert_eq!(legacy.hidden_libraries, vec!["live tv"]);
    let cfg = Config {
        video_cache_forward_mb: 75,
        video_cache_back_mb: 125,
        ..Default::default()
    };
    save_config_settings(&cfg).unwrap();
    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(!saved.contains("hidden_latest"));
    let reparsed = parse_config(&saved).unwrap();
    assert_eq!(reparsed.video_cache_forward_mb, 75);
    assert_eq!(reparsed.video_cache_back_mb, 125);
    crate::remove_test_env_var("XDG_CONFIG_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(test)]
#[test]
fn mouse_support_round_trips_and_defaults_on() {
    // Absent key parses to true (existing configs unchanged on upgrade).
    let cfg = parse_config("[display]\nsystem_notifications = true\n").unwrap();
    assert!(cfg.mouse_support);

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

    let cfg = Config {
        mouse_support: false,
        ..Default::default()
    };
    save_config_settings(&cfg).unwrap();
    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(saved.contains("mouse_support = false"));
    let reparsed = parse_config(&saved).unwrap();
    assert!(!reparsed.mouse_support);

    crate::remove_test_env_var("XDG_CONFIG_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(test)]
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

/// An out-of-range or malformed `[panel]` value falls back to its own default
/// without changing the other keys, and a valid `[panel]` section round-trips
/// through save.
#[test]
fn panel_values_fall_back_per_key_and_a_valid_section_round_trips() {
    let cfg = parse_config(
        r#"
[panel]
side = "up"
gutter_top = 12
gutter_bottom = 3000000000
gutter_left = -5
gutter_right = "wide"
reserve = "yes"
accent = "yes"
accent_color = "orange"
accent_width = 0
"#,
    )
    .unwrap();
    assert_eq!(cfg.panel.side, PanelSide::Left);
    assert!(cfg.panel.reserve);
    assert_eq!(cfg.panel.gutter_top, 12);
    assert_eq!(cfg.panel.gutter_bottom, 0);
    assert_eq!(cfg.panel.gutter_left, -5);
    assert_eq!(cfg.panel.gutter_right, 0);
    assert!(cfg.panel.accent);
    assert_eq!(cfg.panel.accent_color, crate::DEFAULT_PANEL_ACCENT_COLOR);
    assert_eq!(cfg.panel.accent_width, crate::DEFAULT_PANEL_ACCENT_WIDTH);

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

    let expected = PanelConfig {
        side: PanelSide::Right,
        reserve: false,
        gutter_top: 1,
        gutter_bottom: -2,
        gutter_left: 3,
        gutter_right: -4,
        accent: false,
        accent_color: PanelAccentColor([0x12, 0x34, 0x56]),
        accent_width: NonZeroU16::new(2).unwrap(),
    };
    save_config_settings(&Config {
        panel: expected.clone(),
        ..Default::default()
    })
    .unwrap();
    let saved = std::fs::read_to_string(config_path()).unwrap();
    assert!(
        saved.contains("[panel]"),
        "saved config writes the panel section:\n{saved}"
    );
    let reparsed = parse_config(&saved).unwrap();
    assert_eq!(reparsed.panel, expected);

    crate::remove_test_env_var("XDG_CONFIG_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Saving a config rewrites the `[panel]` section and drops the retired column
/// keys.
#[test]
fn save_config_settings_drops_the_retired_panel_column_keys() {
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
    std::fs::write(config_path(), "[panel]\ncols = 40\ncols_expanded = 120\n").unwrap();

    save_config_settings(&Config::default()).unwrap();

    let saved = std::fs::read_to_string(config_path()).unwrap();
    let saved_doc: toml::Value = toml::from_str(&saved).unwrap();
    let panel_table = saved_doc["panel"].as_table().unwrap();
    assert!(
        !panel_table.contains_key("cols") && !panel_table.contains_key("cols_expanded"),
        "saved config drops the retired column keys:\n{saved}"
    );

    crate::remove_test_env_var("XDG_CONFIG_HOME");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Contract (spec `panel-mode`, scenario "Old column keys"): `cols` and
/// `cols_expanded` from an earlier version are ignored after one logged
/// warning that names them, and the other keys keep their values.
#[test]
fn panel_old_column_keys_are_ignored() {
    let cfg = parse_config(
        r#"
[panel]
cols = 40
cols_expanded = 120
side = "right"
"#,
    )
    .unwrap();
    assert_eq!(cfg.panel.side, PanelSide::Right);
}

/// The `[panel]` keys an earlier version wrote: `width` and `width_expanded`
/// are TUI-only, `terminal` and `pin_terminal` were retired.
#[cfg(test)]
const EARLIER_PANEL_KEYS: &str = "[panel]\nside = \"right\"\nwidth = 512\nwidth_expanded = 1400\nterminal = \"foot\"\npin_terminal = [\"foot\", \"-e\"]\n";
#[cfg(test)]
const EARLIER_PANEL_KEY_NAMES: [&str; 4] = ["width", "width_expanded", "terminal", "pin_terminal"];

/// Counts the `WARN` events emitted while it is the default `tracing`
/// subscriber, so a test can assert that a load logged none.
#[cfg(test)]
#[derive(Clone, Default)]
struct WarnCounter(std::sync::Arc<std::sync::atomic::AtomicUsize>);

#[cfg(test)]
impl WarnCounter {
    fn count(&self) -> usize {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[cfg(test)]
impl tracing::Subscriber for WarnCounter {
    fn enabled(&self, _metadata: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _span: &tracing::span::Id, _values: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _span: &tracing::span::Id, _follows: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        if *event.metadata().level() == tracing::Level::WARN {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
    }
    fn enter(&self, _span: &tracing::span::Id) {}
    fn exit(&self, _span: &tracing::span::Id) {}
}

/// Contract: `[panel] width`, `width_expanded`, `terminal`, and `pin_terminal`
/// are no longer `mbv-config` keys: the widths are TUI-only and the terminal
/// keys are retired. A config file that still sets them loads with no warning
/// and the other `[panel]` keys keep their values, and a save leaves the four
/// keys in the file rather than deleting them.
#[test]
fn panel_keys_from_earlier_versions_are_ignored() {
    let warnings = WarnCounter::default();
    let cfg =
        tracing::subscriber::with_default(warnings.clone(), || parse_config(EARLIER_PANEL_KEYS))
            .unwrap();
    assert_eq!(
        cfg.panel,
        PanelConfig {
            side: PanelSide::Right,
            ..PanelConfig::default()
        }
    );
    assert_eq!(warnings.count(), 0, "earlier [panel] keys log no warning");

    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    std::fs::write(&path, EARLIER_PANEL_KEYS).unwrap();
    crate::save_config_settings_at(&cfg, &path).unwrap();
    let saved: toml::Value = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let panel = saved["panel"].as_table().unwrap();
    let kept: Vec<&str> = EARLIER_PANEL_KEY_NAMES
        .into_iter()
        .filter(|key| panel.contains_key(*key))
        .collect();
    assert_eq!(kept, EARLIER_PANEL_KEY_NAMES);
}

/// Contract: the full settings save leaves the `[snapcast]` table untouched
/// (add-snapcast-service). The record has its own save
/// (`save_snapcast_setup`) and removal (`remove_snapcast_setup`) paths, so a
/// settings save from a Client whose cached copy is stale never reverts a
/// play-here flip the Tray or another window made, and never resurrects a
/// removed setup.
#[test]
fn a_settings_save_leaves_the_snapcast_table_untouched() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    std::fs::write(
        &path,
        "[snapcast]\nhost = \"snap.example\"\nport = 1781\nplay_here = true\n",
    )
    .unwrap();
    // A Client whose cache holds no Snapcast setup: the stale-cache case the
    // full save used to clobber.
    let cfg = Config::default();

    crate::save_config_settings_at(&cfg, &path).unwrap();

    let saved = crate::parse_config(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let setup = saved.snapcast_setup.expect("the saved table survives");
    assert_eq!(setup.host, "snap.example");
    assert_eq!(setup.port, 1781);
    assert!(setup.play_here);
}

/// Contract: an Emby setup save serializes against the `[snapcast]` update
/// path on the shared `config.toml.lock` too (PR 1091 review, 2026-12-03),
/// as the settings save above does: the Emby writer is a whole-doc
/// read-modify-write of its own, so without the lock a save that read the
/// file before a play-here flip committed and wrote after it put the stale
/// `[snapcast]` table back and reverted the flip.
#[test]
fn an_emby_setup_save_racing_a_snapcast_update_keeps_both_changes() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    std::fs::write(
        &path,
        "[snapcast]\nhost = \"snap.example\"\nport = 1780\nplay_here = false\n",
    )
    .unwrap();

    let flip = {
        let path = path.clone();
        std::thread::spawn(move || {
            crate::update_snapcast_setup_at(&path, |committed| {
                let mut next = committed.expect("a committed record");
                next.play_here = true;
                Some(next)
            })
            .unwrap();
        })
    };
    let save = {
        let path = path.clone();
        std::thread::spawn(move || {
            crate::save_emby_setup_at(&EmbySetup::new("https://emby.example", "viewer"), &path)
                .unwrap();
        })
    };
    flip.join().unwrap();
    save.join().unwrap();

    let saved = crate::parse_config(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let setup = saved.snapcast_setup.expect("the saved table survives");
    assert!(setup.play_here, "the flip lands: {setup:?}");
    assert_eq!(
        saved.emby_setup.map(|emby| emby.server_url),
        Some("https://emby.example".to_owned()),
        "the Emby write lands"
    );
}

/// Contract: a settings save serializes against the `[snapcast]` update
/// path on the shared `config.toml.lock` (add-snapcast-service review), so
/// a play-here flip racing a settings save lands whatever the interleaving.
/// Without the shared lock, a settings save that read the file before the
/// flip committed and wrote after it put the stale `[snapcast]` table back
/// and reverted the flip.
#[test]
fn a_settings_save_racing_a_snapcast_update_keeps_both_changes() {
    let scratch = crate::TestTempDir::new();
    let path = scratch.join("config.toml");
    std::fs::write(
        &path,
        "[snapcast]\nhost = \"snap.example\"\nport = 1780\nplay_here = false\n",
    )
    .unwrap();
    let cfg = Config {
        stay_alive: true,
        ..Default::default()
    };

    let flip = {
        let path = path.clone();
        std::thread::spawn(move || {
            crate::update_snapcast_setup_at(&path, |committed| {
                let mut next = committed.expect("a committed record");
                next.play_here = true;
                Some(next)
            })
            .unwrap();
        })
    };
    let save = {
        let path = path.clone();
        std::thread::spawn(move || crate::save_config_settings_at(&cfg, &path).unwrap())
    };
    flip.join().unwrap();
    save.join().unwrap();

    let saved = crate::parse_config(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let setup = saved.snapcast_setup.expect("the saved table survives");
    assert!(setup.play_here, "the flip lands: {setup:?}");
    assert!(saved.stay_alive, "the settings write lands");
}
