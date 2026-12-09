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

use crate::app::App;
use mbv_core::service_runtime::ServiceState;
use mbv_snapcast::{
    GroupVolumeTarget, PendingRequest, RpcRequest, SnapGroup, SnapState, Snapclient,
    StreamControlCommand,
};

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
        if self.snapcast_client(id).is_none() {
            return;
        }
        let key = (id.to_owned(), "volume");
        if let Some(value) = self.snapcast_runtime.sliders.submit(key, percent) {
            self.send_snapcast_volume(id, value);
        }
    }

    /// Flip one Snapclient's mute. A toggle is one shot, not a slider
    /// value, so it never enters the coalescing machine — but while a drag
    /// is in flight the held state's percent is stale (the server applies
    /// the toggle after the drag), so the toggle carries the machine's
    /// effective value for the volume key when one is held, and the held
    /// state's percent otherwise. The request is unmarked
    /// ([`RpcRequest::coalesced`]), so its response or error releases no
    /// coalescing slot and never disturbs the drag's pending value.
    pub fn snapcast_toggle_client_mute(&mut self, id: &str) {
        let Some((muted, held_percent)) = self.snapcast_client(id).and_then(client_volume) else {
            return;
        };
        let percent = self
            .snapcast_runtime
            .sliders
            .effective(&(id.to_owned(), "volume"))
            .unwrap_or(held_percent);
        let request = self
            .snapcast_runtime
            .rpc
            .client_set_volume(id, !muted, percent);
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
            mbv_snapcast::scaled_group_volume(group, percent)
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
            let request = self
                .snapcast_runtime
                .rpc
                .client_set_latency(id, value)
                .coalesced("latency");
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
        self.snapcast_runtime.gate.state == ServiceState::Ready
            && self.snapcast_runtime.sender.is_some()
            && self.snapcast_runtime.snap_state.is_some()
    }

    /// The Snapclient the held state knows under `id`, wherever its group
    /// holds it. `None` when the runtime is not Ready or the id is unknown.
    fn snapcast_client(&self, id: &str) -> Option<&Snapclient> {
        if !self.snapcast_ready() {
            return None;
        }
        self.snapcast_runtime
            .snap_state
            .as_ref()
            .and_then(|state| find_client(state, id))
    }

    /// The group the held state knows under `id`. `None` when the runtime
    /// is not Ready or the id is unknown.
    fn snapcast_group(&self, group_id: &str) -> Option<&SnapGroup> {
        if !self.snapcast_ready() {
            return None;
        }
        self.snapcast_runtime.snap_state.as_ref().and_then(|state| {
            state
                .server
                .groups
                .iter()
                .find(|group| group.id == group_id)
        })
    }

    /// Build one `Client.SetVolume` for a coalesced slider value: the
    /// percent is the machine's value, the mute is the Snapclient's
    /// current one carried unchanged, and the request is marked as the one
    /// the machine's volume slot waits on.
    fn snapcast_volume_request(&mut self, target: &GroupVolumeTarget, percent: i64) -> RpcRequest {
        self.snapcast_runtime
            .rpc
            .client_set_volume(&target.client_id, target.muted, percent)
            .coalesced("volume")
    }

    /// Send one coalesced volume value for one Snapclient, reading its mute
    /// when it sends: the held state's flag, or — while a mute toggle for
    /// this Snapclient is still in flight — the toggle's own flag, which is
    /// the user's freshest mute intent. The held state learns a toggle's
    /// flag only when the toggle's response lands, so a value sent before
    /// that would carry the pre-toggle mute and revert it on the server. A
    /// Snapclient that left the state mid-drag, or one the server reports
    /// no volume for, drops the value: sending would build `muted: false`
    /// out of nothing and could silently unmute the Snapclient. The dropped
    /// value's slot abandons too — no request went out, so no response will
    /// ever release it.
    fn send_snapcast_volume(&mut self, id: &str, percent: i64) {
        let Some((held_muted, _)) = self.snapcast_client(id).and_then(client_volume) else {
            self.snapcast_runtime
                .sliders
                .abandon(&(id.to_owned(), "volume"));
            return;
        };
        // The coalescing machine holds at most one volume request per
        // Snapclient in flight, and every coalesced one is marked, so an
        // unmarked `Client.SetVolume` naming this Snapclient can only be
        // the one-shot mute toggle. More than one toggle can be in flight
        // (each drag's follow-up can ride behind one), and a HashMap's
        // iteration order would make the flag arbitrary, so the lookup takes
        // the greatest pending id: the ids are monotonic, and the greatest
        // in-flight toggle is the user's freshest mute intent — the same
        // one the server applies last.
        let muted = self
            .snapcast_runtime
            .pending
            .iter()
            .filter(|(_, pending)| {
                pending.slider.is_none()
                    && pending.method == "Client.SetVolume"
                    && pending.volume_muted.is_some()
                    && pending.ids.iter().any(|named| named == id)
            })
            .max_by_key(|(sent_id, _)| **sent_id)
            .and_then(|(_, pending)| pending.volume_muted)
            .unwrap_or(held_muted);
        let request = self
            .snapcast_runtime
            .rpc
            .client_set_volume(id, muted, percent)
            .coalesced("volume");
        self.send_snapcast_request(&request);
    }

    /// Send one built request and, when the worker took it, record it in
    /// the pending map so the response can apply to the held state. A frame
    /// the worker did not take — a full queue, or a closed channel — never
    /// reaches the wire, so no response will ever answer it: its pending
    /// entry stays unrecorded and its coalescing slot abandons, so the next
    /// value for that key goes out instead of waiting behind a request that
    /// has ended (PR 1091 review, 2026-12-03).
    fn send_snapcast_request(&mut self, request: &RpcRequest) {
        let queued = match &self.snapcast_runtime.sender {
            Some(sender) => sender.send(request),
            None => false,
        };
        if queued {
            self.record_sent(request);
        } else {
            self.abandon_unsent(request);
        }
    }

    /// Send several built requests as one batch frame and, when the worker
    /// took it, record each in the pending map; a single request goes out as
    /// its own frame. The Snapserver answers a batch per request, so the
    /// pending map keys them individually either way. A frame the worker did
    /// not take drops every request it carried, as
    /// [`Self::send_snapcast_request`] drops a single one.
    fn send_snapcast_batch(&mut self, requests: &[RpcRequest]) {
        let queued = match (&self.snapcast_runtime.sender, requests) {
            (Some(_), []) => true,
            (Some(sender), [request]) => sender.send(request),
            (Some(sender), _) => sender.send_batch(requests),
            (None, _) => false,
        };
        for request in requests {
            if queued {
                self.record_sent(request);
            } else {
                self.abandon_unsent(request);
            }
        }
    }

    /// Release the coalescing slot one request would have held: no frame
    /// went out, so no response will ever release the slot, and the key's
    /// next value must go out instead of waiting behind it.
    fn abandon_unsent(&mut self, request: &RpcRequest) {
        if let Some((id, property)) = snapcast_slider_key(&PendingRequest::of(request)) {
            self.snapcast_runtime.sliders.abandon(&(id, property));
        }
    }

    /// Record one sent request in the pending map.
    fn record_sent(&mut self, request: &RpcRequest) {
        self.snapcast_runtime
            .pending
            .insert(request.id(), PendingRequest::of(request));
    }

    /// The coalesced follow-up a slider response releases (design D3): when
    /// the response to the in-flight request arrives and a newer value
    /// waited pending, the pending value goes out now. `None` — no slot, no
    /// pending value, or the drag ended on the value already sent — sends
    /// nothing. A Snapclient that left the held state between the drag and
    /// the send drops its value, and its slot abandons — no request went
    /// out, so no response will ever release it.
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
            if self.snapcast_client(&id).is_none() {
                self.snapcast_runtime.sliders.abandon(&key);
                return;
            }
            let request = self
                .snapcast_runtime
                .rpc
                .client_set_latency(&id, value)
                .coalesced("latency");
            self.send_snapcast_request(&request);
        }
    }
}

/// The coalescing key one slider request answers for: its first target and
/// the property the request was marked with
/// ([`RpcRequest::coalesced`]). `None` for every unmarked request — a
/// one-shot mute toggle, rename, or move — whose response or error must
/// release no coalescing slot.
pub(in crate::app) fn snapcast_slider_key(
    pending: &PendingRequest,
) -> Option<(String, &'static str)> {
    Some((pending.ids.first()?.clone(), pending.slider?))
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

/// One Snapclient's mute flag and volume percent, `None` while the server
/// reports no volume for it.
fn client_volume(client: &Snapclient) -> Option<(bool, i64)> {
    let volume = client.config.as_ref()?.volume.as_ref()?;
    Some((volume.muted, volume.percent))
}
