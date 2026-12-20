//! The Output priority card's read and its three intents (change
//! `output-priority`, design D8): the saved ranking merged with the newest
//! state from the local Owner, and the edits that save the ranking and ask the
//! Owner to reread it.
//!
//! A device is named by its identity, never by a position: a position only says
//! where in the ranked group an edit lands, because every other row's move
//! changes it. Only the Client writes `[output_priority]`; the Owner reads it
//! at start and on `ApplyOutputPriority` (design D5).

use crate::app::App;
use mbv_config::{OutputPriority, PriorityDevice};
use mbv_ctrl::{OutputDevicesState, OutputSink};
use mbv_ui_model::output_priority::{OutputDeviceId, OutputPriorityCard, OutputPriorityRow};

impl App {
    /// The Output priority card (design D8 of `output-priority`): the saved
    /// ranking in rank order, then the devices that no saved entry ranks.
    ///
    /// A ranked row takes the sink's description while the device is present,
    /// else the `BlueZ` alias while it is paired, else the label saved when it
    /// was ranked. With no state from the local Owner the ranked rows keep
    /// their saved labels and report no present or off status.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned: a
    /// writer panicked holding it, and the cached configuration cannot be
    /// trusted.
    #[must_use]
    pub fn output_priority_card(&self) -> OutputPriorityCard {
        let config = self.config.lock().unwrap();
        let saved_devices = &config.output_priority.devices;
        let state = self.audio_output_state.as_ref();
        OutputPriorityCard {
            ranked: saved_devices
                .iter()
                .map(|saved| ranked_row(state, saved))
                .collect(),
            not_ranked: state.map_or_else(Vec::new, |state| not_ranked_rows(state, saved_devices)),
        }
    }

    /// Rank `device` at `position` in the saved Output priority (design D8):
    /// the card's rank act, and the drop that lands a not-ranked device among
    /// the ranked rows.
    ///
    /// The entry's label is the sink's description while the device is
    /// present, else the `BlueZ` paired name (design D5). A device that is
    /// already ranked keeps one entry: the ranking moves it, it never lists it
    /// twice.
    ///
    /// # Panics
    ///
    /// Panics while reading or holding the configuration when its lock is
    /// poisoned: a writer panicked holding it.
    pub fn rank_output_device(&mut self, device: &OutputDeviceId, position: usize) {
        let label = self.output_device_label(device);
        self.place_output_device(device, position, label);
    }

    /// Move the ranked `device` to `position` in the saved Output priority
    /// (design D8). A device that no saved entry ranks moves nothing: its row
    /// is ranked through [`App::rank_output_device`] instead.
    ///
    /// # Panics
    ///
    /// Panics while reading or holding the configuration when its lock is
    /// poisoned: a writer panicked holding it.
    pub fn move_output_device(&mut self, device: &OutputDeviceId, position: usize) {
        let Some(label) = self.saved_output_label(device) else {
            return;
        };
        self.place_output_device(device, position, label);
    }

    /// Remove `device` from the saved Output priority (design D8): the card's
    /// unrank act, and the drop in the not-ranked group. A device that no
    /// saved entry ranks changes nothing and saves nothing.
    ///
    /// # Panics
    ///
    /// Panics while reading or holding the configuration when its lock is
    /// poisoned: a writer panicked holding it.
    pub fn remove_output_device(&mut self, device: &OutputDeviceId) {
        let mut priority = self.saved_output_priority();
        let ranked = priority.devices.len();
        unrank(&mut priority.devices, device);
        if priority.devices.len() == ranked {
            return;
        }
        self.save_and_apply_output_priority(priority);
    }

    /// Put `device` at `position` with `label`, then save and apply the result.
    ///
    /// `position` indexes the ranked group with the device's own row already
    /// taken out, so `0` places it first and a position past the last row
    /// places it last.
    fn place_output_device(&mut self, device: &OutputDeviceId, position: usize, label: String) {
        let mut priority = self.saved_output_priority();
        unrank(&mut priority.devices, device);
        let position = position.min(priority.devices.len());
        priority
            .devices
            .insert(position, priority_device(device.clone(), label));
        self.save_and_apply_output_priority(priority);
    }

    /// Save `priority` as this machine's Output priority, then ask the local
    /// Owner to reread it (design D8). The Owner applies what the file holds,
    /// so a failed save sends nothing and leaves the held ranking as it was.
    ///
    /// # Panics
    ///
    /// Panics while writing the held configuration when its lock is poisoned:
    /// a writer panicked holding it.
    fn save_and_apply_output_priority(&mut self, priority: OutputPriority) {
        let path = mbv_config::config_path();
        if let Err(error) = mbv_config::save_output_priority_at(&path, &priority) {
            tracing::warn!(
                name: "config.output_priority_save.failed",
                target: "config",
                error = %error,
                "Output priority save failed"
            );
            return;
        }
        self.config.lock().unwrap().output_priority = priority;
        if !self.local_owner_sends_output_devices() {
            return;
        }
        if let Some(owner) = self.local_owner_link() {
            let _ = owner.send_ctrl_cmd(mbv_ctrl::CtrlCmd::ApplyOutputPriority);
        }
    }

    /// The saved ranking this Client holds: `Config.output_priority`, loaded at
    /// start and kept current by each intent.
    fn saved_output_priority(&self) -> OutputPriority {
        self.config.lock().unwrap().output_priority.clone()
    }

