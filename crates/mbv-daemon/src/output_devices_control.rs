//! This Owner's output-device commands and the settings its host starts on
//! (output-priority design D1, D5, D7).
//!
//! The host lives on the loop, so the two output-device commands reach it
//! there: the `control.rs` arms check that the sending peer advertised
//! `output-devices` and queue the one event the loop handles, as
//! `RequestShutdown` does. Every handler here no-ops on a runtime that started
//! no host, and none of them owes a reply: the command is answered like every
//! other one.

use crate::control::CtrlContext;
use crate::event_loop::DaemonLoop;
use crate::{DaemonEvent, OutputDeviceHost};

/// `CtrlCmd::ChooseOutputDevice` (design D6): plays through `sink_name`, or the
/// system default when it is `None`. A peer that did not advertise
/// `output-devices` is dropped here, so it reaches no host and queues no event.
pub(crate) fn choose_output_device(ctx: &CtrlContext<'_>, sink_name: Option<String>) {
    if peer_holds_the_capability(ctx) {
        let _ = ctx
            .merged_tx
            .send(DaemonEvent::ChooseOutputDevice(sink_name));
    }
}

/// `CtrlCmd::ApplyOutputPriority` (design D5): the GUI Client saves the
/// `[output_priority]` table and sends this command after the save, so the
/// Owner rereads the table instead of trusting a payload. Dropped like
/// [`choose_output_device`].
pub(crate) fn apply_output_priority(ctx: &CtrlContext<'_>) {
    if peer_holds_the_capability(ctx) {
        let _ = ctx.merged_tx.send(DaemonEvent::ApplyOutputPriority);
    }
}

/// Whether the sending peer advertised `output-devices` at its `Hello` (design
/// D6). The loop checks the other half — whether this runtime started a host.
fn peer_holds_the_capability(ctx: &CtrlContext<'_>) -> bool {
    ctx.ctrl_clients
        .lock()
        .unwrap()
        .supports_output_devices(ctx.client_id)
}

impl DaemonLoop {
    /// Hands the host the settings this run starts on (design D5, D7): the
    /// saved ranking, then the Snapclient match the supervisor started with.
    /// Called once, beside `start_output_devices`; a runtime that started no
    /// host has nothing to hand.
    pub(crate) fn start_output_settings(&self) {
        let Some(host) = self.output_devices.as_deref() else {
            return;
        };
        reread_priority(host);
        apply_committed_snapclient_match(host);
    }

    /// `DaemonEvent::ChooseOutputDevice` (design D1): the host plays through
    /// `sink_name`, or the system default. The worker ignores a name that names
    /// no present sink, so the Owner does not check it here.
    pub(crate) fn apply_chosen_sink(&self, sink_name: Option<String>) {
        if let Some(host) = self.output_devices.as_deref() {
            host.choose(sink_name);
        }
    }

    /// `DaemonEvent::ApplyOutputPriority` (design D5): rereads the committed
    /// ranking and hands it to the host.
    pub(crate) fn apply_saved_priority(&self) {
        if let Some(host) = self.output_devices.as_deref() {
            reread_priority(host);
        }
    }

    /// Applies the Snapclient match the committed config implies (design D7).
    /// Runs after a path applied the supervisor's setting, so the match never
    /// outlives the setting it describes.
    pub(crate) fn sync_snapclient_match(&self) {
        if let Some(host) = self.output_devices.as_deref() {
            apply_committed_snapclient_match(host);
        }
    }
}

/// Rereads `[output_priority]` from this machine's `config.toml` and hands it to
/// `host` (design D5). The read is the committed-config read the Snapclient
/// reread makes: only the GUI Client writes the table, and it sends the command
/// after the save. A config that cannot be read leaves the ranking the worker
/// holds in place, because an unreadable file is no evidence that it changed.
fn reread_priority(host: &dyn OutputDeviceHost) {
    match mbv_config::load_config() {
        Ok(config) => host.set_priority(config.output_priority.devices),
        Err(error) => tracing::warn!(
            name = "daemon.output_priority_config_load.failed",
            target = "daemon",
            error = %error,
            "failed to read the committed output priority; the worker keeps its ranking"
        ),
    }
}

/// Hands `host` the Snapclient match the committed config implies (design D7):
/// the `on` of the setting every supervisor path applies. A config that cannot
/// be read changes nothing: an unreadable file is no evidence that the
/// Snapclient stopped.
fn apply_committed_snapclient_match(host: &dyn OutputDeviceHost) {
    if let Some(on) = crate::snapclient::committed_match() {
        host.set_snapclient_match(on);
    }
}
