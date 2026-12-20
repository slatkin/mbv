//! Output-device state delivery to ctrl peers (output-priority design D7):
//! one publish per change, and one seed per newly admitted capable peer.
//!
//! Split from `ctrl.rs` so the registry stays under the file-length bound; the
//! methods reach the registry's own fields, which its submodules share.

use super::{
    Capability, CtrlClientId, CtrlClients, CtrlEvent, CtrlSender, send_to, serialize_ctrl_event,
};

impl CtrlClients {
    /// Whether the peer `id` advertised `output-devices` at its `Hello`
    /// (output-priority design D6): only such a peer may send
    /// `ChooseOutputDevice` or `ApplyOutputPriority`, and only such a peer
    /// receives this machine's state.
    pub(crate) fn supports_output_devices(&self, id: CtrlClientId) -> bool {
        self.connection
            .iter()
            .find(|client| client.id == id)
            .is_some_and(|client| client.capabilities.output_devices.is_supported())
    }

    /// Stores `state` as the newest output-device state and sends it to every
    /// peer that advertised `output-devices`, skipping a state equal to the
    /// stored one: the output worker publishes on every registry event, so the
    /// Owner must not repeat itself (output-priority design D7). A peer that
    /// attaches later reads the stored state through
    /// [`Self::seed_output_devices`] instead.
    pub(crate) fn publish_output_devices(&mut self, state: &mbv_ctrl::OutputDevicesState) {
        if self.output_devices.as_ref() == Some(state) {
            return;
        }
        self.output_devices = Some(state.clone());
        let Some(json) = serialize_ctrl_event(&CtrlEvent::OutputDevices(state.clone())) else {
            return;
        };
        self.broadcast_gated(&json, |client| {
            client.capabilities.output_devices.is_supported()
        });
    }

    /// Sends the stored output-device state to a peer that just completed its
    /// handshake, and only to one that advertised `output-devices`
    /// (output-priority design D7). The seed is not subject to the equal-state
    /// skip: the peer holds no state yet. A peer without the capability, or an
    /// Owner that published nothing yet, gets nothing.
    pub(crate) fn seed_output_devices(&self, capability: Capability, ev_tx: &CtrlSender) {
        if !capability.is_supported() {
            return;
        }
        let Some(state) = &self.output_devices else {
            return;
        };
        send_to(ev_tx, &CtrlEvent::OutputDevices(state.clone()));
    }
}
