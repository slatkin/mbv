//! The Snapcast user intents (`add-snapcast-service` design D3): each `pub`
//! method on [`App`] builds its request through `mbv_snapcast::rpc`, sends
//! it through the runtime's sender, and records it in the runtime's pending
//! map so the response can apply to the held state. Nothing is sent when
//! the runtime is not Ready, and a method that names an id the held state
//! does not know is a no-op.
//!
//! Volume sliders and latency run through the runtime's coalescing machine:
//! per Snapclient and property at most one request is in flight and one
//! value waits pending. A group volume slider decomposes into its member
//! Snapclients through the proportional planner, so its coalescing keys are
//! the same per-Snapclient ones. When the matching response arrives, the
//! drain in `snapcast_events.rs` sends the pending value if it differs.

use mbv_core::service_runtime::ServiceState;
use mbv_snapcast::{
    GroupVolumeTarget, PendingRequest, RpcRequest, SnapGroup, SnapState, Snapclient,
    StreamControlCommand,
};
use mbv_ui_model::confirm::ConfirmAction;
use mbv_ui_model::confirm::ConfirmModal;

use crate::app::App;

/// Where a Snapclient move goes: into one existing group, or into a group
/// of each Snapclient's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapcastMoveTarget {
    /// The id of the group every named Snapclient joins.
    Group(String),
    /// Each named Snapclient leaves its group for one of its own.
    OwnGroup,
}

impl App {
    /// Set one Snapclient's volume percent, coalesced for slider drags.
    pub fn snapcast_set_client_volume(&mut self, id: &str, percent: i64) {
        let percent = percent.clamp(0, 100);
        let Some(_client) = self.snapcast_client(id) else {
            return;
        };
        let key = (id.to_owned(), "volume");
        if let Some(value) = self.snapcast_runtime.sliders.submit(key, percent) {
            self.send_snapcast_volume(id, value);
        }
    }

    /// Flip one Snapclient's mute, carrying its current percent unchanged.
    /// A toggle is one shot, not a slider value, so it never enters the
    /// coalescing machine.
    pub fn snapcast_toggle_client_mute(&mut self, id: &str) {
        let Some(client) = self.snapcast_client(id) else {
            return;
        };
        let Some(volume) = client
            .config
            .as_ref()
            .and_then(|config| config.volume.as_ref())
        else {
            return;
        };
        let request =
            self.snapcast_runtime
                .rpc
                .client_set_volume(id, !volume.muted, volume.percent);
        self.send_snapcast_request(&request);
    }

    /// Move one group's volume to `percent`, keeping each member's relative
    /// position: the proportional planner answers each member's target, and
    /// each target enters the coalescing machine under its Snapclient's
    /// volume key. The targets that may go out now leave as one batch of
    /// `Client.SetVolume`, each carrying its Snapclient's current `muted`
    /// unchanged.
    pub fn snapcast_set_group_volume(&mut self, group_id: &str, percent: i64) {
        let percent = percent.clamp(0, 100);
        let targets = {
            let Some(group) = self.snapcast_group(group_id) else {
                return;
            };
            mbv_snapcast::scaled_group_volume(&group, percent)
        };
        let mut requests = Vec::new();
        for target in targets {
            let key = (target.client_id.clone(), "volume");
            if let Some(value) = self.snapcast_runtime.sliders.submit(key, target.percent) {
                requests.push(self.snapcast_volume_request(&target, value));
            }
        }
        self.send_snapcast_batch(&requests);
    }

    /// Flip one group's mute.
    pub fn snapcast_toggle_group_mute(&mut self, group_id: &str) {
        let muted = {
            let Some(group) = self.snapcast_group(group_id) else {
                return;
            };
            group.muted.unwrap_or(false)
        };
        let request = self.snapcast_runtime.rpc.group_set_mute(group_id, !muted);
        self.send_snapcast_request(&request);
    }

    /// Move one group to another stream.
    pub fn snapcast_set_group_stream(&mut self, group_id: &str, stream_id: &str) {
        if self.snapcast_group(group_id).is_none() {
            return;
        }
        let request = self
            .snapcast_runtime
            .rpc
            .group_set_stream(group_id, stream_id);
        self.send_snapcast_request(&request);
    }

    /// Rename one Snapclient.
    pub fn snapcast_rename_client(&mut self, id: &str, name: &str) {
        if self.snapcast_client(id).is_none() {
            return;
        }
        let request = self.snapcast_runtime.rpc.client_set_name(id, name);
        self.send_snapcast_request(&request);
    }

