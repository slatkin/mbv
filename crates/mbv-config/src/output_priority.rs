// The `[output_priority]` table (change `output-priority`, design D5): the
// ranked, saved list of this machine's output devices. The array order is the
// rank. Only the GUI Client writes it; the Owner reads it at start and on
// `ApplyOutputPriority`, and never writes it.

use super::{ConfigError, save::read_config_doc, write_config_text_at};
use crate::snapcast_setup::lock_config_at;

/// One ranked output device: a Bluetooth device matched by address, or a
/// `PipeWire` sink matched by node name, plus the label saved when the user
/// ranked it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PriorityDevice {
    /// A Bluetooth audio device.
    Bluetooth {
        /// The device address, for example `38:18:4C:06:A8:BD`.
        address: String,
        /// The `BlueZ` `Alias` when the device was ranked.
        label: String,
    },
    /// A `PipeWire` sink.
    Sink {
        /// The sink's `node.name`.
        name: String,
        /// The sink's description when it was ranked.
        label: String,
    },
}

/// The saved ranking of this machine's output devices (`CONTEXT.md`: *Output
/// priority*): the devices in rank order, first preferred. An empty ranking
/// falls back to the system default, so an absent table and a table without
/// entries read alike.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutputPriority {
    /// The ranked devices, first preferred.
    pub devices: Vec<PriorityDevice>,
}

/// Write `priority` to the `[output_priority]` table of `path`, keeping every
/// other table of the file. The shared config lock is held across the whole
/// read-modify-write, so a save from another process commits before this read
/// or after this write — never in between, where the stale document read here
/// would put every other table back over it.
pub fn save_output_priority_at(
    path: &std::path::Path,
    priority: &OutputPriority,
) -> Result<(), ConfigError> {
    let _guard = lock_config_at(path)?;
    let mut doc = read_config_doc(path)?;
    let Some(table) = doc.as_table_mut() else {
        return Err(ConfigError::save(format!(
            "update {}: root is not a table",
            path.display()
        )));
    };
    write_output_priority_table(table, priority);
    let text = toml::to_string(&doc)
        .map_err(|e| ConfigError::save(format!("serialize {}: {e}", path.display())))?;
    write_config_text_at(path, &text)
}

/// The `[output_priority]` table for `priority`: one entry per ranked device,
/// in rank order, each naming exactly one of `bluetooth` and `sink`.
fn write_output_priority_table(
    table: &mut toml::map::Map<String, toml::Value>,
    priority: &OutputPriority,
) {
    let devices = priority.devices.iter().map(device_value).collect();
    let mut section = toml::map::Map::new();
    section.insert("devices".to_string(), toml::Value::Array(devices));
    table.insert("output_priority".to_string(), toml::Value::Table(section));
}

/// One `devices` entry: its identity key plus its label.
fn device_value(device: &PriorityDevice) -> toml::Value {
    match device {
        PriorityDevice::Bluetooth { address, label } => device_table("bluetooth", address, label),
        PriorityDevice::Sink { name, label } => device_table("sink", name, label),
    }
}

fn device_table(key: &str, identity: &str, label: &str) -> toml::Value {
    let mut entry = toml::map::Map::new();
    entry.insert(key.to_string(), toml::Value::String(identity.to_string()));
    entry.insert("label".to_string(), toml::Value::String(label.to_string()));
    toml::Value::Table(entry)
}
