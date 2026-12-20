//! Output-device change delivery (output-priority design D7).
//!
//! The Owner pushes this machine's state to the peers that advertised
//! `output-devices`: once on such a peer's handshake (the ctrl accept path
//! seeds it), and again whenever one of the host's sources publishes a change.
//! The host, not a timer, decides when a change exists, and a repeated state
//! costs one skipped send.

use super::{DaemonLoop, EventOutcome};
use crate::DaemonEvent;
use mbv_ctrl::{OutputDevicesState, PipewireReach};
use std::sync::Mutex;

impl DaemonLoop {
    /// Subscribes the runtime's host to the merged event channel and publishes
    /// the state the run starts with (output-priority design D7). Called once,
    /// as the run starts: the host calls the boxed closure after each of its
    /// publishes, and the loop then asks it for the newest state. A runtime
    /// that started no host publishes the unreachable state once instead, so a
    /// peer that attaches still learns that `PipeWire` is unreachable.
    pub(crate) fn start_output_devices(&mut self) {
        // The saved settings the run starts on (design D5, D7), handed over
        // before the first state is published.
        self.start_output_settings();
        if let Some(host) = &self.output_devices {
            // The merged sender is `Send` but not `Sync`, and the one box the
            // host keeps must be both: the worker calls it from its own
            // threads.
            let notify = Mutex::new(self.merged_tx.clone());
            host.subscribe(Box::new(move || {
                let _ = notify
                    .lock()
                    .unwrap()
                    .send(DaemonEvent::OutputDevicesChanged);
            }));
        }
        self.publish_output_devices();
    }

    /// Publishes the newest state after one of the host's sources reported a
    /// change. A state equal to the last published one sends nothing: the
    /// worker publishes on every registry event (design D7).
    pub(crate) fn handle_output_devices_changed(&mut self) -> EventOutcome {
        self.publish_output_devices();
        EventOutcome::CONTINUE
    }

    /// The newest state this machine reports: the host's, or the state of a
    /// runtime that started no host (design D6).
    fn output_devices_state(&self) -> OutputDevicesState {
        self.output_devices
            .as_ref()
            .map_or_else(no_host_state, |host| host.state())
    }

    /// Reads the newest state and hands it to the registry, which stores it for
    /// the next handshake and sends it to the capable peers.
    fn publish_output_devices(&mut self) {
        let state = self.output_devices_state();
        self.ctrl_clients
            .lock()
            .unwrap()
            .publish_output_devices(&state);
    }
}

/// The state a runtime with no output worker reports (design D6): no sink, and
/// `PipeWire` unreachable, which a Client reads as unavailable (design D9).
fn no_host_state() -> OutputDevicesState {
    OutputDevicesState {
        sinks: Vec::new(),
        default_sink: None,
        chosen: None,
        paired_bluetooth: Vec::new(),
        pipewire: PipewireReach::Unreachable,
    }
}