    /// Rename one group.
    pub fn snapcast_rename_group(&mut self, group_id: &str, name: &str) {
        if self.snapcast_group(group_id).is_none() {
            return;
        }
        let request = self.snapcast_runtime.rpc.group_set_name(group_id, name);
        self.send_snapcast_request(&request);
    }

    /// Set one Snapclient's latency in milliseconds, clamped at zero or
    /// above, coalesced for slider drags.
    pub fn snapcast_set_client_latency(&mut self, id: &str, ms: i64) {
        let ms = ms.max(0);
        if self.snapcast_client(id).is_none() {
            return;
        }
        let key = (id.to_owned(), "latency");
        if let Some(value) = self.snapcast_runtime.sliders.submit(key, ms) {
            let request = self.snapcast_runtime.rpc.client_set_latency(id, value);
            self.send_snapcast_request(&request);
        }
    }

    /// Move several Snapclients into one target group or into groups of
    /// their own, as the regroup planners answer. Each planner's request is
    /// a full member-list rewrite, so one request per affected group covers
    /// the whole move.
    pub fn snapcast_move_clients(&mut self, ids: &[String], target: &SnapcastMoveTarget) {
        if !self.snapcast_ready() {
            return;
        }
        let requests = {
            let Some(state) = self.snapcast_runtime.snap_state.as_ref() else {
                return;
            };
            let mut requests = Vec::new();
            match &target {
                SnapcastMoveTarget::Group(group_id) => {
                    if let Some(request) = mbv_snapcast::move_clients_into_group(
                        &mut self.snapcast_runtime.rpc,
                        state,
                        ids,
                        group_id,
                    ) {
                        requests.push(request);
                    }
                }
                SnapcastMoveTarget::OwnGroup => {
                    requests.extend(mbv_snapcast::move_clients_to_own_groups(
                        &mut self.snapcast_runtime.rpc,
                        state,
                        ids,
                    ));
                }
            }
            requests
        };
        self.send_snapcast_batch(&requests);
    }

    /// Raise the Snapclient-removal confirmation. Only an offline
    /// Snapclient can leave the server, so a connected or unknown one never
    /// asks. Confirming sends `Server.DeleteClient` (see
    /// `input/confirm_keys.rs`).
    pub fn snapcast_delete_client(&mut self, id: &str) {
        let Some(client) = self.snapcast_client(id) else {
            return;
        };
        if client.connected != Some(false) {
            return;
        }
        let label = self
            .snapcast_view()
            .offline_clients
            .iter()
            .find(|view| view.id == id)
            .map_or_else(|| id.to_owned(), |view| view.name.clone());
        self.ask_confirm(ConfirmModal::two_button(
            format!("Remove Snapclient {label} from the server?"),
            "Confirm",
            "Cancel",
            ConfirmAction::DeleteSnapcastClient(id.to_owned()),
        ));
    }

    /// The confirmed Snapclient removal: `Server.DeleteClient` for one
    /// offline Snapclient.
    pub(in crate::app) fn snapcast_delete_client_confirmed(&mut self, id: &str) {
        let Some(client) = self.snapcast_client(id) else {
            return;
        };
        if client.connected != Some(false) {
            return;
        }
        let request = self.snapcast_runtime.rpc.server_delete_client(id);
        self.send_snapcast_request(&request);
    }

    /// One playback command for one stream. The command applies only when
    /// the stream's properties allow it; the projection hides the control
    /// otherwise, and the server refuses what it cannot do.
    pub fn snapcast_stream_control(&mut self, stream_id: &str, command: StreamControlCommand) {
        if !self.snapcast_ready() {
            return;
        }
        let known = self
            .snapcast_runtime
            .snap_state
            .as_ref()
            .is_some_and(|state| {
                state
                    .server
                    .streams
                    .iter()
                    .any(|stream| stream.id == stream_id)
            });
        if !known {
            return;
        }
        let request = self.snapcast_runtime.rpc.stream_control(stream_id, command);
        self.send_snapcast_request(&request);
    }

    /// Whether Snapcast requests may go out: the Service is Ready, the
    /// worker's sender is up, and the held state is present.
    fn snapcast_ready(&self) -> bool {
        self.snapcast_runtime.state == ServiceState::Ready
            && self.snapcast_runtime.sender.is_some()
            && self.snapcast_runtime.snap_state.is_some()
    }

