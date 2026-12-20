//! The Speaker dropdown's device act (design D1 of `local-audio-output` and
//! design D9 of `output-priority`): the App intent a device row's press sends.
//!
//! The `PipeWire` worker runs in the Owner (design D1 of `output-priority`), so
//! this module holds no worker seam and no per-tick upkeep: the App reads the
//! newest `OutputDevicesState` the local Owner sent and reports the row press
//! to that Owner.

use super::super::{App, AudioOutputAvailability};

impl App {
    /// Place mbv's streams on `sink_name`, or on the system default sink when
    /// it is `None`: the Speaker dropdown's device rows send this act, keyed by
    /// the sink's `node.name`.
    ///
    /// Nothing goes out unless the device part is enabled, and a named sink
    /// must be in the local Owner's newest state: a name whose sink
    /// disappeared sends nothing, and with no state no named device is valid.
    /// The choice itself belongs to the Owner, so this act keeps no copy and
    /// the state's `chosen` stays the one truth.
    ///
    /// The command goes to the local Owner link: the suspended home link while
    /// this Client controls a peer, because the sinks are this machine's. The
    /// send is best effort, like every other fire-and-forget player send.
    pub fn choose_audio_output(&mut self, sink_name: Option<String>) {
        let device_part_enabled = matches!(
            self.audio_output_availability(),
            AudioOutputAvailability::Local { .. }
        );
        let named_sink_present = sink_name
            .as_deref()
            .is_none_or(|name| self.live_sink_named(name));
        if !(device_part_enabled && named_sink_present) {
            return;
        }
        let Some(owner) = self.local_owner_link() else {
            return;
        };
        let _ = owner.send_ctrl_cmd(mbv_ctrl::CtrlCmd::ChooseOutputDevice { sink_name });
    }

    /// Whether the local Owner's newest state lists the sink `name` names.
    fn live_sink_named(&self, name: &str) -> bool {
        self.audio_output_state
            .as_ref()
            .is_some_and(|state| state.sinks.iter().any(|sink| sink.name == name))
    }
}
