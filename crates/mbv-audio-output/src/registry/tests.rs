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

fn serial_sink_entries<'a>(
    name: &'a str,
    description: &'a str,
    serial: &'a str,
) -> Vec<(&'a str, &'a str)> {
    let mut entries = sink_entries(name, description);
    entries.push((OBJECT_SERIAL_KEY, serial));
    entries
}

fn stream_entries<'a>(key: &'a str, value: &'a str) -> Vec<(&'a str, &'a str)> {
    vec![(MEDIA_CLASS_KEY, STREAM_CLASS), (key, value)]
}

fn mbv_stream<'a>() -> PropertyMap<'a> {
    map(&stream_entries(APPLICATION_NAME_KEY, MBV_APPLICATION_NAME))
}

/// The snapshot choice a `Choose` command holds.
fn chosen_by_a_person(sink_name: &str) -> OutputChoice {
    OutputChoice {
        sink_name: sink_name.to_string(),
        source: ChoiceSource::User,
    }
}

const HEADSET: &str = "alsa_output.headset";

/// A state with one sink carrying serial 4204 and two mbv streams.
fn placed() -> RegistryState {
    let mut state = RegistryState::default();
    state.add_sink(7, &map(&serial_sink_entries(HEADSET, "Headset", "4204")));
    state.add_stream(11, &mbv_stream());
    state.add_stream(12, &mbv_stream());
    state
}

fn place(subject: u32, serial: &str) -> MetadataWrite {
    MetadataWrite::Place {
        subject,
        serial: serial.to_string(),
    }
}

fn clear(subject: u32) -> MetadataWrite {
    MetadataWrite::Clear { subject }
}

#[test]
fn sink_appears_and_leaves() {
    let props = map(&sink_entries("alsa_output.speakers", "Speakers"));
    let mut state = RegistryState::default();

    assert_eq!(bind_decision(&ObjectType::Node, &props), Bind::Sink);
    assert!(state.add_sink(7, &props));
    assert_eq!(
        state.snapshot().sinks,
        vec![OutputDevice {
            name: "alsa_output.speakers".to_string(),
            description: "Speakers".to_string(),
            bluetooth_address: None,
        }]
    );

    assert!(!state.remove_global(7).metadata_removed);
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

    assert_eq!(bind_decision(&ObjectType::Node, &props), Bind::OutputStream);
    assert!(stream_matches(&props, false));
}

#[test]
fn snapclient_stream_matches_only_when_the_match_is_on() {
    let props = map(&stream_entries(APPLICATION_BINARY_KEY, SNAPCLIENT_BINARY));

    assert_eq!(bind_decision(&ObjectType::Node, &props), Bind::OutputStream);
    assert!(!stream_matches(&props, false));
    assert!(stream_matches(&props, true));
}

#[test]
fn another_application_stream_never_matches() {
    let props = map(&stream_entries(APPLICATION_NAME_KEY, "firefox"));

    assert_eq!(bind_decision(&ObjectType::Node, &props), Bind::OutputStream);
    assert!(!stream_matches(&props, false));
    assert!(!stream_matches(&props, true));
}

