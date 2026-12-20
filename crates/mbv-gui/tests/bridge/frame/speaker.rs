//! The Speaker dropdown's frame part and the playback-target chooser's local
//! row (task 4.2 of `local-audio-output`, design D8 and D9).
//!
//! The rows are the core's live list, so every test that adds or removes a sink
//! builds the frame again from the same open dropdown and reads what the window
//! would paint next.

use mbv_client_core::{
    App, AudioOutputAvailability, stub_app_for_gui_client, stub_app_with_playing_queue,
    stub_app_with_queue,
};
use mbv_ctrl::{
    ChoiceSource, OutputChoice, OutputConnection, OutputDevicesState, OutputSink, OutputState,
    PipewireReach,
};
use mbv_gui::bridge::frame::overlay::GuiOverlayFrame;
use mbv_gui::bridge::frame::playback::GuiTargetKey;
use mbv_gui::bridge::frame::speaker::{GuiSpeaker, GuiSpeakerRow, GuiSpeakerRowKind};
use mbv_gui::gui_core::GuiCore;
use mbv_ui_msg::Key;
use rstest::rstest;

use super::frame_after_keys;

const FIIO: &str = "alsa_output.usb-fiio";
const BUILT_IN: &str = "alsa_output.pci-built-in";
const HEADSET: &str = "bluez_output.headset";

/// This machine's two sinks, the built-in card the system default, and mbv's
/// own device choice when the Output priority or the user made one.
fn snapshot(chosen: Option<(&str, ChoiceSource)>) -> OutputDevicesState {
    OutputDevicesState {
        sinks: vec![sink(FIIO, "FiiO K7"), sink(BUILT_IN, "Built-in Audio")],
        default_sink: Some(BUILT_IN.to_string()),
        chosen: chosen.map(|(name, source)| OutputChoice {
            sink_name: name.to_string(),
            source,
        }),
        paired_bluetooth: Vec::new(),
        pipewire: PipewireReach::Reachable,
    }
}

/// The same machine while the Owner reaches no `PipeWire`.
fn unreachable_snapshot(chosen: Option<(&str, ChoiceSource)>) -> OutputDevicesState {
    OutputDevicesState {
        pipewire: PipewireReach::Unreachable,
        ..snapshot(chosen)
    }
}

fn sink(name: &str, description: &str) -> OutputSink {
    OutputSink {
        name: name.to_string(),
        description: description.to_string(),
        bluetooth_address: None,
    }
}

/// The same machine after a Bluetooth headset connected: the sink `PipeWire`
/// added while the dropdown was open.
fn snapshot_with_headset(chosen: Option<(&str, ChoiceSource)>) -> OutputDevicesState {
    let mut snapshot = snapshot(chosen);
    snapshot.sinks.push(sink(HEADSET, "WH-1000XM5"));
    snapshot
}

/// The three situations the device part reports (design D7 of
/// `local-audio-output`), each seeded on an `App` whose snapshot holds the two
/// sinks.
#[derive(Clone, Copy)]
enum Output {
    /// mbv's audio plays locally, through the chosen sink of this machine.
    Local,
    /// mbv's audio plays on the Cast receiver "Living Room".
    Cast,
    /// This machine has no reachable `PipeWire`, latched for the session.
    Unavailable,
}

impl Output {
    /// Seed `app` with this situation: a local Owner that advertises
    /// `output-devices` and holds the two sinks.
    fn seed(self, app: &mut App) {
        let mut compat = mbv_ctrl::CtrlCompatibility::current();
        compat.set(mbv_ctrl::CTRL_CAP_OUTPUT_DEVICES, true);
        let _commands = app.set_player_with_compatibility_for_test(compat);
        app.seed_audio_output_snapshot_for_test(snapshot(Some((FIIO, ChoiceSource::User))));
        match self {
            Self::Local => {}
            Self::Cast => app.seed_playback_output_for_test(Some(OutputState::Cast {
                receiver_id: "receiver-1".to_string(),
                name: "Living Room".to_string(),
                connection: OutputConnection::Connected,
            })),
            Self::Unavailable => app.seed_audio_output_snapshot_for_test(unreachable_snapshot(
                Some((FIIO, ChoiceSource::User)),
            )),
        }
    }
}

/// The Speaker dropdown's frame part for one frame of `core`, or `None` while
/// the dropdown is closed: the same value the overlay section carries.
fn speaker_frame(core: &GuiCore) -> Option<GuiSpeaker> {
    let playback = core.app().queue_playback_projection();
    core.gui_overlay_projection(&playback).map(|projection| {
        match GuiOverlayFrame::from(&projection) {
            GuiOverlayFrame::SpeakerDropdown(speaker) => speaker,
            other => panic!("the open overlay is not the Speaker dropdown: {other:?}"),
        }
    })
}

/// Open the dropdown and read the frame it paints.
fn open_speaker(core: &mut GuiCore) -> GuiSpeaker {
    core.toggle_gui_speaker_dropdown();
    speaker_frame(core).expect("the dropdown is open")
}

