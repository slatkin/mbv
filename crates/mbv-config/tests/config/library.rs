use mbv_config::parse_config;
use mbv_queue::FeedKind;
use std::fmt::Write as _;
use tracing_subscriber::Layer;
use tracing_subscriber::layer::SubscriberExt;

/// Captures `tracing` event names and fields on the current thread, so a test
/// can assert the one legacy-key warning the parse emits.
#[derive(Clone, Default)]
struct WarningCapture(std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>);

struct FieldVisitor<'a>(&'a mut String);

impl tracing::field::Visit for FieldVisitor<'_> {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if !self.0.is_empty() {
            self.0.push_str(", ");
        }
        let _ = write!(self.0, "{}={:?}", field.name(), value);
    }
}

impl<S: tracing::Subscriber> Layer<S> for WarningCapture {
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        let mut fields = String::new();
        event.record(&mut FieldVisitor(&mut fields));
        self.0
            .lock()
            .unwrap()
            .push((event.metadata().name().to_string(), fields));
    }
}

fn parse_with_warnings(toml: &str) -> (mbv_config::Config, Vec<(String, String)>) {
    let capture = WarningCapture::default();
    let subscriber = tracing_subscriber::registry().with(capture.clone());
    let cfg = tracing::subscriber::with_default(subscriber, || parse_config(toml).unwrap());
    let events = capture.0.lock().unwrap().clone();
    (cfg, events)
}

#[test]
fn parse_reads_emby_table_keys() {
    let toml = r#"
[server]
url = "http://host"
[emby]
hidden_libraries = ["Movies"]
feed_view_libraries = ["YouTube"]
[emby.music]
levels = ["album"]
[emby.movies]
aggregate_libraries = false
aggregate_name = "Films"
"#;
    let (cfg, events) = parse_with_warnings(toml);
    assert_eq!(cfg.hidden_libraries, vec!["movies"]);
    assert_eq!(cfg.feed_view_libraries, vec!["youtube"]);
    assert_eq!(cfg.music_levels, vec!["album"]);
    let movies = cfg.aggregation_for("movies");
    assert!(!movies.aggregate_libraries);
    assert_eq!(movies.aggregate_name.as_deref(), Some("Films"));
    assert!(
        !events
            .iter()
            .any(|(name, _)| name == "config.library.legacy_key"),
        "new keys alone log no legacy warning: {events:?}"
    );
}

#[test]
fn parse_falls_back_to_legacy_library_keys_with_one_warning() {
    let toml = r#"
[server]
url = "http://host"
[library]
hidden_libraries = ["Movies"]
feed_view_libraries = ["YouTube"]
[library.music]
levels = ["group", "album"]
[library.movies]
aggregate_libraries = false
"#;
    let (cfg, events) = parse_with_warnings(toml);
    assert_eq!(cfg.hidden_libraries, vec!["movies"]);
    assert_eq!(cfg.feed_view_libraries, vec!["youtube"]);
    assert_eq!(cfg.music_levels, vec!["group", "album"]);
    assert!(!cfg.aggregation_for("movies").aggregate_libraries);
    let warnings: Vec<&(String, String)> = events
        .iter()
        .filter(|(name, _)| name == "config.library.legacy_key")
        .collect();
    assert_eq!(
        warnings.len(),
        1,
        "exactly one legacy-key warning: {events:?}"
    );
    let fields = &warnings[0].1;
    assert!(fields.contains("[library].hidden_libraries"), "{fields}");
    assert!(fields.contains("[library].feed_view_libraries"), "{fields}");
    assert!(fields.contains("[library.music].levels"), "{fields}");
    assert!(fields.contains("[library.movies]"), "{fields}");
}

#[test]
fn parse_new_emby_keys_win_over_legacy() {
    let toml = r#"
[server]
url = "http://host"
[library]
hidden_libraries = ["Old"]
[library.music]
levels = ["group", "album"]
[emby]
hidden_libraries = ["New"]
[emby.music]
levels = ["album"]
"#;
    let (cfg, _) = parse_with_warnings(toml);
    assert_eq!(cfg.hidden_libraries, vec!["new"]);
    assert_eq!(cfg.music_levels, vec!["album"]);
}

#[test]
fn parse_library_defaults_when_neither_place_holds_keys() {
    let toml = "[server]\nurl = \"http://host\"";
    let (cfg, events) = parse_with_warnings(toml);
    assert_eq!(cfg.hidden_libraries, vec!["live tv"]);
    assert_eq!(cfg.music_levels, [] as [std::string::String; 0]);
    assert!(
        !events
            .iter()
            .any(|(name, _)| name == "config.library.legacy_key")
    );
}

