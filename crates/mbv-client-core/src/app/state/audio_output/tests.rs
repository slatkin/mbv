use super::AudioOutputAvailability;
use crate::app::App;
use crate::app::tests::{make_app_stub, make_remote_app_stub};
use mbv_audio_output::{AudioOutputSnapshot, OutputDevice};

const FIIO: &str = "alsa_output.usb-fiio";
const BUILT_IN: &str = "alsa_output.pci-built-in";

/// The playback-target shape one case presents, so the table reads as the
/// states design D7 of `local-audio-output` names.
#[derive(Clone, Copy)]
enum Target {
    /// Local playback with a chosen sink held by the worker.
    LocalWithChoice,
    /// Local playback with no choice: mbv's streams follow the system default.
    LocalDefaultSink,
    /// The Owner's output is a Cast receiver.
    Cast,
    /// This Client controls another machine's Player owner.
    RemotePlayerOwner,
    /// Local playback with `PipeWire` latched unreachable.
    LocalUnreachable,
}

fn app_for(target: Target) -> App {
    match target {
        Target::LocalWithChoice => app_with_snapshot(Some(FIIO)),
        Target::LocalDefaultSink => app_with_snapshot(None),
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
            let mut app = app_with_snapshot(Some(FIIO));
            app.audio_output_failed = true;
            app
        }
    }
}

fn app_with_snapshot(chosen: Option<&str>) -> App {
    let mut app = make_app_stub();
    app.audio_output_snapshot = Some(snapshot(chosen));
    app
}

/// The worker's snapshot: the `FiiO` sink and the built-in one, the built-in
/// one the system default, and `chosen` the sink mbv's streams are placed on.
fn snapshot(chosen: Option<&str>) -> AudioOutputSnapshot {
    AudioOutputSnapshot {
        sinks: vec![sink(FIIO, "FiiO K7"), sink(BUILT_IN, "Built-in Audio")],
        default_sink: Some(BUILT_IN.to_string()),
        chosen: chosen.map(str::to_string),
        local_streams: 1,
    }
}

fn sink(name: &str, description: &str) -> OutputDevice {
    OutputDevice {
        name: name.to_string(),
        description: description.to_string(),
    }
}

/// The Speaker control's availability over the playback target and the worker
/// snapshot (design D7 of `local-audio-output`; spec `local-audio-output`
/// "The device part is disabled when the audio is not local" and "An
/// unreachable `PipeWire` disables the device part").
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
fn the_availability_follows_the_playback_target_and_the_worker(
    #[case] target: Target,
    #[case] expected: AudioOutputAvailability,
) {
    let app = app_for(target);

    assert_eq!(app.audio_output_availability(), expected);
}
