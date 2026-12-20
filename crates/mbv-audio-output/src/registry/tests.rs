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

/// The snapshot choice the rule holds.
fn chosen_by_the_rule(sink_name: &str) -> OutputChoice {
    OutputChoice {
        sink_name: sink_name.to_string(),
        source: ChoiceSource::Priority,
    }
}

/// The ranking entry that names `sink_name`; the label plays no part in the rule.
fn ranked_sink(sink_name: &str) -> PriorityDevice {
    PriorityDevice::Sink {
        name: sink_name.to_string(),
        label: sink_name.to_string(),
    }
}

const HEADSET: &str = "alsa_output.headset";
const SPEAKERS: &str = "alsa_output.speakers";
const MONITOR: &str = "alsa_output.monitor";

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
    assert_eq!(state.add_sink(7, &props), Vec::new());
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

    assert_eq!(state.add_sink(7, &props), Vec::new());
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

    assert_eq!(state.add_sink(8, &props), Vec::new());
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

/// The first registry roundtrip sets `applied`: with an empty ranking the rule has nothing to
/// move and sets no choice.
#[test]
fn the_first_roundtrip_marks_the_state_applied() {
    let mut state = placed();
    let before = state.snapshot();

    let writes = state.mark_applied_roundtrip();

    assert!(state.applied);
    assert_eq!(state.snapshot(), before);
    assert_eq!(writes, Vec::new(), "an empty ranking asks for no move");
}

/// Design D2, the ranked sink that arrives: it takes over from a manual pick.
#[test]
fn a_ranked_sink_added_after_a_manual_pick_takes_over() {
    let mut state = placed();
    state.mark_applied_roundtrip();
    state.set_priority(vec![ranked_sink(SPEAKERS)]);
    state.choose(Some(HEADSET.to_string()));

    let writes = state.add_sink(8, &map(&serial_sink_entries(SPEAKERS, "Speakers", "5100")));

    assert_eq!(writes, vec![place(11, "5100"), place(12, "5100")]);
    assert_eq!(state.snapshot().chosen, Some(chosen_by_the_rule(SPEAKERS)));
}

/// Design D2, the unranked sink that arrives: it is not an event the rule answers.
#[test]
fn an_unranked_sink_added_applies_nothing() {
    let mut state = placed();
    state.add_sink(8, &map(&serial_sink_entries(SPEAKERS, "Speakers", "5100")));
    state.mark_applied_roundtrip();
    state.set_priority(vec![ranked_sink(HEADSET)]);
    state.choose(Some(SPEAKERS.to_string()));

    let writes = state.add_sink(9, &map(&serial_sink_entries(MONITOR, "Monitor", "6100")));

    assert_eq!(writes, Vec::new());
    assert_eq!(state.snapshot().chosen, Some(chosen_by_a_person(SPEAKERS)));
}

/// Design D2, the chosen sink that leaves: the rule falls to the next ranked sink that is present.
#[test]
fn removal_of_the_chosen_sink_falls_to_the_next_ranked_sink() {
    let mut state = placed();
    state.add_sink(8, &map(&serial_sink_entries(SPEAKERS, "Speakers", "5100")));
    state.choose(Some(HEADSET.to_string()));
    state.mark_applied_roundtrip();
    state.set_priority(vec![ranked_sink(HEADSET), ranked_sink(SPEAKERS)]);

    let removal = state.remove_global(7);

    assert_eq!(removal.writes, vec![place(11, "5100"), place(12, "5100")]);
    assert_eq!(state.snapshot().chosen, Some(chosen_by_the_rule(SPEAKERS)));
}

/// Design D2, the chosen sink that leaves with no ranked sink left: the streams follow the system
/// default, and no source is held.
#[test]
fn removal_of_the_chosen_sink_with_no_ranked_sink_left_chooses_the_default() {
    let mut state = placed();
    state.choose(Some(HEADSET.to_string()));
    state.mark_applied_roundtrip();
    state.set_priority(vec![ranked_sink(HEADSET)]);

    let removal = state.remove_global(7);

    assert_eq!(removal.writes, vec![clear(11), clear(12)]);
    assert_eq!(state.snapshot().chosen, None);
}

/// Design D2: the rule waits for the first `core.sync` roundtrip, so the start applies it once on
/// the full device list instead of moving the streams through each ranked sink in turn.
#[test]
fn nothing_applies_before_the_first_roundtrip() {
    let mut state = placed();

    let stored = state.set_priority(vec![ranked_sink(SPEAKERS)]);
    let arrival = state.add_sink(8, &map(&serial_sink_entries(SPEAKERS, "Speakers", "5100")));

    assert_eq!(stored, Vec::new());
    assert_eq!(arrival, Vec::new());
    assert_eq!(state.snapshot().chosen, None);
    assert_eq!(
        state.mark_applied_roundtrip(),
        vec![place(11, "5100"), place(12, "5100")]
    );
}

/// Design D2, the chosen sink that leaves before the first roundtrip: the removal
/// clears the keys the choice wrote, and the roundtrip's own rule run still lands
/// the streams on the ranked sink that is present (review of PR 1097: the removal
/// must not leave the streams on the system default with a ranked device up).
#[test]
fn a_removal_before_the_first_roundtrip_still_falls_to_the_ranked_sink() {
    let mut state = placed();
    state.add_sink(8, &map(&serial_sink_entries(SPEAKERS, "Speakers", "5100")));
    let writes = state.choose(Some(HEADSET.to_string()));
    state.mark_applied(&writes);
    state.set_priority(vec![ranked_sink(HEADSET), ranked_sink(SPEAKERS)]);

    let removal = state.remove_global(7);

    assert_eq!(removal.writes, vec![clear(11), clear(12)]);
    assert!(!state.applied, "no roundtrip has run yet");
    assert_eq!(
        state.mark_applied_roundtrip(),
        vec![place(11, "5100"), place(12, "5100")]
    );
    assert_eq!(state.snapshot().chosen, Some(chosen_by_the_rule(SPEAKERS)));
}

/// Design D7: one publish calls the change hook once, and the hook runs with the session
/// borrow and the snapshot lock released, so it may read the worker again.
///
/// The worker needs a `PipeWire` connection to start, so the seam is the publish helper that
/// every publish site goes through.
#[test]
fn a_publish_calls_the_change_hook_once() {
    let snapshot = Arc::new(Mutex::new(None));
    let calls = Rc::new(RefCell::new(0_u32));
    let published: Rc<RefCell<Option<Rc<RefCell<Session>>>>> = Rc::new(RefCell::new(None));

    let hook_calls = Rc::clone(&calls);
    let hook_published = Rc::clone(&published);
    let hook_snapshot = Arc::clone(&snapshot);
    let on_change: ChangeHook = Rc::new(move || {
        *hook_calls.borrow_mut() += 1;
        let session = hook_published
            .borrow()
            .clone()
            .expect("the session is published");
        assert!(
            session.try_borrow().is_ok(),
            "the hook runs with no session borrow held"
        );
        assert!(
            hook_snapshot.try_lock().is_ok(),
            "the hook runs with the snapshot lock released"
        );
    });

    let session = Rc::new(RefCell::new(Session::new(Arc::clone(&snapshot), on_change)));
    *published.borrow_mut() = Some(Rc::clone(&session));

    publish_session(&session);

    assert_eq!(*calls.borrow(), 1, "one publish calls the hook once");
    *published.borrow_mut() = None;
}
