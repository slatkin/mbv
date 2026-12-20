//! Output-device wire shapes carried by `CtrlEvent::OutputDevices` and sent
//! back by `CtrlCmd::ChooseOutputDevice` and `CtrlCmd::ApplyOutputPriority`
//! (design D6).
//!
//! These are ctrl's own types: they name no `mbv-audio-output`, `mbv-desktop`,
//! or `pipewire` type, so a Client decodes the Owner's state without linking
//! any of them.

use serde::{Deserialize, Serialize};

/// The Owner's output-device state: the sinks it holds, the system default,
/// the chosen sink and who chose it, the paired Bluetooth devices, and whether
/// `PipeWire` is reachable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct OutputDevicesState {
    /// The sinks the Owner's `PipeWire` registry holds, present now.
    pub sinks: Vec<OutputSink>,
    /// The system default sink (the `default.audio.sink` the Owner follows),
    /// or `None` when it names no present sink.
    #[serde(default)]
    pub default_sink: Option<String>,
    /// The chosen sink and its source, or `None` while the system default is
    /// the answer.
    #[serde(default)]
    pub chosen: Option<OutputChoice>,
    /// The paired Bluetooth devices that support media audio output.
    #[serde(default)]
    pub paired_bluetooth: Vec<PairedAudioDevice>,
    /// Whether the Owner reaches `PipeWire` at all.
    pub pipewire: PipewireReach,
}

/// One present sink, identified by its `node.name` like every output-device
/// field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct OutputSink {
    /// The sink's `node.name`: the identity a chosen sink is reported under.
    pub name: String,
    /// The sink's human-readable description, as `PipeWire` reports it.
    pub description: String,
    /// The `BlueZ` address when the sink is a Bluetooth output, else `None`.
    #[serde(default)]
    pub bluetooth_address: Option<String>,
}

/// The sink the Owner writes playback to, and who chose it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct OutputChoice {
    /// The chosen sink's `node.name`.
    pub sink_name: String,
    pub source: ChoiceSource,
}

/// Who chose the current output: the Output priority rule or the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum ChoiceSource {
    #[serde(rename = "Priority")]
    Priority,
    #[serde(rename = "User")]
    User,
}

/// One paired Bluetooth device that supports media audio output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PairedAudioDevice {
    /// The `BlueZ` device address, for example `F4:2B:7D:11:33:6D`.
    pub address: String,
    /// The device's `BlueZ` `Alias`, the name the user sees.
    pub name: String,
}

/// Whether the Owner reaches `PipeWire` on this machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum PipewireReach {
    Reachable,
    Unreachable,
}
