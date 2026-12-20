//! The `BlueZ` side of the output picker (design D4): which paired Bluetooth
//! devices can play audio.
//!
//! The filter is pure and takes plain values, so a test build never opens a
//! D-Bus connection.

/// A paired Bluetooth device whose profiles include an audio sink.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairedAudioDevice {
    /// The `BlueZ` `Address`, for example `38:18:4C:06:A8:BD`.
    pub address: String,
    /// The `BlueZ` `Alias`.
    pub name: String,
}

/// The `org.bluez.Device1` properties the filter reads.
///
/// Plain values, not zbus types: the filter is unit-tested without a bus.
#[derive(Clone, Debug)]
pub struct DeviceProps {
    /// `Address`.
    pub address: String,
    /// `Alias`.
    pub alias: String,
    /// `Paired`.
    pub paired: bool,
    /// `UUIDs`.
    pub uuids: Vec<String>,
}

/// The A2DP Sink profile: the device can receive audio.
const A2DP_SINK_UUID: &str = "0000110b-0000-1000-8000-00805f9b34fb";

/// The LE Audio Audio Stream Control Service: the device can receive audio.
const LE_AUDIO_ASCS_UUID: &str = "0000184e-0000-1000-8000-00805f9b34fb";

/// The paired audio device these properties describe, if there is one.
///
/// A device is kept when it is paired and its `UUIDs` hold the A2DP Sink or the
/// LE Audio ASCS UUID, compared case-insensitively because no contract fixes the
/// case `BlueZ` prints. `Class` and `Icon` are never read: a device in use does not
/// report them.
#[must_use]
pub fn paired_audio_device(props: &DeviceProps) -> Option<PairedAudioDevice> {
    if !props.paired || !holds_audio_profile(&props.uuids) {
        return None;
    }
    Some(PairedAudioDevice {
        address: props.address.clone(),
        name: props.alias.clone(),
    })
}

/// Whether any of the device's `UUIDs` is an audio sink profile.
fn holds_audio_profile(uuids: &[String]) -> bool {
    uuids.iter().any(|uuid| {
        uuid.eq_ignore_ascii_case(A2DP_SINK_UUID) || uuid.eq_ignore_ascii_case(LE_AUDIO_ASCS_UUID)
    })
}

#[cfg(test)]
mod tests;
