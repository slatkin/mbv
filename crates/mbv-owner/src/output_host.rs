//! The Owner's `PipeWire` output worker and `BlueZ` watcher, behind the
//! daemon's [`OutputDeviceHost`] (output-priority design D1, D6, D7).
//!
//! The Owner is the only process that writes the routing of mbv's streams, so
//! the worker starts here, before the daemon runs, and the daemon reaches it
//! only through the trait. Both of the host's sources push their changes into
//! the one notifier the daemon subscribes, so a change reaches the peers with
//! no timer and no poll.
//!
//! A `BlueZ` system bus that cannot be reached publishes an empty paired list.
//! That is no failure of the host: the Output priority rule still matches a
//! Bluetooth device by address once it connects.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use mbv_audio_output::{
    AudioOutputCommand, AudioOutputSnapshot, AudioOutputWorker, ChoiceSource as AudioChoiceSource,
};
use mbv_ctrl::{
    ChoiceSource, OutputChoice, OutputDevicesState, OutputSink, PairedAudioDevice, PipewireReach,
};
use mbv_daemon::OutputDeviceHost;
use mbv_desktop::bluez::PairedAudioDevice as BluezPairedDevice;
use mbv_desktop::bluez::watch::{BluezWatcher, spawn_watcher};

/// The callback `subscribe` installs (design D7).
///
/// An `Arc` rather than the box itself: a notification clones it out of the
/// slot and releases the slot before it runs, so a callback that reads the
/// host never waits on it.
type Notifier = Arc<dyn Fn() + Send + Sync>;

/// Where both of the host's sources find the notifier the daemon installed.
/// Calling it before the daemon subscribes is a no-op.
type NotifierSlot = Arc<Mutex<Option<Notifier>>>;

/// This machine's output devices, as the `output-devices` event reports them
/// (design D1, D6).
pub struct OutputHost {
    /// The `PipeWire` side: the present sinks, the system default, the choice.
    worker: AudioOutputWorker,
    /// The `BlueZ` side: the paired devices that can play audio.
    watcher: BluezWatcher,
    /// The callback the daemon installs when its run starts.
    notifier: NotifierSlot,
    /// Set when the worker reported a `PipeWire` failure. It stays set for the
    /// rest of this Owner's run, because the worker's failure channel answers
    /// once (spec: local-audio-output, "An unreachable `PipeWire` disables the
    /// device part").
    failed: AtomicBool,
}

impl OutputHost {
    /// Starts the output worker and the `BlueZ` watcher (design D1, D4).
    ///
    /// `None` means the worker did not start: the Owner then supplies no host,
    /// and the daemon reports `PipeWire` unreachable (design D6). The watcher
    /// cannot fail: a missing system bus only empties its list.
    #[must_use]
    pub fn start() -> Option<Self> {
        let notifier: NotifierSlot = Arc::new(Mutex::new(None));
        let worker = match AudioOutputWorker::start(notify_on_change(Arc::clone(&notifier))) {
            Ok(worker) => worker,
            Err(error) => {
                tracing::warn!(
                    name: "local_daemon.output_worker.start.failed",
                    target: "local_daemon",
                    error = %error,
                    "the PipeWire output worker did not start; reporting PipeWire unreachable"
                );
                return None;
            }
        };
        let watcher = spawn_watcher(notify_on_change(Arc::clone(&notifier)));
        Some(Self {
            worker,
            watcher,
            notifier,
            failed: AtomicBool::new(false),
        })
    }

    /// Whether the worker still reaches `PipeWire` and therefore still takes a
    /// command. A latched failure answers `false` for the rest of the run.
    fn live(&self) -> bool {
        !self.failed.load(Ordering::Acquire)
    }
}

impl OutputDeviceHost for OutputHost {
    fn state(&self) -> OutputDevicesState {
        let paired = self.watcher.devices();
        // A latched failure answers without the worker: its failure channel
        // answers once, so a later snapshot would report the dead state as up.
        if !self.live() {
            return state_without_snapshot(&paired, pipewire_reach(true, false));
        }
        match self.worker.snapshot() {
            Ok(Some(snapshot)) => state_from_snapshot(&snapshot, &paired),
            // No snapshot yet, or the worker thread holds the slot at this
            // instant: both answer "keep what is shown", and `PipeWire` is up.
            Ok(None) => state_without_snapshot(&paired, pipewire_reach(false, false)),
            // The worker reported a failure, so there is no state to report.
            // Latching it keeps the device part disabled until this Owner stops.
            Err(_) => {
                self.failed.store(true, Ordering::Release);
                state_without_snapshot(&paired, pipewire_reach(false, true))
            }
        }
    }

