//! The Owner's `PipeWire` output worker and `BlueZ` watcher, behind the
//! daemon's [`OutputDeviceHost`].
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

/// The callback `subscribe` installs.
///
/// An `Arc` rather than the box itself: a notification clones it out of the
/// slot and releases the slot before it runs, so a callback that reads the
/// host never waits on it.
type Notifier = Arc<dyn Fn() + Send + Sync>;

/// Where both of the host's sources find the notifier the daemon installed.
/// Calling it before the daemon subscribes is a no-op.
type NotifierSlot = Arc<Mutex<Option<Notifier>>>;

/// This machine's output devices, as the `output-devices` event reports them.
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
    /// The state `state()` answered last, for the answers that carry none of
    /// their own.
    published: Mutex<Published>,
}

impl OutputHost {
    /// Starts the output worker and the `BlueZ` watcher.
    ///
    /// `None` means the worker did not start: the Owner then supplies no host,
    /// and the daemon reports `PipeWire` unreachable. The watcher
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
            published: Mutex::new(Published::default()),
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
        let state = match self.worker.snapshot() {
            Ok(Some(snapshot)) => state_from_snapshot(&snapshot, &paired),
            // No snapshot yet, or the worker thread holds the slot at this
            // instant: `PipeWire` is up, and a busy lock keeps the state the
            // last answer carried instead of emptying the device list.
            Ok(None) => return lock(&self.published).busy(&paired),
            // The worker reported a failure, so there is no state to report.
            // Latching it keeps the device part disabled until this Owner stops.
            Err(_) => {
                self.failed.store(true, Ordering::Release);
                state_without_snapshot(&paired, pipewire_reach(false, true))
            }
        };
        lock(&self.published).keep(&state);
        state
    }

    fn choose(&self, sink_name: Option<String>) {
        if !self.live() {
            return;
        }
        // The choice goes out as it came: `snapshot()` answers `None` while the
        // worker thread holds the slot, so a check here would drop a choice the
        // worker could have placed. The worker alone decides that a sink it does
        // not list holds no choice.
        self.worker.send(AudioOutputCommand::Choose { sink_name });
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
        *lock(&self.notifier) = Some(Arc::from(notify));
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
    let callback = lock(slot).clone();
    if let Some(callback) = callback {
        callback();
    }
}

/// A mutex's guard, even when a panicking writer poisoned it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The state `state()` answered last.
///
/// `AudioOutputWorker::snapshot` answers `Ok(None)` both before the first publish
/// and while the worker thread holds the slot, so the host keeps its own answer:
/// a Client that hears "no snapshot" at a busy instant must not lose the device
/// list and the choice it paints.
#[derive(Debug, Default)]
struct Published(Option<OutputDevicesState>);

impl Published {
    /// Remember `state` as the answer a busy slot repeats.
    fn keep(&mut self, state: &OutputDevicesState) {
        self.0 = Some(state.clone());
    }

    /// The answer for a worker that published nothing at this instant.
    fn busy(&self, paired: &[BluezPairedDevice]) -> OutputDevicesState {
        self.0
            .clone()
            .unwrap_or_else(|| state_without_snapshot(paired, pipewire_reach(false, false)))
    }
}

/// The state one published snapshot and the paired `BlueZ` list describe. Pure: a
/// test needs neither `PipeWire` nor a bus.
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

#[cfg(test)]
mod tests {
    use super::*;
    use mbv_audio_output::{OutputChoice as AudioChoice, OutputDevice};

    /// Contract: a published snapshot becomes the ctrl state the `output-devices`
    /// event carries. The Bluetooth sink keeps its address, a wired sink carries
    /// none, and a `Priority` choice arrives as the ctrl source of the same name.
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

    /// Contract, spec "The dropdown lists the output devices of this machine":
    /// the worker's `snapshot()` answers `None` while its thread holds the slot,
    /// and that answer keeps the state the host published last, so a busy
    /// instant never drops the sink list and the choice (review of PR 1097).
    #[test]
    fn a_busy_worker_slot_keeps_the_last_published_state() {
        let paired = [BluezPairedDevice {
            address: "F4:2B:7D:11:33:6D".to_string(),
            name: "WH-1000XM3".to_string(),
        }];
        let snapshot = AudioOutputSnapshot {
            sinks: vec![OutputDevice {
                name: "bluez_output.F4_2B_7D_11_33_6D.1".to_string(),
                description: "WH-1000XM3".to_string(),
                bluetooth_address: Some("F4:2B:7D:11:33:6D".to_string()),
            }],
            default_sink: Some("alsa_output.pci-0000_00_1f.3.analog-stereo".to_string()),
            chosen: Some(AudioChoice {
                sink_name: "bluez_output.F4_2B_7D_11_33_6D.1".to_string(),
                source: AudioChoiceSource::User,
            }),
        };
        let mut published = Published::default();
        let answered = state_from_snapshot(&snapshot, &paired);

        published.keep(&answered);

        assert_eq!(published.busy(&paired), answered);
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
}