#[test]
fn parse_music_levels_group_album() {
    let toml = "[server]\nurl = \"http://host\"\n[library.music]\nlevels = [\"group\", \"album\"]";
    let cfg = parse_config(toml).unwrap();
    assert_eq!(cfg.music_levels, vec!["group", "album"]);
}

#[test]
fn parse_music_levels_album_only() {
    let toml = "[server]\nurl = \"http://host\"\n[library.music]\nlevels = [\"album\"]";
    let cfg = parse_config(toml).unwrap();
    assert_eq!(cfg.music_levels, vec!["album"]);
}

#[test]
fn parse_music_levels_missing_defaults_empty() {
    let toml = "[server]\nurl = \"http://host\"";
    assert_eq!(
        parse_config(toml).unwrap().music_levels,
        [] as [std::string::String; 0]
    );
}

#[test]
fn parse_library_aggregation_defaults_when_section_absent() {
    let toml = "[server]\nurl = \"http://host\"";
    let music = parse_config(toml).unwrap().aggregation_for("music");
    assert!(music.aggregate_libraries, "aggregation defaults on");
    assert_eq!(music.aggregate_name, None);
}

#[test]
fn parse_library_aggregation_reads_a_set_value() {
    let toml = r#"
[server]
url = "http://host"
[library.movies]
aggregate_libraries = false
aggregate_name = "Films"
"#;
    let cfg = parse_config(toml).unwrap();
    let movies = cfg.aggregation_for("movies");
    assert!(!movies.aggregate_libraries);
    assert_eq!(movies.aggregate_name.as_deref(), Some("Films"));
    assert!(
        cfg.aggregation_for("music").aggregate_libraries,
        "an unset type keeps the default"
    );
}

// always_play_next and start_on_queue live in [queue].
#[test]
fn parse_always_play_next_in_wrong_section_is_ignored() {
    let toml = "[server]\nurl = \"http://host\"\nalways_play_next = true";
    assert!(
        !parse_config(toml).unwrap().always_play_next,
        "always_play_next must be in [queue], not [server]"
    );
}

#[test]
fn parse_feeds_basic() {
    let toml = r#"
[server]
url = "http://host"
[[feeds]]
name = "Nova"
url = "https://novaramedia.com/feed/"
kind = "video"
[[feeds]]
name = "Radio"
url = "https://example.com/podcast.xml"
kind = "audio"
"#;
    let cfg = parse_config(toml).unwrap();
    assert_eq!(cfg.feeds.len(), 2);
    assert_eq!(cfg.feeds[0].name, "Nova");
    assert_eq!(cfg.feeds[0].url, "https://novaramedia.com/feed/");
    assert_eq!(cfg.feeds[0].kind, FeedKind::Video);
    assert_eq!(cfg.feeds[1].name, "Radio");
    assert_eq!(cfg.feeds[1].kind, FeedKind::Audio);
}

#[test]
fn parse_feeds_tolerates_partial_rows() {
    let toml = r#"
[server]
url = "http://host"
[[feeds]]
name = "No URL"
[[feeds]]
url = "https://host.example/feed.xml"
[[feeds]]
name = "Odd kind"
url = "https://odd.example/rss"
kind = "podcast"
"#;
    let cfg = parse_config(toml).unwrap();
    // URL-less row skipped; name-less row falls back to the host;
    // unknown kind defaults to Video.
    assert_eq!(cfg.feeds.len(), 2);
    assert_eq!(cfg.feeds[0].name, "host.example");
    assert_eq!(cfg.feeds[0].kind, FeedKind::Video);
    assert_eq!(cfg.feeds[1].name, "Odd kind");
    assert_eq!(cfg.feeds[1].kind, FeedKind::Video);
}

#[test]
fn parse_feeds_without_server_section() {
    // No [server] at all: feeds still parse, everything else defaults.
    let toml = r#"
[[feeds]]
name = "Only"
url = "https://only.example/feed"
"#;
    let cfg = parse_config(toml).unwrap();
    assert_eq!(cfg.server_url, "");
    assert_eq!(cfg.hidden_libraries, vec!["live tv"]);
    assert_eq!(cfg.feeds.len(), 1);
    assert_eq!(cfg.feeds[0].name, "Only");
}

#[test]
fn parse_no_feeds_defaults_empty() {
    let cfg = parse_config("[server]\nurl = \"http://host\"").unwrap();
    assert!(cfg.feeds.is_empty());
}