    fn choose(&self, sink_name: Option<String>) {
        if !self.live() {
            return;
        }
        let snapshot = self.worker.snapshot().ok().flatten();
        if let Some(command) = choose_command(snapshot.as_ref(), sink_name) {
            self.worker.send(command);
        }
    }

    fn set_priority(&self, ranking: Vec<mbv_config::PriorityDevice>) {
        if !self.live() {
            return;
        }
        self.worker.send(AudioOutputCommand::SetPriority(ranking));
    }

    fn set_snapclient_match(&self, on: bool) {
        if !self.live() {
            return;
        }
        self.worker.send(AudioOutputCommand::SetSnapclientMatch(on));
    }

    fn subscribe(&self, notify: Box<dyn Fn() + Send + Sync>) {
        *lock_slot(&self.notifier) = Some(Arc::from(notify));
    }
}

impl std::fmt::Debug for OutputHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The notifier is a boxed callback with no `Debug` form, so only the
        // two sources are reported.
        f.debug_struct("OutputHost")
            .field("worker", &self.worker)
            .field("watcher", &self.watcher)
            .finish_non_exhaustive()
    }
}

/// The `on_change` callback both sources get: it calls the notifier the daemon
/// installed, and does nothing until the daemon subscribes.
fn notify_on_change(notifier: NotifierSlot) -> impl Fn() + Send + 'static {
    move || notify(&notifier)
}

/// Calls the installed notifier, and releases the slot before it runs.
fn notify(slot: &NotifierSlot) {
    let callback = lock_slot(slot).clone();
    if let Some(callback) = callback {
        callback();
    }
}

/// The notifier slot, even when a panicking writer poisoned it.
fn lock_slot(slot: &NotifierSlot) -> MutexGuard<'_, Option<Notifier>> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The state one published snapshot and the paired `BlueZ` list describe
/// (design D6). Pure: a test needs neither `PipeWire` nor a bus.
#[must_use]
fn state_from_snapshot(
    snapshot: &AudioOutputSnapshot,
    paired: &[BluezPairedDevice],
) -> OutputDevicesState {
    OutputDevicesState {
        sinks: snapshot
            .sinks
            .iter()
            .map(|sink| OutputSink {
                name: sink.name.clone(),
                description: sink.description.clone(),
                bluetooth_address: sink.bluetooth_address.clone(),
            })
            .collect(),
        default_sink: snapshot.default_sink.clone(),
        chosen: snapshot.chosen.as_ref().map(|choice| OutputChoice {
            sink_name: choice.sink_name.clone(),
            source: choice_source(choice.source),
        }),
        paired_bluetooth: paired_devices(paired),
        pipewire: PipewireReach::Reachable,
    }
}

/// The `PipeWire` reach to report for one answer of the worker's `snapshot`,
/// given whether the failure is already latched and whether this answer is the
/// failure. A latched failure stays unreachable, whatever the worker answers
/// later, because its failure channel answers once (spec: local-audio-output,
/// "An unreachable `PipeWire` disables the device part").
#[must_use]
fn pipewire_reach(latched: bool, answer_failed: bool) -> PipewireReach {
    if latched || answer_failed {
        PipewireReach::Unreachable
    } else {
        PipewireReach::Reachable
    }
}

/// The state to report when the worker published no snapshot: no sink and no
/// choice, the paired devices `BlueZ` lists, and `pipewire` as the caller saw
/// it.
#[must_use]
fn state_without_snapshot(
    paired: &[BluezPairedDevice],
    pipewire: PipewireReach,
) -> OutputDevicesState {
    OutputDevicesState {
        sinks: Vec::new(),
        default_sink: None,
        chosen: None,
        paired_bluetooth: paired_devices(paired),
        pipewire,
    }
}

/// The ctrl copy of the paired `BlueZ` list.
#[must_use]
fn paired_devices(paired: &[BluezPairedDevice]) -> Vec<PairedAudioDevice> {
    paired
        .iter()
        .map(|device| PairedAudioDevice {
            address: device.address.clone(),
            name: device.name.clone(),
        })
        .collect()
}

/// The ctrl source of a choice; the two names carry over unchanged.
#[must_use]
fn choice_source(source: AudioChoiceSource) -> ChoiceSource {
    match source {
        AudioChoiceSource::Priority => ChoiceSource::Priority,
        AudioChoiceSource::User => ChoiceSource::User,
    }
}

