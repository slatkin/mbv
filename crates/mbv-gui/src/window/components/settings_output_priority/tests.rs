//! The Output priority card's drop contract (`output-priority` design D8; the
//! spec's *The card ranks, reorders, and removes devices by pointer and key*):
//! the act a release in the ranked group sends, and the ranking the core holds
//! after it.

use mbv_client_core::config::TestStateDirGuard;
use mbv_config::{OutputPriority, PriorityDevice};
use mbv_ctrl::{OutputDevicesState, OutputSink, PipewireReach};
use mbv_ui_model::output_priority::OutputDeviceId;

use super::drop;
use super::rows::{card_rows, row_key};
use crate::bridge::intent::GuiRowAnchor;
use crate::bridge::settings::neutral;
use crate::gui_core::{GuiCore, GuiSettingsSection};

/// The ranked sink: the row a release lands above.
const FIIO: &str = "alsa_output.fiio_k7";

/// The present sink that no saved entry ranks: the row the user drags.
const HEADSET: &str = "alsa_output.usb-headset";

/// Contract (task 9.3, the spec's *Ranking a device by drag*): a release above
/// the first ranked row sends the rank act for the pressed device, and the core
/// then ranks that device first and the row it was dropped above second.
#[test]
fn a_drop_above_the_first_ranked_row_ranks_the_device_first() {
    let _guard = TestStateDirGuard::new();
    let mut core = GuiCore::new(mbv_client_core::make_app_stub());
    core.app_mut()
        .seed_output_priority_for_test(OutputPriority {
            devices: vec![PriorityDevice::Sink {
                name: FIIO.to_owned(),
                label: "FiiO K7".to_owned(),
            }],
        });
    core.app_mut()
        .seed_audio_output_snapshot_for_test(present_sinks());
    core.open_gui_settings_at(GuiSettingsSection::Playback);

    let headset = OutputDeviceId::Sink(HEADSET.to_owned());
    let fiio = OutputDeviceId::Sink(FIIO.to_owned());
    let rows = card_rows(&core.app().output_priority_card());
    let act = drop::act(
        &rows,
        &row_key(&headset),
        &GuiRowAnchor::Before(row_key(&fiio)),
    )
    .expect("a release above the first ranked row ranks the device");
    core.apply_gui_settings_command(neutral(act).expect("the act names a known intent"));

    let ranked: Vec<OutputDeviceId> = core
        .app()
        .output_priority_card()
        .ranked
        .into_iter()
        .map(|row| row.device)
        .collect();
    assert_eq!(
        ranked,
        vec![headset, fiio],
        "the dropped device is first and the row it was dropped above is second"
    );
}

/// The local Owner's state the card reads: the headset present, and no paired
/// Bluetooth device.
fn present_sinks() -> OutputDevicesState {
    OutputDevicesState {
        sinks: vec![OutputSink {
            name: HEADSET.to_owned(),
            description: "Headset".to_owned(),
            bluetooth_address: None,
        }],
        default_sink: None,
        chosen: None,
        paired_bluetooth: Vec::new(),
        pipewire: PipewireReach::Reachable,
    }
}
