//! The Output priority rule's two pure steps: the Bluetooth identity of a sink,
//! and the choice of the highest-ranked sink that is present.
//!
//! The registry state holds the ranking and calls these functions; neither one
//! touches `PipeWire`.

use std::borrow::Borrow;

use mbv_config::PriorityDevice;

use crate::OutputDevice;

/// The `node.name` prefix of a `BlueZ` sink.
const BLUEZ_OUTPUT_PREFIX: &str = "bluez_output.";
/// The `node.name` prefix of a `BlueZ` source.
const BLUEZ_INPUT_PREFIX: &str = "bluez_input.";

/// The `BlueZ` address inside a `PipeWire` node name.
///
/// A `BlueZ` sink is named `bluez_output.<address with _>.<profile>`, and a source
/// `bluez_input.<address with _>.<profile>`; a profile change alters the suffix and never
/// the address segment. Any other name gives `None`.
pub(crate) fn bluetooth_address(node_name: &str) -> Option<String> {
    let rest = node_name
        .strip_prefix(BLUEZ_OUTPUT_PREFIX)
        .or_else(|| node_name.strip_prefix(BLUEZ_INPUT_PREFIX))?;
    let segment = rest.split('.').next()?;
    address_from_segment(segment)
}

/// `F4_2B_7D_11_33_6D` as `F4:2B:7D:11:33:6D`, or `None` when the segment is not six
/// hex pairs joined by `_`.
fn address_from_segment(segment: &str) -> Option<String> {
    let octets: Vec<&str> = segment.split('_').collect();
    let address = octets.len() == 6
        && octets
            .iter()
            .all(|octet| octet.len() == 2 && octet.chars().all(|c| c.is_ascii_hexdigit()));
    address.then(|| octets.join(":").to_ascii_uppercase())
}

/// Whether `sink` is the device `entry` names.
///
/// A `Bluetooth` entry names the sink that carries its address, and addresses compare
/// case-insensitively. A `Sink` entry names the sink whose `node.name` it holds.
pub(crate) fn matches(entry: &PriorityDevice, sink: &OutputDevice) -> bool {
    match entry {
        PriorityDevice::Bluetooth { address, .. } => sink
            .bluetooth_address
            .as_deref()
            .is_some_and(|sink_address| sink_address.eq_ignore_ascii_case(address)),
        PriorityDevice::Sink { name, .. } => sink.name == *name,
    }
}

/// The `node.name` of the highest-ranked sink that is present, or `None` for the system
/// default.
///
/// A `Bluetooth` entry takes the first registered sink that carries its address, and a `Sink`
/// entry the sink with its `node.name`. The sinks stay the registry's own records: a caller
/// lends whatever borrows an [`OutputDevice`], so the rule never copies the device list.
#[must_use]
pub fn pick<'a, S: Borrow<OutputDevice>>(
    ranking: &[PriorityDevice],
    sinks: &'a [S],
) -> Option<&'a str> {
    ranking
        .iter()
        .find_map(|entry| sinks.iter().find(|sink| matches(entry, (**sink).borrow())))
        .map(|sink| sink.borrow().name.as_str())
}

#[cfg(test)]
mod tests;