/// The command a requested choice becomes, or `None` for a name that is not a
/// present sink: the Owner ignores such a name, so the worker is told to write
/// nothing. `None` as the request itself means the system default, which is
/// always a valid command.
#[must_use]
fn choose_command(
    snapshot: Option<&AudioOutputSnapshot>,
    sink_name: Option<String>,
) -> Option<AudioOutputCommand> {
    match sink_name {
        None => Some(AudioOutputCommand::Choose { sink_name: None }),
        Some(name) => {
            let present = snapshot
                .is_some_and(|snapshot| snapshot.sinks.iter().any(|sink| sink.name == name));
            present.then_some(AudioOutputCommand::Choose {
                sink_name: Some(name),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mbv_audio_output::{OutputChoice as AudioChoice, OutputDevice};

    /// Contract, design D6: a published snapshot becomes the ctrl state the
    /// `output-devices` event carries. The Bluetooth sink keeps its address, a
    /// wired sink carries none, and a `Priority` choice arrives as the ctrl
    /// source of the same name.
    #[test]
    fn a_published_snapshot_becomes_the_ctrl_state() {
        let bluetooth_sink = "bluez_output.F4_2B_7D_11_33_6D.1";
        let wired_sink = "alsa_output.pci-0000_00_1f.3.analog-stereo";
        let snapshot = AudioOutputSnapshot {
            sinks: vec![
                OutputDevice {
                    name: bluetooth_sink.to_string(),
                    description: "WH-1000XM3".to_string(),
                    bluetooth_address: Some("F4:2B:7D:11:33:6D".to_string()),
                },
                OutputDevice {
                    name: wired_sink.to_string(),
                    description: "Built-in Audio".to_string(),
                    bluetooth_address: None,
                },
            ],
            default_sink: Some(wired_sink.to_string()),
            chosen: Some(AudioChoice {
                sink_name: bluetooth_sink.to_string(),
                source: AudioChoiceSource::Priority,
            }),
        };
        let paired = [BluezPairedDevice {
            address: "F4:2B:7D:11:33:6D".to_string(),
            name: "WH-1000XM3".to_string(),
        }];

        assert_eq!(
            state_from_snapshot(&snapshot, &paired),
            OutputDevicesState {
                sinks: vec![
                    OutputSink {
                        name: bluetooth_sink.to_string(),
                        description: "WH-1000XM3".to_string(),
                        bluetooth_address: Some("F4:2B:7D:11:33:6D".to_string()),
                    },
                    OutputSink {
                        name: wired_sink.to_string(),
                        description: "Built-in Audio".to_string(),
                        bluetooth_address: None,
                    },
                ],
                default_sink: Some(wired_sink.to_string()),
                chosen: Some(OutputChoice {
                    sink_name: bluetooth_sink.to_string(),
                    source: ChoiceSource::Priority,
                }),
                paired_bluetooth: vec![PairedAudioDevice {
                    address: "F4:2B:7D:11:33:6D".to_string(),
                    name: "WH-1000XM3".to_string(),
                }],
                pipewire: PipewireReach::Reachable,
            }
        );
    }

    /// Contract, spec "An unreachable `PipeWire` disables the device part": the
    /// worker reports a failure once, so a later answer must not revive the
    /// device part as reachable.
    #[test]
    fn a_latched_pipewire_failure_stays_unreachable() {
        // The answer that reports the failure.
        assert_eq!(pipewire_reach(false, true), PipewireReach::Unreachable);
        // The answer after it: the worker answers again, and the device part
        // stays disabled.
        assert_eq!(pipewire_reach(true, false), PipewireReach::Unreachable);
        assert_eq!(pipewire_reach(true, true), PipewireReach::Unreachable);
        // No failure reported: the device part stays active.
        assert_eq!(pipewire_reach(false, false), PipewireReach::Reachable);
    }

    /// Contract, ctrl spec: the Owner ignores a name that names no present
    /// sink, so a Client choice that outlived its device writes nothing.
    #[test]
    fn a_choice_of_a_sink_that_is_not_present_sends_no_command() {
        let snapshot = AudioOutputSnapshot {
            sinks: vec![OutputDevice {
                name: "alsa_output.pci-0000_00_1f.3.analog-stereo".to_string(),
                description: "Built-in Audio".to_string(),
                bluetooth_address: None,
            }],
            ..AudioOutputSnapshot::default()
        };

        assert_eq!(
            choose_command(
                Some(&snapshot),
                Some("bluez_output.F4_2B_7D_11_33_6D.1".to_string())
            ),
            None
        );
    }
}
