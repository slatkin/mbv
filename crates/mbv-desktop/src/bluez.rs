//! The `BlueZ` side of the output picker (design D4): which paired Bluetooth
//! devices can play audio.
//!
//! The filter and the property state it reads are pure and take plain values.
//! The bus side, the watcher thread in [`watch`], is compiled out of test
//! builds, so no test opens a D-Bus connection.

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

/// The newest known `org.bluez.Device1` properties of one device object path.
///
/// The watcher keeps one per path and merges every `PropertiesChanged` delta
/// onto it, so a change that carries only `UUIDs` keeps the `Paired` flag and
/// the identity it does not repeat.
#[derive(Debug, Default)]
struct DeviceState {
    address: Option<String>,
    alias: Option<String>,
    paired: bool,
    uuids: Vec<String>,
}

/// The watched properties one `PropertiesChanged` signal carries.
///
/// `None` means the signal did not mention the property, so the stored value
/// stays as it is.
#[derive(Debug, Default)]
struct DeviceDelta {
    address: Option<String>,
    alias: Option<String>,
    paired: Option<bool>,
    uuids: Option<Vec<String>>,
}

impl DeviceState {
    /// Replaces the stored value of every property the delta carries.
    fn merge(&mut self, delta: DeviceDelta) {
        if let Some(address) = delta.address {
            self.address = Some(address);
        }
        if let Some(alias) = delta.alias {
            self.alias = Some(alias);
        }
        if let Some(paired) = delta.paired {
            self.paired = paired;
        }
        if let Some(uuids) = delta.uuids {
            self.uuids = uuids;
        }
    }

    /// The filter input, once the identity properties are known.
    fn props(&self) -> Option<DeviceProps> {
        Some(DeviceProps {
            address: self.address.clone()?,
            alias: self.alias.clone()?,
            paired: self.paired,
            uuids: self.uuids.clone(),
        })
    }
}

#[cfg(not(test))]
pub mod watch;

#[cfg(test)]
mod tests;
