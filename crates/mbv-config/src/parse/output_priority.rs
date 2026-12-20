//! The `[output_priority]` table: the saved ranking of this machine's output
//! devices (change `output-priority`, design D5).
use crate::{OutputPriority, PriorityDevice};

/// Parse `[output_priority]`: `devices` is an array whose order is the rank.
/// An entry that names both or neither of `bluetooth` and `sink` is dropped
/// with one warning, and an absent table is an empty ranking.
pub(super) fn parse_output_priority_section(section: Option<&toml::Value>) -> OutputPriority {
    let devices = section
        .and_then(|section| section.get("devices"))
        .and_then(toml::Value::as_array)
        .map(|entries| entries.iter().filter_map(parse_device).collect())
        .unwrap_or_default();
    OutputPriority { devices }
}

/// One `devices` entry: exactly one of `bluetooth` and `sink`, plus its
/// `label`, which is empty when the entry omits it.
fn parse_device(entry: &toml::Value) -> Option<PriorityDevice> {
    let label = entry
        .get("label")
        .and_then(toml::Value::as_str)
        .unwrap_or_default()
        .to_string();
    match (
        entry.get("bluetooth").and_then(toml::Value::as_str),
        entry.get("sink").and_then(toml::Value::as_str),
    ) {
        (Some(address), None) => Some(PriorityDevice::Bluetooth {
            address: address.to_string(),
            label,
        }),
        (None, Some(name)) => Some(PriorityDevice::Sink {
            name: name.to_string(),
            label,
        }),
        (None, None) | (Some(_), Some(_)) => {
            tracing::warn!(
                name: "config.output_priority.invalid_device",
                target: "config",
                entry = %entry,
                "dropping an [output_priority] device that names both or neither of `bluetooth` and `sink`"
            );
            None
        }
    }
}