/// The rows' kinds, in paint order.
fn kinds(speaker: &GuiSpeaker) -> Vec<&GuiSpeakerRowKind> {
    speaker.rows.iter().map(|row| &row.row).collect()
}

/// The row's index of the device sink `name` names.
fn device_index(speaker: &GuiSpeaker, name: &str) -> usize {
    speaker
        .rows
        .iter()
        .position(|row| row.row == GuiSpeakerRowKind::Device(name.to_string()))
        .unwrap_or_else(|| panic!("the dropdown lists no row for {name}"))
}

/// The one checked row's index, if any row is checked.
fn checked_index(speaker: &GuiSpeaker) -> Option<usize> {
    speaker.rows.iter().position(|row| row.marks.checked)
}

/// Spec "The dropdown lists the output devices of this machine": the rows are
/// the volume row, the mute row, "System default", then each live sink, and a
/// sink `PipeWire` adds reaches the open dropdown without a reopen.
#[test]
fn the_rows_follow_the_live_snapshot_without_a_reopen() {
    let mut app = stub_app_with_queue(1);
    app.seed_audio_output_snapshot_for_test(snapshot(None));
    let mut core = GuiCore::new(app);

    let speaker = open_speaker(&mut core);
    assert_eq!(
        kinds(&speaker),
        [
            &GuiSpeakerRowKind::Volume,
            &GuiSpeakerRowKind::Mute,
            &GuiSpeakerRowKind::SystemDefault,
            &GuiSpeakerRowKind::Device(FIIO.to_string()),
            &GuiSpeakerRowKind::Device(BUILT_IN.to_string()),
        ]
    );

    core.app_mut()
        .seed_audio_output_snapshot_for_test(snapshot_with_headset(None));

    let speaker = speaker_frame(&core).expect("the dropdown stayed open");
    assert_eq!(
        speaker.rows.len(),
        6,
        "the headset's row joined the open dropdown"
    );
    assert_eq!(device_index(&speaker, HEADSET), 5, "the last live sink");
    assert_eq!(
        speaker.rows[5].label.as_deref(),
        Some("WH-1000XM5"),
        "the row paints the sink's description"
    );
}

/// Specs "The dropdown lists the output devices of this machine" and "The
/// dropdown marks a device the Output priority chose": the checked row is the
/// device mbv's audio streams use — "System default" while mbv made no choice,
/// else the chosen sink — and the automatic mark rides the checked device row
/// only while the Output priority, not the user, chose it (design D9).
#[rstest]
#[case(None, 2)]
#[case(Some((FIIO, ChoiceSource::User)), 3)]
#[case(Some((FIIO, ChoiceSource::Priority)), 3)]
fn the_checked_row_is_the_device_mbv_uses(
    #[case] chosen: Option<(&str, ChoiceSource)>,
    #[case] checked: usize,
) {
    let mut app = stub_app_with_queue(1);
    app.seed_audio_output_snapshot_for_test(snapshot(chosen));
    let mut core = GuiCore::new(app);

    let speaker = open_speaker(&mut core);

    assert_eq!(checked_index(&speaker), Some(checked));
    let marked: Vec<usize> = speaker
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.marks.auto)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(
        marked,
        match chosen {
            Some((_, ChoiceSource::Priority)) => vec![checked],
            Some((_, ChoiceSource::User)) | None => Vec::new(),
        },
        "the Output priority's mark rides the checked device row only"
    );
}

/// Spec "The dropdown lists the output devices of this machine": the system
/// default sink carries its own mark beside the checked mark, and each device
/// row paints the sink's description.
#[test]
fn the_default_sink_row_carries_the_default_mark_and_its_description() {
    let mut app = stub_app_with_queue(1);
    app.seed_audio_output_snapshot_for_test(snapshot(Some((FIIO, ChoiceSource::User))));
    let mut core = GuiCore::new(app);

    let speaker = open_speaker(&mut core);
    let built_in: &GuiSpeakerRow = &speaker.rows[device_index(&speaker, BUILT_IN)];

    assert!(
        built_in.marks.system_default,
        "the system default sink's mark"
    );
    assert!(
        !built_in.marks.checked,
        "mbv chose the FiiO, not the built-in"
    );
    assert_eq!(built_in.label.as_deref(), Some("Built-in Audio"));
    // The rows whose label the window owns paint none.
    assert!(
        speaker.rows[0].label.is_none() && speaker.rows[1].label.is_none(),
        "the volume and mute rows carry no description"
    );
}