#[test]
fn default_metadata_global_is_bound() {
    let props = map(&[(METADATA_NAME_KEY, DEFAULT_METADATA_NAME)]);

    assert_eq!(
        bind_decision(&ObjectType::Metadata, &props),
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

    assert!(state.remove_global(3).metadata_removed);
    assert_eq!(state.snapshot().default_sink, None);
}

#[test]
fn choose_writes_one_key_per_mbv_stream() {
    let mut state = placed();
    state.apply_metadata(
        Some(DEFAULT_SINK_KEY),
        Some(r#"{"name":"alsa_output.speakers"}"#),
    );

    let writes = state.choose(Some(HEADSET.to_string()));

    assert_eq!(writes, vec![place(11, "4204"), place(12, "4204")]);
    assert_eq!(state.snapshot().chosen, Some(chosen_by_a_person(HEADSET)));
    assert_eq!(
        state.snapshot().default_sink,
        Some("alsa_output.speakers".to_string()),
        "the choice leaves the system default sink alone"
    );
}

/// Spec "Choosing a device moves mbv's audio streams", the clocked case: mpv
/// feeds the `Snapserver` and so holds no local stream, so the choice's writes
/// name the `Snapclient` stream alone.
#[test]
fn clocked_output_moves_only_the_snapclient() {
    let mut state = RegistryState::default();
    state.add_sink(7, &map(&serial_sink_entries(HEADSET, "Headset", "4204")));
    state.add_stream(
        13,
        &map(&stream_entries(APPLICATION_BINARY_KEY, SNAPCLIENT_BINARY)),
    );
    state.set_snapclient_match(true);

    let writes = state.choose(Some(HEADSET.to_string()));

    assert_eq!(writes, vec![place(13, "4204")]);
}

#[test]
fn choose_the_system_default_clears_the_keys() {
    let mut state = placed();
    state.choose(Some(HEADSET.to_string()));

    let writes = state.choose(None);

    assert_eq!(writes, vec![clear(11), clear(12)]);
    assert_eq!(state.snapshot().chosen, None);
}

#[test]
fn choose_skips_an_application_the_worker_does_not_move() {
    let mut state = placed();
    state.add_stream(13, &map(&stream_entries(APPLICATION_NAME_KEY, "firefox")));

    let writes = state.choose(Some(HEADSET.to_string()));

    assert_eq!(writes, vec![place(11, "4204"), place(12, "4204")]);
}

#[test]
fn new_stream_gets_the_held_choice() {
    let mut state = placed();
    state.choose(Some(HEADSET.to_string()));

    assert_eq!(state.add_stream(13, &mbv_stream()), vec![place(13, "4204")]);
}

#[test]
fn removed_chosen_sink_clears_the_choice_and_its_keys() {
    let mut state = placed();
    let writes = state.choose(Some(HEADSET.to_string()));
    state.mark_applied(&writes);

    let removal = state.remove_global(7);

    assert_eq!(removal.writes, vec![clear(11), clear(12)]);
    assert_eq!(state.snapshot().chosen, None);
}

#[test]
fn reappearing_sink_keeps_the_choice_cleared() {
    let props = map(&serial_sink_entries(HEADSET, "Headset", "4204"));
    let mut state = placed();
    state.choose(Some(HEADSET.to_string()));
    state.remove_global(7);

    assert!(state.add_sink(8, &props));
    assert_eq!(state.snapshot().chosen, None);
    assert_eq!(state.add_stream(13, &mbv_stream()), Vec::new());
}

#[test]
fn snapclient_stream_that_played_first_gets_the_chosen_sink() {
    let mut state = placed();
    state.add_stream(
        13,
        &map(&stream_entries(APPLICATION_BINARY_KEY, SNAPCLIENT_BINARY)),
    );
    let writes = state.choose(Some(HEADSET.to_string()));
    state.mark_applied(&writes);

    assert_eq!(state.set_snapclient_match(true), vec![place(13, "4204")]);
}

#[test]
fn snapclient_stream_that_arrives_after_the_match_gets_the_held_choice() {
    let mut state = placed();
    state.choose(Some(HEADSET.to_string()));
    state.set_snapclient_match(true);

    let writes = state.add_stream(
        13,
        &map(&stream_entries(APPLICATION_BINARY_KEY, SNAPCLIENT_BINARY)),
    );

    assert_eq!(writes, vec![place(13, "4204")]);
}

/// A state with a `Snapcast` stream the held choice reaches under the match.
fn with_matched_snapclient() -> RegistryState {
    let mut state = placed();
    state.add_stream(
        13,
        &map(&stream_entries(APPLICATION_BINARY_KEY, SNAPCLIENT_BINARY)),
    );
    let writes = state.choose(Some(HEADSET.to_string()));
    state.mark_applied(&writes);
    let writes = state.set_snapclient_match(true);
    state.mark_applied(&writes);
    state
}

#[test]
fn turning_the_snapclient_match_off_clears_the_keys_it_wrote() {
    let mut state = with_matched_snapclient();

    assert_eq!(state.set_snapclient_match(false), vec![clear(13)]);
}

#[test]
fn a_cleared_snapclient_stream_is_not_cleared_again() {
    let mut state = with_matched_snapclient();
    state.set_snapclient_match(false);

    assert_eq!(state.remove_global(7).writes, vec![clear(11), clear(12)]);
}

#[test]
fn choose_of_a_sink_that_is_not_listed_clears_the_previous_keys() {
    let mut state = placed();
    state.choose(Some(HEADSET.to_string()));

    let writes = state.choose(Some("alsa_output.gone".to_string()));

    assert_eq!(writes, vec![clear(11), clear(12)]);
    assert_eq!(state.snapshot().chosen, None);
}

/// Review defect of PR 1097: the ledger marks only what the metadata proxy
/// applied, so a choice planned while the proxy was unbound leaves every
/// matching stream unwritten, and `reapply_choice` (the bind-time re-run)
/// reaches all of them.
#[test]
fn a_choice_planned_while_unbound_reapplies_to_every_matching_stream() {
    let mut state = placed();
    let _planned = state.choose(Some(HEADSET.to_string()));

    assert_eq!(
        state.reapply_choice(),
        vec![place(11, "4204"), place(12, "4204")],
        "nothing was applied, so the re-run still reaches every matching stream"
    );

    let writes = state.reapply_choice();
    state.mark_applied(&writes);

    assert_eq!(
        state.reapply_choice(),
        Vec::new(),
        "once the writes landed, the re-run has nothing left to place"
    );
}

/// The bind-time re-run reaches a stream that appeared while the proxy was
/// unbound, and skips the streams whose keys already landed.
#[test]
fn reapply_choice_reaches_only_the_streams_without_a_key() {
    let mut state = placed();
    let writes = state.choose(Some(HEADSET.to_string()));
    state.mark_applied(&writes);
    state.add_stream(13, &mbv_stream());

    assert_eq!(state.reapply_choice(), vec![place(13, "4204")]);
}

/// The first registry roundtrip only permits the rule to write: it moves nothing and sets no
/// choice.
#[test]
fn the_first_roundtrip_marks_the_state_applied() {
    let mut state = placed();
    let before = state.snapshot();

    state.mark_applied_roundtrip();

    assert!(state.applied);
    assert_eq!(state.snapshot(), before);
}