    /// The label a new entry saves (design D5): the sink's description while
    /// the device is present, else the `BlueZ` paired name, else nothing.
    fn output_device_label(&self, device: &OutputDeviceId) -> String {
        let Some(state) = self.audio_output_state.as_ref() else {
            return String::new();
        };
        present_sink(state, device)
            .map(|sink| sink.description.clone())
            .or_else(|| paired_name(state, device).map(str::to_string))
            .unwrap_or_default()
    }

    /// The label saved for `device`, or `None` while no entry ranks it.
    fn saved_output_label(&self, device: &OutputDeviceId) -> Option<String> {
        self.saved_output_priority()
            .devices
            .iter()
            .find(|saved| same_device(&saved_device_id(saved), device))
            .map(|saved| saved_label(saved).to_string())
    }
}

/// The identity a present sink ranks under (design D8): its `BlueZ` address
/// for a Bluetooth sink, else its `node.name`.
fn output_device_id(sink: &OutputSink) -> OutputDeviceId {
    match &sink.bluetooth_address {
        Some(address) => OutputDeviceId::Bluetooth(address.clone()),
        None => OutputDeviceId::Sink(sink.name.clone()),
    }
}

/// The identity a saved entry ranks under.
fn saved_device_id(saved: &PriorityDevice) -> OutputDeviceId {
    match saved {
        PriorityDevice::Bluetooth { address, .. } => OutputDeviceId::Bluetooth(address.clone()),
        PriorityDevice::Sink { name, .. } => OutputDeviceId::Sink(name.clone()),
    }
}

/// The label a saved entry holds.
fn saved_label(saved: &PriorityDevice) -> &str {
    match saved {
        PriorityDevice::Bluetooth { label, .. } | PriorityDevice::Sink { label, .. } => label,
    }
}

/// The entry a rank act saves for `device`.
fn priority_device(device: OutputDeviceId, label: String) -> PriorityDevice {
    match device {
        OutputDeviceId::Bluetooth(address) => PriorityDevice::Bluetooth { address, label },
        OutputDeviceId::Sink(name) => PriorityDevice::Sink { name, label },
    }
}

/// Drops `device`'s entry from a ranking, if one ranks it.
fn unrank(devices: &mut Vec<PriorityDevice>, device: &OutputDeviceId) {
    devices.retain(|saved| !same_device(&saved_device_id(saved), device));
}

/// Whether two identities name the same device (design D3): a Bluetooth
/// address matches case-insensitively, a sink by its exact `node.name`.
fn same_device(one: &OutputDeviceId, other: &OutputDeviceId) -> bool {
    match (one, other) {
        (OutputDeviceId::Bluetooth(one), OutputDeviceId::Bluetooth(other)) => {
            one.eq_ignore_ascii_case(other)
        }
        (OutputDeviceId::Sink(one), OutputDeviceId::Sink(other)) => one == other,
        (OutputDeviceId::Bluetooth(_), OutputDeviceId::Sink(_))
        | (OutputDeviceId::Sink(_), OutputDeviceId::Bluetooth(_)) => false,
    }
}

/// The present sink `device` names, matched as design D3 matches a saved
/// entry.
fn present_sink<'a>(
    state: &'a OutputDevicesState,
    device: &OutputDeviceId,
) -> Option<&'a OutputSink> {
    state
        .sinks
        .iter()
        .find(|sink| same_device(&output_device_id(sink), device))
}

/// The `BlueZ` alias of the paired device `device` names, while it is paired.
fn paired_name<'a>(state: &'a OutputDevicesState, device: &OutputDeviceId) -> Option<&'a str> {
    let OutputDeviceId::Bluetooth(address) = device else {
        return None;
    };
    state
        .paired_bluetooth
        .iter()
        .find(|paired| paired.address.eq_ignore_ascii_case(address))
        .map(|paired| paired.name.as_str())
}

/// One ranked row: present or off while a state exists, and named by the live
/// name first (design D8).
fn ranked_row(state: Option<&OutputDevicesState>, saved: &PriorityDevice) -> OutputPriorityRow {
    let device = saved_device_id(saved);
    let sink = state.and_then(|state| present_sink(state, &device));
    let name = sink
        .map(|sink| sink.description.clone())
        .or_else(|| {
            state
                .and_then(|state| paired_name(state, &device))
                .map(str::to_string)
        })
        .unwrap_or_else(|| saved_label(saved).to_string());
    OutputPriorityRow {
        device,
        name,
        present: state.map(|_| sink.is_some()),
    }
}

/// The devices that no saved entry ranks (design D8): this machine's present
/// sinks, then its paired Bluetooth devices that are not present.
fn not_ranked_rows(
    state: &OutputDevicesState,
    ranked: &[PriorityDevice],
) -> Vec<OutputPriorityRow> {
    let unranked = |device: &OutputDeviceId| {
        !ranked
            .iter()
            .any(|saved| same_device(&saved_device_id(saved), device))
    };
    let mut rows = Vec::new();
    for sink in &state.sinks {
        let device = output_device_id(sink);
        if unranked(&device) {
            rows.push(OutputPriorityRow {
                device,
                name: sink.description.clone(),
                present: Some(true),
            });
        }
    }
    for paired in &state.paired_bluetooth {
        let device = OutputDeviceId::Bluetooth(paired.address.clone());
        if unranked(&device) && present_sink(state, &device).is_none() {
            rows.push(OutputPriorityRow {
                device,
                name: paired.name.clone(),
                present: Some(false),
            });
        }
    }
    rows
}
