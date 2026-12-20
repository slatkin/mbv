//! The Output priority card and the Speaker dropdown's device act (change
//! `output-priority` row 8.3, design D8 and D9): a device row's press reaches
//! the local Owner as `ChooseOutputDevice` under the guards its device part
//! has; the card merges the saved ranking with the newest state; and an edit
//! saves the ranking, then asks the Owner to reread it.

use std::sync::mpsc;

use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::{App, make_local_daemon_app_stub_with_cmd_rx_and_compat};
use mbv_config::{OutputPriority, PriorityDevice};
use mbv_ctrl::{
    CTRL_CAP_OUTPUT_DEVICES, CtrlCmd, CtrlCompatibility, OutputDevicesState, OutputSink,
    PairedAudioDevice, PipewireReach,
};
use mbv_ui_model::output_priority::{OutputDeviceId, OutputPriorityCard, OutputPriorityRow};

const FIIO: &str = "alsa_output.usb-fiio";
const BUILT_IN: &str = "alsa_output.pci-built-in";
const WH_ADDRESS: &str = "F4:2B:7D:11:33:6D";

/// The App a test acts on and the command channel its local Owner reads, with
/// an Owner that advertised `output-devices` or not.
fn app_attached_to_owner(output_devices: bool) -> (App, mpsc::Receiver<CtrlCmd>) {
    let mut compatibility = CtrlCompatibility::current();
    compatibility.set(CTRL_CAP_OUTPUT_DEVICES, output_devices);
    let (app, cmd_rx) =
        make_local_daemon_app_stub_with_cmd_rx_and_compat(Vec::new(), compatibility);
    // The construction synchronizes this Client's prefs to the Owner it
    // attaches to; a test sees only what its own act sends.
    while cmd_rx.try_recv().is_ok() {}
    (app, cmd_rx)
}

/// The state the local Owner sends: this machine's two sinks, the built-in one
/// the system default, no choice, and the `WH-1000XM3` headset paired but not
/// present.
fn local_state() -> OutputDevicesState {
    OutputDevicesState {
        sinks: vec![
            sink(FIIO, "FiiO K7", None),
            sink(BUILT_IN, "Built-in Audio", None),
        ],
        default_sink: Some(BUILT_IN.to_string()),
        chosen: None,
        paired_bluetooth: vec![PairedAudioDevice {
            address: WH_ADDRESS.to_string(),
            name: "WH-1000XM3".to_string(),
        }],
        pipewire: PipewireReach::Reachable,
    }
}

/// A state that reaches `PipeWire` and lists no device at all.
fn empty_state() -> OutputDevicesState {
    OutputDevicesState {
        sinks: Vec::new(),
        default_sink: None,
        chosen: None,
        paired_bluetooth: Vec::new(),
        pipewire: PipewireReach::Reachable,
    }
}

/// One present sink of a fixture state.
fn sink(name: &str, description: &str, bluetooth_address: Option<&str>) -> OutputSink {
    OutputSink {
        name: name.to_string(),
        description: description.to_string(),
        bluetooth_address: bluetooth_address.map(str::to_string),
    }
}

/// The `BlueZ` identity of the fixture headset.
fn headset() -> OutputDeviceId {
    OutputDeviceId::Bluetooth(WH_ADDRESS.to_string())
}

/// One expected card row: the device it names, the name to paint, and its
/// present or off status.
fn row(device: OutputDeviceId, name: &str, present: Option<bool>) -> OutputPriorityRow {
    OutputPriorityRow {
        device,
        name: name.to_string(),
        present,
    }
}

/// The expected card.
fn card(ranked: Vec<OutputPriorityRow>, not_ranked: Vec<OutputPriorityRow>) -> OutputPriorityCard {
    OutputPriorityCard { ranked, not_ranked }
}

/// A saved ranking, first preferred.
fn priority(devices: Vec<PriorityDevice>) -> OutputPriority {
    OutputPriority { devices }
}

/// What the local Owner holds when a device row's press comes in.
enum Owner {
    /// It advertised `output-devices` and sent its sinks.
    WithState,
    /// It advertised `output-devices` and sent no state yet.
    NoState,
    /// It did not advertise `output-devices`, so it takes no device command.
    WithoutOutputDevices,
}

impl Owner {
    /// The App this case drives and the command channel its owner reads.
    fn app(self) -> (App, mpsc::Receiver<CtrlCmd>) {
        let (mut app, cmd_rx) = app_attached_to_owner(!matches!(self, Owner::WithoutOutputDevices));
        if matches!(self, Owner::WithState) {
            app.seed_audio_output_snapshot_for_test(local_state());
        }
        (app, cmd_rx)
    }
}