/// Specs "The device part is disabled when the audio is not local" and "An
/// unreachable `PipeWire` disables the device part": the device rows paint in
/// every availability — the window shows this machine's devices and takes no
/// press on them — and the availability decides which rows are disabled and
/// what the frame reports instead.
#[rstest]
#[case(Output::Local, false)]
#[case(Output::Cast, true)]
#[case(Output::Unavailable, true)]
fn the_availability_decides_which_device_rows_take_a_press(
    #[case] output: Output,
    #[case] disabled: bool,
) {
    let mut app = stub_app_with_queue(1);
    output.seed(&mut app);
    let mut core = GuiCore::new(app);

    let speaker = open_speaker(&mut core);

    assert_eq!(speaker.rows.len(), 5, "the device rows paint in every form");
    assert!(!speaker.rows[0].disabled, "the volume row always acts");
    assert!(!speaker.rows[1].disabled, "the mute row always acts");
    for row in &speaker.rows[2..] {
        assert_eq!(
            row.disabled, disabled,
            "the row {:?} takes a press only while the audio is local",
            row.row
        );
    }
    match (output, &speaker.availability) {
        (Output::Local, AudioOutputAvailability::Local { current_device }) => {
            assert_eq!(
                current_device.as_deref(),
                Some("FiiO K7"),
                "the availability names the chosen device's description"
            );
        }
        (Output::Cast, AudioOutputAvailability::Remote { where_label }) => {
            assert_eq!(where_label, "Living Room");
        }
        (Output::Unavailable, AudioOutputAvailability::Unavailable) => {}
        (_, other) => panic!("the availability is not the seeded one: {other:?}"),
    }
}

/// Spec "The device part is disabled when the audio is not local": the cursor
/// opens on the volume row while the device rows take no press, so a key
/// reaches only a row that acts.
#[test]
fn the_cursor_opens_on_the_volume_row_while_the_device_part_is_disabled() {
    let mut app = stub_app_with_queue(1);
    Output::Cast.seed(&mut app);
    let mut core = GuiCore::new(app);

    let speaker = open_speaker(&mut core);

    assert_eq!(speaker.cursor, 0, "the volume row takes the cursor");
}

/// Spec "The dropdown controls the player volume and mute": the frame carries
/// the shown Player owner's volume, its reported maximum, and its mute state,
/// which are the values the volume and mute keys change.
#[test]
fn the_frame_carries_the_played_volume_and_its_maximum() {
    let mut app = stub_app_with_playing_queue(1);
    app.seed_audio_output_snapshot_for_test(snapshot(None));
    app.seed_played_volume_for_test(40);
    let mut core = GuiCore::new(app);

    let speaker = open_speaker(&mut core);

    assert_eq!(speaker.volume, 40);
    assert_eq!(speaker.volume_max, 100, "the shown owner's maximum");
    assert!(!speaker.muted);
}

/// Spec "The dropdown controls the player volume and mute": a muted owner
/// still paints the level it reports, and the mute row carries the mute (review
/// finding, PR 1097: the volume row read 0 while muted, so a drag changed
/// nothing the user could see).
#[test]
fn a_muted_owner_still_paints_its_level() {
    let mut app = stub_app_with_playing_queue(1);
    app.seed_audio_output_snapshot_for_test(snapshot(None));
    app.seed_played_volume_for_test(40);
    app.seed_played_mute_for_test(true);
    let mut core = GuiCore::new(app);

    let speaker = open_speaker(&mut core);

    assert_eq!(speaker.volume, 40, "the level the owner reports");
    assert!(speaker.muted, "the mute row carries the mute");
}

/// Spec "The dropdown controls the player volume and mute": the range end stops
/// at 255, the largest volume `SetVolume` can carry, so a drag never names a
/// value the intent cannot send.
#[test]
fn the_volume_range_ends_at_the_u8_clamp() {
    let mut app = stub_app_with_playing_queue(1);
    app.seed_audio_output_snapshot_for_test(snapshot(None));
    app.seed_played_volume_max_for_test(300);
    let mut core = GuiCore::new(app);

    let speaker = open_speaker(&mut core);

    assert_eq!(speaker.volume_max, 255, "the clamp, not the owner's 300");
}

/// Spec "The playback-target chooser shows the local output device": the local
/// row's subtitle names the device mbv's audio plays through while the audio is
/// local, and no row carries one otherwise. The chooser is opened by its `r`
/// chord, so the test reads the rows the window paints.
#[rstest]
#[case(Output::Local, Some("FiiO K7"))]
#[case(Output::Cast, None)]
#[case(Output::Unavailable, None)]
fn the_chooser_local_row_subtitle_names_the_device_only_while_local(
    #[case] output: Output,
    #[case] expected: Option<&str>,
) {
    let mut app = stub_app_for_gui_client(1).0;
    output.seed(&mut app);

    let frame = frame_after_keys(&mut app, &[Key::Char('r')]);
    let Some(GuiOverlayFrame::TargetChooser { choices, .. }) = frame.overlay() else {
        panic!("the `r` chord opened no target chooser");
    };
    let local = choices
        .iter()
        .find(|choice| matches!(choice.key, GuiTargetKey::Local))
        .expect("the chooser lists the local output");

    assert_eq!(local.subtitle.as_deref(), expected);
}