    /// The Snapclient the held state knows under `id`, wherever its group
    /// holds it. `None` when the runtime is not Ready or the id is unknown.
    fn snapcast_client(&self, id: &str) -> Option<Snapclient> {
        if !self.snapcast_ready() {
            return None;
        }
        self.snapcast_runtime
            .snap_state
            .as_ref()
            .and_then(|state| find_client(state, id))
            .cloned()
    }

    /// The group the held state knows under `id`. `None` when the runtime
    /// is not Ready or the id is unknown.
    fn snapcast_group(&self, group_id: &str) -> Option<SnapGroup> {
        if !self.snapcast_ready() {
            return None;
        }
        self.snapcast_runtime
            .snap_state
            .as_ref()
            .and_then(|state| {
                state
                    .server
                    .groups
                    .iter()
                    .find(|group| group.id == group_id)
            })
            .cloned()
    }

    /// Build one `Client.SetVolume` for a coalesced slider value: the
    /// percent is the machine's value, the mute is the Snapclient's
    /// current one carried unchanged.
    fn snapcast_volume_request(&mut self, target: &GroupVolumeTarget, percent: i64) -> RpcRequest {
        self.snapcast_runtime
            .rpc
            .client_set_volume(&target.client_id, target.muted, percent)
    }

    /// Send one coalesced volume value for one Snapclient, reading its
    /// current mute from the held state. A Snapclient that left the state
    /// mid-drag drops the value.
    fn send_snapcast_volume(&mut self, id: &str, percent: i64) {
        let muted = self
            .snapcast_client(id)
            .and_then(|client| client.config)
            .and_then(|config| config.volume)
            .is_some_and(|volume| volume.muted);
        let request = self
            .snapcast_runtime
            .rpc
            .client_set_volume(id, muted, percent);
        self.send_snapcast_request(&request);
    }

    /// Send one built request, record it in the pending map, and remember any
    /// toast-worthy change it asks for, so its own notification flashes no
    /// toast.
    fn send_snapcast_request(&mut self, request: &RpcRequest) {
        if let Some(sender) = &self.snapcast_runtime.sender {
            sender.send(request);
        }
        self.snapcast_runtime.record_own_change(request);
        self.snapcast_runtime
            .pending
            .insert(request.id(), PendingRequest::of(request));
    }

    /// Send several built requests as one batch frame and record each in
    /// the pending map; a single request goes out as its own frame. The
    /// Snapserver answers a batch per request, so the pending map keys them
    /// individually either way.
    fn send_snapcast_batch(&mut self, requests: &[RpcRequest]) {
        if requests.is_empty() {
            return;
        }
        if let [request] = requests {
            self.send_snapcast_request(request);
            return;
        }
        if let Some(sender) = &self.snapcast_runtime.sender {
            sender.send_batch(requests);
        }
        for request in requests {
            self.snapcast_runtime.record_own_change(request);
            self.snapcast_runtime
                .pending
                .insert(request.id(), PendingRequest::of(request));
        }
    }

    /// The coalesced follow-up a slider response releases (design D3): when
    /// the response to the in-flight request arrives and a newer value
    /// waited pending, the pending value goes out now. `None` — no slot, no
    /// pending value, or the drag ended on the value already sent — sends
    /// nothing.
    pub(in crate::app) fn snapcast_slider_follow_up(&mut self, pending: &PendingRequest) {
        let Some((id, property)) = snapcast_slider_key(pending) else {
            return;
        };
        let key = (id.clone(), property);
        let Some(value) = self.snapcast_runtime.sliders.responded(&key) else {
            return;
        };
        if property == "volume" {
            self.send_snapcast_volume(&id, value);
        } else {
            let request = self.snapcast_runtime.rpc.client_set_latency(&id, value);
            self.send_snapcast_request(&request);
        }
    }
}

/// The coalescing key one slider request answers for: its first target and
/// the property its method sets. `None` for every other request, which holds
/// no coalescing slot.
pub(in crate::app) fn snapcast_slider_key(
    pending: &PendingRequest,
) -> Option<(String, &'static str)> {
    let property = match pending.method {
        "Client.SetVolume" => "volume",
        "Client.SetLatency" => "latency",
        _ => return None,
    };
    Some((pending.ids.first()?.clone(), property))
}

/// The Snapclient the state knows under `id`, wherever its group holds it.
fn find_client<'a>(state: &'a SnapState, id: &str) -> Option<&'a Snapclient> {
    state
        .server
        .groups
        .iter()
        .flat_map(|group| group.clients.iter())
        .find(|client| client.id == id)
}
