//! SNAPCAST LIST's card-composition tests (Snapcast fidelity pass, checklist
//! 7.2): the Ready screen's header strip, the one card each group paints with
//! the gap between two cards, the picked group's raised head, and the speaker
//! row's latency, mute control, and slider thumb. The parent module holds the
//! document harness these tests build through.

use rstest::rstest;

use super::{
    attribute_values, built, built_picked, frame, marked_attribute, marked_texts, not_ready_frame,
    presents,
};

/// Contract (Snapcast fidelity pass, checklist 7.2; user requirement
/// 2026-12-02): the Ready screen paints its header strip — the Snapcast mark,
/// the host and port, the state pill, and the local Snapclient's toggle — and
/// no counts line.
#[test]
fn the_ready_screen_paints_its_header_strip() {
    let doc = built(frame());
    assert!(presents(
        &doc,
        "[data-snapcast-header] [data-library-list-mark=\"snapcast\"]"
    ));
    assert_eq!(
        marked_texts(&doc, "data-snapcast-host"),
        vec!["music.local:1780"]
    );
    assert_eq!(
        marked_texts(&doc, "data-snapcast-state-pill"),
        vec!["Ready"]
    );
    assert_eq!(
        marked_texts(&doc, "data-snapcast-counts"),
        Vec::<String>::new()
    );
    assert!(presents(&doc, "[data-snapcast-play-here]"));
}

/// Contract (Snapcast fidelity pass, checklist 7.2): each group's head and its
/// speaker rows paint one card — the head rounds its top, the last row rounds
/// its bottom — and a spacer row holds the gap between two cards.
#[test]
fn each_group_paints_one_card_with_gaps_between_cards() {
    let doc = built(frame());
    assert_eq!(
        attribute_values(&doc, "data-snapcast-card"),
        vec!["top", "middle", "bottom", "only", "top", "bottom"]
    );
    assert_eq!(
        attribute_values(&doc, "data-list-heading"),
        vec!["GROUPS", "STREAMS"]
    );
    let gaps = attribute_values(&doc, "data-list-row")
        .iter()
        .filter(|role| role.as_str() == "spacer")
        .count();
    assert_eq!(gaps, 4);
}

/// Contract (Snapcast fidelity pass, checklist 7.2): the group that holds the
/// pick paints the raised head, and the group the pick does not touch paints
/// the resting one.
#[test]
fn the_group_that_holds_the_pick_paints_the_picked_head() {
    let doc = built_picked(frame(), "client:living");
    assert!(presents(
        &doc,
        "[data-snapcast-id=\"downstairs\"][data-snapcast-group-picked]"
    ));
    assert!(!presents(
        &doc,
        "[data-snapcast-id=\"office\"][data-snapcast-group-picked]"
    ));
}

/// Contract (Snapcast fidelity pass, checklist 7.2): every connected speaker
/// row paints its latency, and a Snapclient that reports none paints a dash —
/// the same shape the volume cell beside it paints — instead of the "+0 ms"
/// the default would read.
#[test]
fn every_connected_speaker_row_paints_its_latency() {
    let mut fixture = frame();
    fixture.groups[0].clients[0].latency_ms = None;
    fixture.groups[0].clients[1].latency_ms = Some(25);
    let doc = built(fixture);
    assert_eq!(
        marked_texts(&doc, "data-snapcast-latency"),
        vec!["\u{2014}", "+25 ms", "+0 ms"]
    );
}

/// Contract (Snapcast fidelity pass, checklist 7.2): every volume slider paints
/// its green thumb at the volume it shows.
#[test]
fn every_volume_slider_paints_its_thumb() {
    let doc = built(frame());
    assert_eq!(
        attribute_values(&doc, "data-snapcast-slider-thumb"),
        vec!["58", "46", "70", "0"]
    );
}

/// Contract (`add-snapcast-service` design D6; the press map is
/// `slider_value_at`): the slider's thumb paints at the volume's percent of
/// the track — the same fraction the press map reads a pointer at, so the
/// thumb sits exactly where a press reports the value it shows.
#[rstest]
#[case::rest(0, "left: 0%")]
#[case::full(100, "left: 100%")]
fn the_thumb_paints_at_the_volumes_percent_of_the_track(#[case] volume: i64, #[case] left: &str) {
    let mut fixture = frame();
    // The first painted slider is the multi-client group's head.
    fixture.groups[0].volume = Some(volume);
    fixture.groups[0].clients[0].volume_percent = Some(volume);
    let doc = built(fixture);
    let thumb = marked_attribute(&doc, "data-snapcast-slider-thumb", "style")
        .expect("the slider paints its thumb");
    assert!(thumb.contains(left), "{thumb}");
}

/// Contract (Snapcast fidelity pass, checklist 7.2): a muted speaker's mute
/// control offers to unmute that speaker.
#[test]
fn a_muted_speaker_paints_the_unmute_control() {
    let doc = built(frame());
    assert!(presents(
        &doc,
        "[data-snapcast-id=\"desk\"] [aria-label=\"Unmute speaker\"]"
    ));
}

/// Contract (user requirement 2026-12-02: the Play here toggle lives on the
/// Snapcast page): the Ready header paints the toggle, checked from the frame,
/// and a screen that is not Ready paints none.
#[test]
fn the_ready_header_paints_the_play_here_toggle() {
    let ready = built(frame());
    assert!(presents(
        &ready,
        "[data-snapcast-play-here][aria-checked=\"true\"]"
    ));
    let closed = built(super::GuiSnapcastFrame {
        play_here: false,
        ..frame()
    });
    assert!(presents(
        &closed,
        "[data-snapcast-play-here][aria-checked=\"false\"]"
    ));
    let connecting = built(not_ready_frame(
        mbv_core::service_runtime::ServiceState::Connecting,
        "Connecting",
    ));
    assert!(!presents(&connecting, "[data-snapcast-play-here]"));
}

/// Contract (user requirement 2026-12-02: the screen lists Snapclients, not
/// invented groups): a group of one Snapclient paints that client's row alone,
/// with the group's stream choice on it, and no head naming a group after it.
#[test]
fn a_lone_snapclient_paints_no_group_head() {
    let doc = built(frame());
    assert!(!presents(&doc, "[data-snapcast-id=\"office\"]"));
    assert!(presents(
        &doc,
        "[data-snapcast-id=\"desk\"] [data-snapcast-stream=\"radio\"]"
    ));
}
