//! The Output priority card's rows (change `output-priority`, design D8): the
//! ranked devices in rank order, then the devices that are not ranked.
//!
//! Plain data: the core builds it from the saved ranking and the local Owner's
//! newest state, and a Client paints it. A row names its device by identity,
//! never by its position, because every other row's move changes a position.

/// What names one output device (design D8), never a position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutputDeviceId {
    /// A Bluetooth device, by its `BlueZ` address.
    Bluetooth(String),
    /// A `PipeWire` sink, by its `node.name`.
    Sink(String),
}

/// One row of the Output priority card (design D8): the device it names, the
/// name to paint, and whether this machine reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputPriorityRow {
    /// The device this row acts on.
    pub device: OutputDeviceId,
    /// The name to paint: the live name while the device is present or
    /// paired, else the label saved when it was ranked.
    pub name: String,
    /// Whether this machine reports the device present: `Some(false)` while
    /// the newest state omits it, and `None` while no state arrived from the
    /// local Owner, so the row shows neither on nor off.
    pub present: Option<bool>,
}

/// The Output priority card (design D8): the saved ranking, then the devices
/// that no saved entry ranks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutputPriorityCard {
    /// The ranked devices, first preferred.
    pub ranked: Vec<OutputPriorityRow>,
    /// The devices no saved entry ranks: this machine's present sinks first,
    /// then its paired Bluetooth devices that are not present.
    pub not_ranked: Vec<OutputPriorityRow>,
}
