//! Tests for the `BlueZ` filter and the property merge that feeds it.
//!
//! Nothing here touches D-Bus: both take plain values, so no test opens the
//! system bus.

use rstest::rstest;

use super::{DeviceDelta, DeviceProps, DeviceState, PairedAudioDevice, paired_audio_device};

const ADDRESS: &str = "38:18:4C:06:A8:BD";
const ALIAS: &str = "WH-1000XM3";
const A2DP_SINK: &str = "0000110b-0000-1000-8000-00805f9b34fb";
const LE_AUDIO_ASCS: &str = "0000184E-0000-1000-8000-00805F9B34FB";
const HANDSFREE: &str = "0000111e-0000-1000-8000-00805f9b34fb";

// The A2DP Sink case carries no `Class` property at all, as the headset in use
// reports none: the property map holds only `Address`, `Alias`, `Paired`, and
// `UUIDs`. The LE Audio case prints its UUID in upper case, because no contract
// fixes the case `BlueZ` uses.
#[rstest]
#[case::a2dp_sink_without_class(true, &[A2DP_SINK], Some(ALIAS))]
#[case::le_audio_only(true, &[LE_AUDIO_ASCS], Some(ALIAS))]
#[case::handsfree_only(true, &[HANDSFREE], None)]
#[case::unpaired_with_a2dp_sink(false, &[A2DP_SINK], None)]
fn keeps_only_paired_audio_profiles(
    #[case] paired: bool,
    #[case] uuids: &[&str],
    #[case] kept: Option<&str>,
) {
    let props = DeviceProps {
        address: ADDRESS.to_owned(),
        alias: ALIAS.to_owned(),
        paired,
        uuids: uuids.iter().map(|uuid| (*uuid).to_owned()).collect(),
    };
    let expected = kept.map(|name| PairedAudioDevice {
        address: ADDRESS.to_owned(),
        name: name.to_owned(),
    });

    assert_eq!(paired_audio_device(&props), expected);
}

// `PropertiesChanged` after a profile change carries `UUIDs` alone. The merge
// must keep `Address`, `Alias`, and `Paired`, or the device looks unpaired and
// the picker loses it.
#[test]
fn merging_a_uuids_only_change_keeps_the_paired_device() {
    let mut state = DeviceState::default();
    state.merge(DeviceDelta {
        address: Some(ADDRESS.to_owned()),
        alias: Some(ALIAS.to_owned()),
        paired: Some(true),
        uuids: Some(vec![HANDSFREE.to_owned()]),
    });

    state.merge(DeviceDelta {
        uuids: Some(vec![A2DP_SINK.to_owned()]),
        ..DeviceDelta::default()
    });

    assert_eq!(
        state.props().and_then(|props| paired_audio_device(&props)),
        Some(PairedAudioDevice {
            address: ADDRESS.to_owned(),
            name: ALIAS.to_owned(),
        })
    );
}
