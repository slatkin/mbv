use super::*;

use crate::ChoiceSource;

/// The choice a `Choose` command holds for the headset sink.
fn headset_choice() -> OutputChoice {
    OutputChoice {
        sink_name: "alsa_output.headset".to_string(),
        source: ChoiceSource::User,
    }
}

fn place(subject: u32, serial: &str) -> MetadataWrite {
    MetadataWrite::Place {
        subject,
        serial: serial.to_string(),
    }
}

#[test]
fn sink_choice_places_every_stream() {
    let writes = place_writes(Resolved::Sink("4204"), &[11, 12]);

    assert_eq!(writes, vec![place(11, "4204"), place(12, "4204")]);
}

#[test]
fn system_default_clears_every_stream() {
    let writes = place_writes(Resolved::Default, &[11, 12]);

    assert_eq!(
        writes,
        vec![
            MetadataWrite::Clear { subject: 11 },
            MetadataWrite::Clear { subject: 12 },
        ]
    );
}

#[test]
fn unlisted_sink_writes_nothing() {
    assert_eq!(place_writes(Resolved::Unlisted, &[11]), Vec::new());
}

#[test]
fn stream_that_appears_under_the_system_default_writes_nothing() {
    assert_eq!(join_writes(Resolved::Default, &[11]), Vec::new());
}

#[test]
fn stream_that_appears_under_a_choice_gets_the_serial() {
    assert_eq!(
        join_writes(Resolved::Sink("4204"), &[11]),
        vec![place(11, "4204")]
    );
}

#[test]
fn release_forgets_the_choice_and_returns_its_streams() {
    let mut placement = Placement::default();
    placement.hold(Some(headset_choice()));
    placement.mark_written(&[11, 12]);

    assert_eq!(placement.release(), vec![11, 12]);
    assert_eq!(placement.chosen(), None);
}

#[test]
fn unmatched_written_streams_are_returned_for_clearing() {
    let mut placement = Placement::default();
    placement.hold(Some(headset_choice()));
    placement.mark_written(&[11, 12]);

    assert_eq!(placement.take_unmatched(&[11]), vec![12]);
    assert!(placement.is_written(11));
    assert!(!placement.is_written(12));
}

#[test]
fn forgotten_stream_is_no_longer_written() {
    let mut placement = Placement::default();
    placement.hold(Some(headset_choice()));
    placement.mark_written(&[11, 12]);

    placement.forget_stream(12);

    assert!(placement.is_written(11));
    assert!(!placement.is_written(12));
}
