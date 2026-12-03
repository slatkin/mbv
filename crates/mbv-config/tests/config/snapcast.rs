//! Snapcast setup persistence (change `add-snapcast-service`, design D7):
//! the `[snapcast]` table loads, saves round-trip, removal deletes only the
//! table, and `snapclient_address` is the one place the snapclient endpoint
//! resolves.

use std::path::PathBuf;

use mbv_config::{
    SnapcastSetup, committed_snapcast_setup_at, parse_config, remove_snapcast_setup_at,
    save_snapcast_setup_at,
};

/// A unique scratch directory that removes itself on drop. No test here
/// reads a real config directory.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mbv-snapcast-{tag}-{}", uuid::Uuid::new_v4()));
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

fn load_saved(path: &std::path::Path) -> mbv_config::Config {
    parse_config(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn absent_snapcast_table_loads_as_none() {
    let cfg = parse_config("[mpv]\nshow_audio_window = false").unwrap();
    assert!(cfg.snapcast_setup.is_none());
}

#[test]
fn snapcast_table_loads_with_defaults_for_absent_keys() {
    let cfg = parse_config("[snapcast]\nhost = \"  snap.example  \"").unwrap();
    let setup = cfg.snapcast_setup.unwrap();
    assert_eq!(setup.host, "snap.example");
    assert_eq!(setup.port, 1780);
    assert!(!setup.play_here);
    assert_eq!(setup.snapclient_host, None);
    assert_eq!(setup.snapclient_port, None);
    assert_eq!(setup.revision, 1);
}

#[test]
fn snapcast_table_loads_explicit_keys() {
    let toml = r#"
[snapcast]
host = "snap.example"
port = 1781
play_here = true
snapclient_host = "client.example"
snapclient_port = 1705
revision = 4
"#;
    let setup = parse_config(toml).unwrap().snapcast_setup.unwrap();
    assert_eq!(setup.port, 1781);
    assert!(setup.play_here);
    assert_eq!(setup.snapclient_host.as_deref(), Some("client.example"));
    assert_eq!(setup.snapclient_port, Some(1705));
    assert_eq!(setup.revision, 4);
}

#[test]
fn save_round_trips_the_record() {
    let scratch = ScratchDir::new("round-trip");
    let path = scratch.config();
    let mut setup = SnapcastSetup::new("snap.example");
    setup.port = 1781;
    setup.play_here = true;
    setup.snapclient_host = Some("client.example".to_string());
    setup.snapclient_port = Some(1705);

    save_snapcast_setup_at(&setup, &path).unwrap();

    let loaded = load_saved(&path).snapcast_setup.unwrap();
    assert_eq!(loaded, setup);
}

#[test]
fn save_keeps_keys_the_config_does_not_own() {
    let scratch = ScratchDir::new("unknown-keys");
    let path = scratch.config();
    std::fs::write(
        &path,
        "[server]\nurl = \"http://emby.example\"\n\n[snapcast]\nfuture_key = 1\n",
    )
    .unwrap();

    save_snapcast_setup_at(&SnapcastSetup::new("snap.example"), &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    let doc: toml::Value = toml::from_str(&text).unwrap();
    assert_eq!(
        doc.get("server")
            .and_then(|s| s.get("url"))
            .and_then(toml::Value::as_str),
        Some("http://emby.example")
    );
    assert_eq!(
        doc.get("snapcast")
            .and_then(|s| s.get("future_key"))
            .and_then(toml::Value::as_integer),
        Some(1)
    );
}

#[test]
fn removal_deletes_only_the_snapcast_table() {
    let scratch = ScratchDir::new("removal");
    let path = scratch.config();
    save_snapcast_setup_at(&SnapcastSetup::new("snap.example"), &path).unwrap();

    remove_snapcast_setup_at(&path).unwrap();

    let cfg = load_saved(&path);
    assert!(cfg.snapcast_setup.is_none());
}

#[test]
fn an_unchanged_save_keeps_the_revision() {
    let scratch = ScratchDir::new("unchanged");
    let path = scratch.config();
    let first = save_snapcast_setup_at(&SnapcastSetup::new("snap.example"), &path).unwrap();

    let second = save_snapcast_setup_at(&first, &path).unwrap();

    assert_eq!(first.revision, second.revision);
}

#[test]
fn a_changed_save_raises_the_revision() {
    let scratch = ScratchDir::new("changed");
    let path = scratch.config();
    let first = save_snapcast_setup_at(&SnapcastSetup::new("snap.example"), &path).unwrap();
    let mut changed = first.clone();
    changed.play_here = true;

    let second = save_snapcast_setup_at(&changed, &path).unwrap();

    assert_eq!(second.revision, first.revision + 1);
}

#[test]
fn snapclient_address_resolves_absent_fields_to_host_and_streaming_port() {
    let setup = SnapcastSetup::new("snap.example");
    assert_eq!(setup.snapclient_address(), "snap.example:1704");
}

#[test]
fn snapclient_address_prefers_the_explicit_snapclient_fields() {
    let mut setup = SnapcastSetup::new("snap.example");
    setup.snapclient_host = Some("client.example".to_string());
    setup.snapclient_port = Some(1705);
    assert_eq!(setup.snapclient_address(), "client.example:1705");
}

/// Contract: the committed-record read is the durable boundary a preference
/// save starts from — `Some` for a saved table, `None` for a missing file or
/// table, so a save can tell "removed" from a malformed file.
#[test]
fn the_committed_record_read_serves_the_saved_table() {
    let scratch = ScratchDir::new("committed");
    let path = scratch.config();

    assert_eq!(committed_snapcast_setup_at(&path).unwrap(), None);

    let setup = SnapcastSetup::new("snap.example");
    save_snapcast_setup_at(&setup, &path).unwrap();

    assert_eq!(committed_snapcast_setup_at(&path).unwrap(), Some(setup));
}
