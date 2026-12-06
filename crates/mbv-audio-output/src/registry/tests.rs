use super::*;
use pw::types::ObjectType;

fn map<'a>(entries: &[(&'a str, &'a str)]) -> PropertyMap<'a> {
    entries.iter().copied().collect()
}

fn sink_entries<'a>(name: &'a str, description: &'a str) -> Vec<(&'a str, &'a str)> {
    vec![
        (MEDIA_CLASS_KEY, SINK_CLASS),
        (NAME_KEY, name),
        (DESCRIPTION_KEY, description),
    ]
}

fn stream_entries<'a>(key: &'a str, value: &'a str) -> Vec<(&'a str, &'a str)> {
    vec![(MEDIA_CLASS_KEY, STREAM_CLASS), (key, value)]
}

#[test]
fn sink_appears_and_leaves() {
    let props = map(&sink_entries("alsa_output.speakers", "Speakers"));
    let mut state = RegistryState::default();

    assert_eq!(state.classify(&ObjectType::Node, &props), Bind::Sink);
    assert!(state.add_sink(7, &props));
    assert_eq!(
        state.snapshot().sinks,
        vec![OutputDevice {
            name: "alsa_output.speakers".to_string(),
            description: "Speakers".to_string(),
        }]
    );

    assert!(!state.remove_global(7));
    assert_eq!(state.snapshot().sinks, Vec::new());
}

#[test]
fn sink_without_description_is_described_by_its_name() {
    let props = map(&[
        (MEDIA_CLASS_KEY, SINK_CLASS),
        (NAME_KEY, "alsa_output.speakers"),
    ]);

    let device = output_device(&props).expect("a named sink is a device");

    assert_eq!(device.description, "alsa_output.speakers");
}

#[test]
fn sink_without_name_is_no_device() {
    let props = map(&[(MEDIA_CLASS_KEY, SINK_CLASS)]);
    let mut state = RegistryState::default();

    assert!(!state.add_sink(7, &props));
    assert_eq!(state.snapshot().sinks, Vec::new());
}

#[test]
fn mbv_stream_matches() {
    let props = map(&stream_entries(APPLICATION_NAME_KEY, MBV_APPLICATION_NAME));

    assert_eq!(
        bind_decision(&ObjectType::Node, &props, false),
        Bind::LocalStream
    );
}

#[test]
fn snapclient_stream_matches_only_when_the_match_is_on() {
    let props = map(&stream_entries(APPLICATION_BINARY_KEY, SNAPCLIENT_BINARY));

    assert_eq!(bind_decision(&ObjectType::Node, &props, false), Bind::None);
    assert_eq!(
        bind_decision(&ObjectType::Node, &props, true),
        Bind::LocalStream
    );
}

#[test]
fn another_application_stream_never_matches() {
    let props = map(&stream_entries(APPLICATION_NAME_KEY, "firefox"));

    assert_eq!(bind_decision(&ObjectType::Node, &props, false), Bind::None);
    assert_eq!(bind_decision(&ObjectType::Node, &props, true), Bind::None);
}

#[test]
fn matching_stream_is_counted_and_leaves() {
    let mut state = RegistryState::default();

    state.add_stream(11);
    assert_eq!(state.snapshot().local_streams, 1);

    assert!(!state.remove_global(11));
    assert_eq!(state.snapshot().local_streams, 0);
}

#[test]
fn default_metadata_global_is_bound() {
    let props = map(&[(METADATA_NAME_KEY, DEFAULT_METADATA_NAME)]);

    assert_eq!(
        bind_decision(&ObjectType::Metadata, &props, false),
        Bind::DefaultMetadata
    );
}

#[test]
fn default_sink_metadata_sets_the_default() {
    let mut state = RegistryState::default();

    state.apply_metadata(
        Some(DEFAULT_SINK_KEY),
        Some(r#"{"name":"alsa_output.speakers"}"#),
    );

    assert_eq!(
        state.snapshot().default_sink,
        Some("alsa_output.speakers".to_string())
    );
}

#[test]
fn cleared_default_metadata_clears_the_default() {
    let mut state = RegistryState::default();
    state.apply_metadata(
        Some(DEFAULT_SINK_KEY),
        Some(r#"{"name":"alsa_output.speakers"}"#),
    );

    state.apply_metadata(None, None);

    assert_eq!(state.snapshot().default_sink, None);
}

#[test]
fn removed_default_metadata_clears_the_default() {
    let mut state = RegistryState::default();
    state.add_metadata(3);
    state.apply_metadata(
        Some(DEFAULT_SINK_KEY),
        Some(r#"{"name":"alsa_output.speakers"}"#),
    );

    assert!(state.remove_global(3));
    assert_eq!(state.snapshot().default_sink, None);
}
