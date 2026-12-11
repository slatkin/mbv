//! The Subsonic setup and `[subsonic.music]` settings (change
//! `add-subsonic-service`, design D6 and D8): the `[subsonic]` table loads only
//! with a server URL and a username, `levels` accepts two lists and warns once
//! on any other, and the defaults are the album level, aggregation on, and the
//! label `Subsonic`.

use mbv_config::{SubsonicMusicSettings, parse_config};
use std::sync::{Arc, Mutex};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::SubscriberExt;

/// Records the `tracing` event names raised on the current thread, so a test
/// can assert the one unsupported-levels warning the parse emits.
#[derive(Clone, Default)]
struct WarningNames(Arc<Mutex<Vec<String>>>);

impl<S: tracing::Subscriber> Layer<S> for WarningNames {
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        self.0
            .lock()
            .unwrap()
            .push(event.metadata().name().to_string());
    }
}

fn parse_with_warnings(toml: &str) -> (mbv_config::Config, Vec<String>) {
    let capture = WarningNames::default();
    let subscriber = tracing_subscriber::registry().with(capture.clone());
    let cfg = tracing::subscriber::with_default(subscriber, || parse_config(toml).unwrap());
    let names = capture.0.lock().unwrap().clone();
    (cfg, names)
}

/// Contract: a `config.toml` written before the Subsonic Service existed has no
/// `[subsonic]` table, is Not configured, and reads the music defaults.
#[test]
fn an_absent_table_is_no_setup_with_the_music_defaults() {
    let cfg = parse_config("[mpv]\nshow_audio_window = false").unwrap();
    assert!(cfg.subsonic_setup.is_none());
    assert_eq!(cfg.subsonic_music, SubsonicMusicSettings::default());
}

/// Contract: the table loads its three keys, with the server URL's trailing
/// slash removed and the username trimmed.
#[test]
fn the_table_loads_its_setup() {
    let toml = r#"
[subsonic]
url = "https://music.example.test/"
username = "  alice  "
revision = 3
"#;
    let setup = parse_config(toml).unwrap().subsonic_setup.unwrap();
    assert_eq!(setup.server_url, "https://music.example.test");
    assert_eq!(setup.username, "alice");
    assert_eq!(setup.revision, 3);
}

/// Contract: every request carries the username, so a table without one is no
/// setup rather than a setup that can never authenticate.
#[test]
fn a_table_without_a_username_is_no_setup() {
    let toml = "[subsonic]\nurl = \"https://music.example.test\"\n";
    assert!(parse_config(toml).unwrap().subsonic_setup.is_none());
}

/// Contract: `levels = ["group", "album"]` is the one shaped list the folder
/// view presents above the albums (design D6).
#[test]
fn music_levels_accept_groups_above_albums() {
    let toml = r#"
[subsonic]
url = "https://music.example.test"
username = "alice"
[subsonic.music]
levels = ["group", "album"]
"#;
    let (cfg, warnings) = parse_with_warnings(toml);
    assert_eq!(cfg.subsonic_music.levels, vec!["group", "album"]);
    assert!(
        warnings.is_empty(),
        "an accepted list warns nothing: {warnings:?}"
    );
}

/// Contract: a new Subsonic setup shows the top-level folders as groups, so the
/// default layout is groups, then albums (spec `subsonic-music-library`).
#[test]
fn the_default_music_levels_are_groups_above_albums() {
    let cfg = parse_config("").unwrap();
    assert_eq!(cfg.subsonic_music.levels, vec!["group", "album"]);
}

/// Contract: design D6 — any other `levels` list logs one warning and means the
/// default.
#[test]
fn unsupported_music_levels_fall_back_to_the_default_with_one_warning() {
    let toml = r#"
[subsonic]
url = "https://music.example.test"
username = "alice"
[subsonic.music]
levels = ["artist", "album"]
"#;
    let (cfg, warnings) = parse_with_warnings(toml);
    assert_eq!(cfg.subsonic_music.levels, vec!["group", "album"]);
    assert_eq!(
        warnings
            .iter()
            .filter(|name| *name == "config.subsonic.levels")
            .count(),
        1,
        "one warning names the unsupported list: {warnings:?}"
    );
}

/// Contract: `[subsonic.music]` carries the aggregation pair, whose defaults
/// are aggregation on and the label `Subsonic`.
#[test]
fn music_reads_the_aggregation_settings() {
    let toml = r#"
[subsonic]
url = "https://music.example.test"
username = "alice"
[subsonic.music]
aggregate_libraries = false
aggregate_name = "My Music"
"#;
    let music = parse_config(toml).unwrap().subsonic_music;
    assert!(!music.aggregate_libraries);
    assert_eq!(music.aggregate_name, "My Music");
    assert_eq!(music.levels, vec!["group", "album"]);
}
