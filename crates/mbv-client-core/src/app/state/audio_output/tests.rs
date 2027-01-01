use super::AudioOutputAvailability;
use crate::app::App;
use crate::app::dispatch::session::switch::RemoteExit;
use crate::app::state::link_events::LinkEvents;
use crate::app::tests::route_state::stub_endpoint;
use crate::app::tests::{
    make_app_stub, make_local_daemon_app_stub_with_cmd_rx_and_compat, make_remote_app_stub,
    make_session,
};
use mbv_ctrl::{ChoiceSource, OutputChoice, OutputDevicesState, OutputSink, PipewireReach};

const FIIO: &str = "alsa_output.usb-fiio";
const BUILT_IN: &str = "alsa_output.pci-built-in";

/// The playback-target shape one case presents, so the table reads as the
/// states design D7 of `local-audio-output` and design D9 of `output-priority`
/// name.
#[derive(Clone, Copy)]
enum Target {
    /// Local playback with a chosen sink the local Owner reports.
    LocalWithChoice,
    /// Local playback with no choice: mbv's streams follow the system default.
    LocalDefaultSink,
    /// The Owner's output is a Cast receiver.
    Cast,
    /// This Client controls another machine's Player owner.
    RemotePlayerOwner,
    /// Local playback with this machine's `PipeWire` latched unreachable.
    LocalUnreachable,
    /// Local playback with a local Owner that did not advertise
    /// `output-devices`, so it sends no state and takes no device command.
    LocalWithoutOutputDevices,
}

fn app_for(target: Target) -> App {
    match target {
        Target::LocalWithChoice => {
            app_with_state(Some(state(Some(FIIO), PipewireReach::Reachable)))
        }
        Target::LocalDefaultSink => app_with_state(Some(state(None, PipewireReach::Reachable))),
        Target::Cast => {
            let mut app = make_app_stub();
            app.playback_output = Some(mbv_ctrl::OutputState::Cast {
                receiver_id: "receiver-9".to_string(),
                name: "Living Room".to_string(),
                connection: mbv_ctrl::OutputConnection::Connected,
            });
            app
        }
        Target::RemotePlayerOwner => {
            let mut app = make_remote_app_stub(Vec::new(), Vec::new());
            app.seed_direct_remote_for_test(
                mbv_remote_player::DaemonEndpoint::Tcp(
                    "127.0.0.1:30"
                        .parse()
                        .expect("the fixture endpoint is a valid socket address"),
                ),
                "session-1".to_string(),
                "Den mbv".to_string(),
            );
            app
        }
        Target::LocalUnreachable => {
            app_with_state(Some(state(Some(FIIO), PipewireReach::Unreachable)))
        }
        Target::LocalWithoutOutputDevices => app_without_output_devices(),
    }
}

/// An App whose local Owner advertised `output-devices` (design D6) and sent
/// `state`.
fn app_with_state(state: Option<OutputDevicesState>) -> App {
    let mut compat = mbv_ctrl::CtrlCompatibility::current();
    compat.set(mbv_ctrl::CTRL_CAP_OUTPUT_DEVICES, true);
    let (mut app, _cmd_rx) = make_local_daemon_app_stub_with_cmd_rx_and_compat(Vec::new(), compat);
    app.audio_output_state = state;
    app
}

/// An App attached to a local Owner that did not advertise `output-devices`,
/// so it sends no state and takes no device command (design D9).
fn app_without_output_devices() -> App {
    let (app, _cmd_rx) = make_local_daemon_app_stub_with_cmd_rx_and_compat(
        Vec::new(),
        mbv_ctrl::CtrlCompatibility::current(),
    );
    app
}

/// The local Owner's state: the `FiiO` sink and the built-in one, the built-in
/// one the system default, and `chosen` the sink mbv's streams are placed on.
fn state(chosen: Option<&str>, pipewire: PipewireReach) -> OutputDevicesState {
    OutputDevicesState {
        sinks: vec![sink(FIIO, "FiiO K7"), sink(BUILT_IN, "Built-in Audio")],
        default_sink: Some(BUILT_IN.to_string()),
        chosen: chosen.map(|name| OutputChoice {
            sink_name: name.to_string(),
            source: ChoiceSource::User,
        }),
        paired_bluetooth: Vec::new(),
        pipewire,
    }
}

fn sink(name: &str, description: &str) -> OutputSink {
    OutputSink {
        name: name.to_string(),
        description: description.to_string(),
        bluetooth_address: None,
    }
}

/// The Speaker control's availability over the playback target and the local
/// Owner's state (design D7 of `local-audio-output`, design D9 of
/// `output-priority`; spec `local-audio-output` "The device part is disabled
/// when the audio is not local" and "An unreachable `PipeWire` disables the
/// device part").
#[rstest::rstest]
#[case::a_chosen_sink_names_its_description(
    Target::LocalWithChoice,
    AudioOutputAvailability::Local {
        current_device: Some("FiiO K7".to_string()),
    }
)]
#[case::no_choice_names_the_system_default_sink(
    Target::LocalDefaultSink,
    AudioOutputAvailability::Local {
        current_device: Some("Built-in Audio".to_string()),
    }
)]
#[case::a_cast_receiver_names_where_the_audio_plays(
    Target::Cast,
    AudioOutputAvailability::Remote {
        where_label: "Living Room".to_string(),
    }
)]
#[case::a_remote_player_owner_names_where_the_audio_plays(
    Target::RemotePlayerOwner,
    AudioOutputAvailability::Remote {
        where_label: "Den mbv".to_string(),
    }
)]
#[case::an_unreachable_pipewire_is_unavailable(
    Target::LocalUnreachable,
    AudioOutputAvailability::Unavailable
)]
#[case::an_owner_without_the_output_devices_claim_is_unavailable(
    Target::LocalWithoutOutputDevices,
    AudioOutputAvailability::Unavailable
)]
fn the_availability_follows_the_playback_target_and_the_local_owner_state(
    #[case] target: Target,
    #[case] expected: AudioOutputAvailability,
) {
    let app = app_for(target);

    assert_eq!(app.audio_output_availability(), expected);
}

/// Design D8 of `output-priority`: the local Owner sends its state only on
/// change, and it is the suspended home link while a peer holds the active one,
/// so a state that arrives there is kept and shows when the Client returns to
/// local.
#[test]
fn a_state_from_the_home_link_shows_after_the_client_returns_to_local() {
    let mut app = app_with_state(None);
    let (remote, remote_rx) = mbv_remote_player::RemotePlayer::stub(Vec::new(), 0);
    app.switch_to_direct_remote(
        &make_session("peer-host", "mbv"),
        remote,
        LinkEvents::new(remote_rx),
        &stub_endpoint(),
    );
    assert!(app.suspended_local.is_some(), "the local link stays held");
    let home_tx = app
        .link_senders_for_test()
        .1
        .expect("a suspended home link");
    let newest = state(Some(FIIO), PipewireReach::Reachable);
    home_tx
        .send(mbv_ctrl::player::PlayerEvent::OutputDevices(newest.clone()))
        .expect("the home link drain is live");

    app.drain_home_event();
    app.restore_local_mode("Local playback restored", RemoteExit::Left);

    assert_eq!(app.audio_output_snapshot(), Some(&newest));
}