/// What the device row's press puts on the local Owner's command channel.
enum Sent {
    /// Nothing.
    Nothing,
    /// One `ChooseOutputDevice`, carrying the sink name it names.
    Choose(Option<&'static str>),
}

impl Sent {
    /// The sink names the expected commands carry, one per command.
    fn names(self) -> Vec<Option<String>> {
        match self {
            Sent::Nothing => Vec::new(),
            Sent::Choose(name) => vec![name.map(str::to_string)],
        }
    }
}

/// The sink names the local Owner received as choices, one per command. A
/// command of another kind fails the test.
fn choices(cmd_rx: &mpsc::Receiver<CtrlCmd>) -> Vec<Option<String>> {
    cmd_rx
        .try_iter()
        .map(|cmd| match cmd {
            CtrlCmd::ChooseOutputDevice { sink_name } => sink_name,
            other => panic!("not a ChooseOutputDevice: {other:?}"),
        })
        .collect()
}

/// Spec `local-audio-output` "Choosing a device moves mbv's audio streams" and
/// "The device part is disabled when the audio is not local" (design D9): the
/// row press reaches the local Owner, and only while its device part is
/// enabled and a named sink is in the newest state.
#[rstest::rstest]
#[case::a_listed_sink_sends_its_name(Owner::WithState, Some(FIIO), Sent::Choose(Some(FIIO)))]
#[case::the_system_default_sends_no_sink_name(Owner::WithState, None, Sent::Choose(None))]
#[case::a_sink_outside_the_state_sends_nothing(
    Owner::WithState,
    Some("alsa_output.gone"),
    Sent::Nothing
)]
#[case::a_named_sink_needs_a_state(Owner::NoState, Some(FIIO), Sent::Nothing)]
#[case::an_owner_without_the_claim_sends_nothing(
    Owner::WithoutOutputDevices,
    Some(FIIO),
    Sent::Nothing
)]
fn a_device_row_press_reaches_the_local_owner_as_a_choice(
    #[case] owner: Owner,
    #[case] sink_name: Option<&str>,
    #[case] expected: Sent,
) {
    let (mut app, cmd_rx) = owner.app();

    app.choose_audio_output(sink_name.map(str::to_string));

    assert_eq!(choices(&cmd_rx), expected.names());
}

/// The fixture one card case presents: its saved ranking and the state the
/// local Owner sent.
enum Fixture {
    /// A ranking of a Bluetooth device that the state omits.
    RankedAbsent,
    /// An empty ranking over a state with two sinks and a paired, absent
    /// headset.
    UnrankedPresentAndPaired,
    /// A ranking of two devices, with no state from the local Owner.
    NoState,
}

impl Fixture {
    /// The App this case reads the card from.
    fn app(self) -> App {
        let (mut app, _cmd_rx) = app_attached_to_owner(!matches!(self, Fixture::NoState));
        match self {
            Fixture::RankedAbsent => {
                app.seed_output_priority_for_test(priority(vec![PriorityDevice::Bluetooth {
                    address: WH_ADDRESS.to_string(),
                    label: "Sonys".to_string(),
                }]));
                app.seed_audio_output_snapshot_for_test(empty_state());
            }
            Fixture::UnrankedPresentAndPaired => {
                app.seed_audio_output_snapshot_for_test(local_state());
            }
            Fixture::NoState => {
                app.seed_output_priority_for_test(priority(vec![
                    PriorityDevice::Bluetooth {
                        address: WH_ADDRESS.to_string(),
                        label: "Sonys".to_string(),
                    },
                    PriorityDevice::Sink {
                        name: FIIO.to_string(),
                        label: "FiiO K7".to_string(),
                    },
                ]));
            }
        }
        app
    }
}

/// Design D8: the card merges the saved ranking with the newest state from the
/// local Owner. A ranked row follows its saved order and names its device by
/// identity; a ranked device the state omits shows off under its saved label;
/// a present unranked sink and a paired absent device show as not ranked; and
/// with no state the ranked rows carry no present or off status.
#[rstest::rstest]
#[case::a_ranked_absent_device_shows_off_with_its_saved_label(
    Fixture::RankedAbsent,
    card(vec![row(headset(), "Sonys", Some(false))], Vec::new())
)]
#[case::a_present_unranked_sink_and_a_paired_absent_device_show_as_not_ranked(
    Fixture::UnrankedPresentAndPaired,
    card(
        Vec::new(),
        vec![
            row(OutputDeviceId::Sink(FIIO.to_string()), "FiiO K7", Some(true)),
            row(OutputDeviceId::Sink(BUILT_IN.to_string()), "Built-in Audio", Some(true)),
            row(headset(), "WH-1000XM3", Some(false)),
        ],
    )
)]
#[case::no_state_shows_ranked_rows_without_status(
    Fixture::NoState,
    card(
        vec![
            row(headset(), "Sonys", None),
            row(OutputDeviceId::Sink(FIIO.to_string()), "FiiO K7", None),
        ],
        Vec::new(),
    )
)]
fn the_card_merges_the_saved_ranking_with_the_newest_state(
    #[case] fixture: Fixture,
    #[case] expected: OutputPriorityCard,
) {
    let app = fixture.app();

    assert_eq!(app.output_priority_card(), expected);
}

/// Design D8: an edit saves the ranking, then asks the local Owner to reread
/// it, because the Owner applies what the file holds. The saved label of a
/// device that is no present sink is its `BlueZ` paired name.
#[test]
fn an_edit_saves_the_ranking_and_asks_the_local_owner_to_reread_it() {
    let _guard = TestStateDirGuard::new();
    let (mut app, cmd_rx) = app_attached_to_owner(true);
    app.seed_audio_output_snapshot_for_test(OutputDevicesState {
        paired_bluetooth: vec![PairedAudioDevice {
            address: WH_ADDRESS.to_string(),
            name: "WH-1000XM3".to_string(),
        }],
        ..empty_state()
    });

    app.rank_output_device(&headset(), 0);

    assert!(matches!(
        cmd_rx.try_recv(),
        Ok(CtrlCmd::ApplyOutputPriority)
    ));
    assert!(matches!(cmd_rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
    assert_eq!(
        mbv_config::load_config().unwrap().output_priority,
        priority(vec![PriorityDevice::Bluetooth {
            address: WH_ADDRESS.to_string(),
            label: "WH-1000XM3".to_string(),
        }])
    );
}
