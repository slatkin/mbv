//! Snapcast setup persistence (change `add-snapcast-service`, design D7):
//! the `[snapcast]` table loads, saves round-trip, removal deletes only the
//! table, and `snapclient_address` is the one place the snapclient endpoint
//! resolves.

use std::path::PathBuf;

use mbv_config::{
    Mixer, Player, SnapcastClientCert, SnapcastSetup, SnapcastTls, committed_snapcast_setup_at,
    parse_config, remove_snapcast_setup_at, save_snapcast_setup_at, update_snapcast_setup_at,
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

/// TLS options with every path set: the CA file and the client pair.
fn full_tls() -> SnapcastTls {
    SnapcastTls {
        ca_file: Some(PathBuf::from("/etc/snapcast/ca.pem")),
        client_cert: Some(SnapcastClientCert {
            cert_file: PathBuf::from("/etc/snapcast/client.crt"),
            key_file: PathBuf::from("/etc/snapcast/client.key"),
        }),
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
    assert_eq!(setup.snapclient_player, Player::Pulse);
    assert_eq!(setup.snapclient_mixer, None);
    assert_eq!(setup.snapclient_soundcard, None);
    assert_eq!(setup.snapclient_latency_ms, None);
    assert_eq!(setup.tls, None);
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
snapclient_player = "alsa"
snapclient_mixer = "hardware"
snapclient_soundcard = "alsa_output.pci-0000_00_1f.3"
snapclient_latency_ms = 200
revision = 4
"#;
    let setup = parse_config(toml).unwrap().snapcast_setup.unwrap();
    assert_eq!(setup.port, 1781);
    assert!(setup.play_here);
    assert_eq!(setup.snapclient_host.as_deref(), Some("client.example"));
    assert_eq!(setup.snapclient_port, Some(1705));
    assert_eq!(setup.snapclient_player, Player::Alsa);
    assert_eq!(setup.snapclient_mixer, Some(Mixer::Hardware));
    assert_eq!(
        setup.snapclient_soundcard.as_deref(),
        Some("alsa_output.pci-0000_00_1f.3")
    );
    assert_eq!(setup.snapclient_latency_ms, Some(200));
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
    setup.snapclient_player = Player::Alsa;
    setup.snapclient_mixer = Some(Mixer::Software);
    setup.snapclient_soundcard = Some("alsa_output.pci-0000_00_1f.3".to_string());
    setup.snapclient_latency_ms = Some(200);
    setup.tls = Some(full_tls());

    save_snapcast_setup_at(&setup, &path).unwrap();

    let loaded = load_saved(&path).snapcast_setup.unwrap();
    assert_eq!(loaded, setup);
}

/// Contract: an option the setup does not carry is absent from the written
/// `[snapcast]` table, so it parses back as `None` and the launched
/// `snapclient` gets no argument for it.
#[test]
fn absent_options_remove_their_toml_entries() {
    let scratch = ScratchDir::new("options-removed");
    let path = scratch.config();
    let mut setup = SnapcastSetup::new("snap.example");
    setup.snapclient_mixer = Some(Mixer::Script);
    setup.snapclient_soundcard = Some("hw:0".to_string());
    setup.snapclient_latency_ms = Some(100);
    setup.tls = Some(full_tls());
    let saved = save_snapcast_setup_at(&setup, &path).unwrap();

    let mut cleared = saved;
    cleared.snapclient_mixer = None;
    cleared.snapclient_soundcard = None;
    cleared.snapclient_latency_ms = None;
    cleared.tls = None;
    let cleared = save_snapcast_setup_at(&cleared, &path).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    let doc: toml::Value = toml::from_str(&text).unwrap();
    let section = doc.get("snapcast").expect("the table survives");
    assert!(section.get("snapclient_mixer").is_none());
    assert!(section.get("snapclient_soundcard").is_none());
    assert!(section.get("snapclient_latency_ms").is_none());
    assert!(section.get("tls").is_none());
    assert!(section.get("tls_ca_file").is_none());
    assert!(section.get("tls_cert_file").is_none());
    assert!(section.get("tls_key_file").is_none());
    let loaded = load_saved(&path).snapcast_setup.unwrap();
    assert_eq!(loaded, cleared);
}

/// Contract (change `snapclient-local-options`): an absent or unrecognized
/// `snapclient_player` resolves to the Pulse player, the default the launched
/// command line always names, while a recognized one round-trips.
#[test]
fn an_absent_or_unknown_player_parses_as_pulse() {
    let absent = parse_config("[snapcast]\nhost = \"snap.example\"").unwrap();
    assert_eq!(
        absent.snapcast_setup.unwrap().snapclient_player,
        Player::Pulse
    );

    let unknown =
        parse_config("[snapcast]\nhost = \"snap.example\"\nsnapclient_player = \"sdl\"").unwrap();
    assert_eq!(
        unknown.snapcast_setup.unwrap().snapclient_player,
        Player::Pulse
    );
}

/// Contract (change `snapclient-local-options`, spec `snapcast-snapclient`
/// *The soundcard and the latency apply only to the ALSA player*): the Pulse
/// player does not erase the saved soundcard and latency — they stay in the
/// record so switching back to ALSA re-applies them.
#[test]
fn a_pulse_record_keeps_its_saved_soundcard_and_latency() {
    let scratch = ScratchDir::new("pulse-keeps-alsa-options");
    let path = scratch.config();
    let mut setup = SnapcastSetup::new("snap.example");
    setup.snapclient_player = Player::Pulse;
    setup.snapclient_soundcard = Some("alsa_output.pci-0000_00_1f.3".to_string());
    setup.snapclient_latency_ms = Some(200);

    save_snapcast_setup_at(&setup, &path).unwrap();

    let loaded = load_saved(&path).snapcast_setup.unwrap();
    assert_eq!(loaded.snapclient_player, Player::Pulse);
    assert_eq!(
        loaded.snapclient_soundcard.as_deref(),
        Some("alsa_output.pci-0000_00_1f.3")
    );
    assert_eq!(loaded.snapclient_latency_ms, Some(200));
}

/// Contract (change `snapclient-local-options`): the save normalizes the
/// soundcard the way the parser does, so a cleared field cannot persist a
/// blank device name. Without the trim, the written key parses back as `None`
/// and every later save of the same record reads as a content change — a
/// spurious revision bump and child restart each time.
#[test]
fn a_blank_soundcard_saves_as_absent() {
    let scratch = ScratchDir::new("blank-soundcard");
    let path = scratch.config();
    let mut setup = SnapcastSetup::new("snap.example");
    setup.snapclient_soundcard = Some("   ".to_string());

    let first = save_snapcast_setup_at(&setup, &path).unwrap();
    let second = save_snapcast_setup_at(&first, &path).unwrap();

    assert_eq!(first.snapclient_soundcard, None);
    assert_eq!(second.revision, first.revision);
    let text = std::fs::read_to_string(&path).unwrap();
    let doc: toml::Value = toml::from_str(&text).unwrap();
    assert!(
        doc.get("snapcast")
            .and_then(|section| section.get("snapclient_soundcard"))
            .is_none(),
        "a blank soundcard writes no key"
    );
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

/// Contract: a save that changes only a local `snapclient` option raises
/// `revision` (change `snapclient-local-options`, design D8), because the
/// Owner's `RevisionMismatch` guard keys on it and a preference save must
/// still signal the local Owner.
#[test]
fn an_option_only_save_raises_the_revision() {
    let scratch = ScratchDir::new("option-changed");
    let path = scratch.config();
    let first = save_snapcast_setup_at(&SnapcastSetup::new("snap.example"), &path).unwrap();
    let mut changed = first.clone();
    changed.snapclient_latency_ms = Some(100);

    let second = save_snapcast_setup_at(&changed, &path).unwrap();

    assert_eq!(second.revision, first.revision + 1);
}

#[test]
fn snapclient_address_resolves_absent_fields_to_host_and_streaming_port() {
    let setup = SnapcastSetup::new("snap.example");
    assert_eq!(setup.snapclient_address(), "snap.example:1704");
}

/// Contract (change `add-snapcast-wss`, design D3): a TLS Snapserver serves
/// its stream on the HTTPS listener, so a TLS setup's Snapclient defaults to
/// the setup's own port, not the plain TCP streaming port.
#[test]
fn snapclient_address_with_tls_defaults_to_the_setup_port() {
    let mut setup = SnapcastSetup::new("snap.example");
    setup.port = 1788;
    setup.tls = Some(SnapcastTls::default());
    assert_eq!(setup.snapclient_address(), "snap.example:1788");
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

/// Contract: a serialized update applies its closure to the committed
/// record — the file's values, not a caller's stale copy — and persists
/// what the closure answers, with the revision raised over it.
#[test]
fn an_update_applies_the_committed_record() {
    let scratch = ScratchDir::new("update");
    let path = scratch.config();
    let saved = save_snapcast_setup_at(&SnapcastSetup::new("snap.example"), &path).unwrap();

    let persisted = update_snapcast_setup_at(&path, |committed| {
        let mut next = committed.expect("a committed record");
        next.play_here = true;
        Some(next)
    })
    .unwrap()
    .expect("a persisted record");

    assert!(persisted.play_here);
    assert_eq!(persisted.revision, saved.revision + 1);
    assert_eq!(committed_snapcast_setup_at(&path).unwrap(), Some(persisted));
}

/// Contract: an update whose closure answers `None` removes the table, and
/// reports `None` when no record was there to begin with.
#[test]
fn an_update_answering_none_removes_the_table() {
    let scratch = ScratchDir::new("update-none");
    let path = scratch.config();
    save_snapcast_setup_at(&SnapcastSetup::new("snap.example"), &path).unwrap();

    assert_eq!(
        update_snapcast_setup_at(&path, |_| None).unwrap(),
        None,
        "the removal reports nothing persisted"
    );
    assert_eq!(committed_snapcast_setup_at(&path).unwrap(), None);

    assert_eq!(
        update_snapcast_setup_at(&path, |_| None).unwrap(),
        None,
        "a second removal is already removed"
    );
}

/// Contract: the save lock serializes two racing read-modify-writes from
/// separate threads, so both changes land whatever the interleaving —
/// without the lock, one thread's save clobbers the other's
/// (the review's cross-process race, run here on two threads).
#[test]
fn racing_updates_land_on_top_of_each_other() {
    let scratch = ScratchDir::new("racing");
    let path = scratch.config();
    let saved = save_snapcast_setup_at(&SnapcastSetup::new("snap.example"), &path).unwrap();

    let flip_play_here = {
        let path = path.clone();
        std::thread::spawn(move || {
            update_snapcast_setup_at(&path, |committed| {
                let mut next = committed.expect("a committed record");
                next.play_here = true;
                Some(next)
            })
            .unwrap();
        })
    };
    let move_host = {
        let path = path.clone();
        std::thread::spawn(move || {
            update_snapcast_setup_at(&path, |committed| {
                let mut next = committed.expect("a committed record");
                next.host = "other.example".to_string();
                Some(next)
            })
            .unwrap();
        })
    };
    flip_play_here.join().unwrap();
    move_host.join().unwrap();

    let persisted = committed_snapcast_setup_at(&path).unwrap().unwrap();
    assert_eq!(persisted.host, "other.example");
    assert!(persisted.play_here);
    assert_eq!(persisted.revision, saved.revision + 2);
}

/// Contract: the setup replacement's Snapclient-preference carry-over reads
/// the committed record under the save lock, so a play-here flip another
/// process (the Tray daemon) writes between the GUI's last cache read and
/// the replacement save survives instead of being reverted by a stale
/// `play_here = false` carried out of memory.
#[test]
fn a_play_here_flip_between_read_and_replacement_save_survives() {
    let scratch = ScratchDir::new("replacement-flip");
    let path = scratch.config();
    save_snapcast_setup_at(&SnapcastSetup::new("snap.example"), &path).unwrap();

    // The Tray daemon flips play-here on disk in its own process.
    update_snapcast_setup_at(&path, |committed| {
        let mut next = committed.expect("a committed record");
        next.play_here = true;
        Some(next)
    })
    .unwrap();

    // The GUI replaces the setup as one locked update that carries the
    // committed record's preferences over — the shape the completion path
    // saves with.
    let persisted = update_snapcast_setup_at(&path, |committed| {
        let mut setup = SnapcastSetup::new("new.example");
        setup.port = 1781;
        if let Some(existing) = committed {
            setup.play_here = existing.play_here;
            setup.snapclient_host = existing.snapclient_host;
            setup.snapclient_port = existing.snapclient_port;
        }
        Some(setup)
    })
    .unwrap()
    .expect("a persisted record");

    assert!(
        persisted.play_here,
        "the Tray's flip survives the replacement"
    );
    assert_eq!(persisted.host, "new.example");
    assert_eq!(persisted.port, 1781);
    assert_eq!(committed_snapcast_setup_at(&path).unwrap(), Some(persisted));
}
