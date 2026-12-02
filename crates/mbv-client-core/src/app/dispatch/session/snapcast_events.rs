//! The Snapcast worker's event application and worker start
//! (`add-snapcast-service` design D3). The worker thread reports `Ready`,
//! `Inbound`, and `Lost` over the runtime channel; the drain in
//! `client_drains.rs` hands each event here. An event applies only while
//! the runtime's generation still matches the one the worker started at, so
//! a replaced or removed setup never mutates what came after it.
//!
//! Every notification may report a change another control client made — mbv
//! applies its own responses through the pending-request map — so the two
//! notifications a user must see flash a toast: a group moving to another
//! stream, and a Snapclient moving to another group. A change this client
//! asked for in flight flashes nothing: the runtime holds an `OwnChange`
//! for each outbound request that asks for one until its answer or the loss of the
//! connection. Nothing else flashes.

use mbv_core::service_runtime::ServiceState;
use mbv_snapcast::{
    Inbound, Notification, RpcId, SnapGroup, SnapServer, SnapcastEvent, Snapclient,
};

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::snapcast_intents::snapcast_slider_key;

impl App {
    /// Start the Snapcast worker for one server endpoint and record the
    /// token that names this start. The worker performs the handshake off
    /// the core thread and reports `Ready` or `Lost` over the event channel,
    /// every event carrying that token.
    pub(in crate::app) fn start_snapcast_worker(&mut self, host: &str, port: u16) {
        let tag = self.snapcast_runtime.record_worker_start();
        self.snapcast_runtime.sender = Some(mbv_snapcast::start(
            mbv_snapcast::ws_url(host, port),
            tag,
            self.snapcast_runtime.event_tx.clone(),
        ));
    }

    /// Service-independent startup: a saved setup starts its worker once,
    /// as the other Services start theirs after the attach. The runtime
    /// already began Connecting at construction; the worker's `Ready` or
    /// `Lost` moves it from there.
    pub(in crate::app) fn start_configured_snapcast_worker(&mut self) {
        if self.snapcast_runtime.sender.is_some() {
            return;
        }
        let setup = self.config.lock().unwrap().snapcast_setup.clone();
        let Some(setup) = setup else {
            return;
        };
        self.start_snapcast_worker(&setup.host, setup.port);
    }

    /// Apply one worker event, which carries the token of the worker start
    /// that reported it. An event from a replaced worker — a setup, removal,
    /// or cancellation moved the runtime on, or a new worker start took its
    /// place — drops untouched.
    pub(in crate::app) fn handle_snapcast_event(&mut self, tag: u64, event: SnapcastEvent) {
        if !self.snapcast_runtime.worker_events_current(tag) {
            tracing::debug!(name: "snapcast.stale_event_ignored", target: "snapcast", "ignored Snapcast worker event from a superseded generation");
            return;
        }
        match event {
            SnapcastEvent::Ready(state) => {
                self.snapcast_runtime.state = ServiceState::Ready;
                self.snapcast_runtime.snap_state = Some(state);
                // The setup is complete: the form a saved setup kept open
                // closes with it.
                self.close_snapcast_setup_form_when_ready();
            }
            // The worker reconnects itself; the held state is stale from
            // the loss on, so it drops here rather than at the next Ready.
            // The pending-request map and the coalescing sliders drop with
            // it: the worker restarts its connection, so no in-flight
            // request is ever answered, and a slider value that waited on
            // one must not go out against a state the next Ready replaces.
            SnapcastEvent::Lost(_) => {
                self.snapcast_runtime.state = ServiceState::Unavailable;
                self.snapcast_runtime.snap_state = None;
                self.snapcast_runtime.pending.clear();
                self.snapcast_runtime.own_changes.clear();
                self.snapcast_runtime.sliders = mbv_snapcast::Coalesced::new();
            }
            SnapcastEvent::Inbound(inbound) => self.apply_snapcast_inbound(inbound),
        }
    }

    fn apply_snapcast_inbound(&mut self, inbound: Inbound) {
        match inbound {
            Inbound::Response { id, result } => self.apply_snapcast_response(&id, &result),
            Inbound::Error { id, message, .. } => self.apply_snapcast_error(&id, &message),
            Inbound::Notification(notification) => self.apply_snapcast_notification(&notification),
        }
    }

    /// A response applies through the pending-request map entry its id
    /// names; an id no entry holds is not one of ours and is ignored.
    fn apply_snapcast_response(&mut self, id: &RpcId, result: &serde_json::Value) {
        let Some(key) = numeric_id(id) else {
            return;
        };
        let Some(pending) = self.snapcast_runtime.pending.remove(&key) else {
            return;
        };
        self.snapcast_runtime.forget_own_change(key);
        if let Some(state) = self.snapcast_runtime.snap_state.as_mut()
            && let Err(error) = state.apply_response(&pending, result)
        {
            tracing::warn!(
                name: "snapcast.response_application_failed",
                target: "snapcast",
                error = %error,
                "dropping Snapcast response whose payload does not fit its request"
            );
        }
        // The response answers the coalescing machine's in-flight request:
        // a newer slider value that waited pending goes out now.
        self.snapcast_slider_follow_up(&pending);
    }

    /// An error response removes its pending entry, leaves the held state
    /// untouched, and flashes the error. The entry names the failed action
    /// when it is still held; an error for an unknown id still flashes,
    /// because the server refused something the user asked for. A failed
    /// slider request also releases its coalescing slot: no response will
    /// ever answer it, so the next value for that key must go out instead of
    /// waiting behind it.
    fn apply_snapcast_error(&mut self, id: &RpcId, message: &str) {
        let key = numeric_id(id);
        let pending = key.and_then(|key| self.snapcast_runtime.pending.remove(&key));
        if let Some(key) = key {
            self.snapcast_runtime.forget_own_change(key);
        }
        let text = match pending {
            Some(pending) => {
                if let Some(key) = snapcast_slider_key(&pending) {
                    self.snapcast_runtime.sliders.abandon(&key);
                }
                format!("Snapcast {} failed: {message}", pending.method)
            }
            None => format!("Snapcast error: {message}"),
        };
        self.flash(text, ToastSeverity::Error);
    }

    fn apply_snapcast_notification(&mut self, notification: &Notification) {
        // The membership diff must be read before the application replaces
        // the held state; a group-stream toast reads its names after it.
        let moves = match notification {
            Notification::ServerOnUpdate { server } => self.membership_moves(server),
            _ => Vec::new(),
        };
        let stream_change = match notification {
            Notification::GroupOnStreamChanged { id, stream_id } => {
                Some((id.clone(), stream_id.clone()))
            }
            _ => None,
        };
        if let Some(state) = self.snapcast_runtime.snap_state.as_mut() {
            state.apply(notification);
        }
        if let Some((group_id, stream_id)) = stream_change
            && !self
                .snapcast_runtime
                .owns_stream_change(&group_id, &stream_id)
        {
            self.flash(
                format!(
                    "{} now plays {}",
                    self.snapcast_group_label(&group_id),
                    self.snapcast_stream_label(&stream_id)
                ),
                ToastSeverity::Neutral,
            );
        }
        for (client, group) in moves {
            self.flash(format!("{client} moved to {group}"), ToastSeverity::Neutral);
        }
    }

    /// The Snapclients a `Server.OnUpdate` moved between groups, as
    /// (client label, new group label) pairs. Only a client the held state
    /// already knew changed groups; a new arrival never "moved".
    fn membership_moves(&self, new_server: &SnapServer) -> Vec<(String, String)> {
        let Some(state) = self.snapcast_runtime.snap_state.as_ref() else {
            return Vec::new();
        };
        let mut moves = Vec::new();
        for group in &new_server.groups {
            for client in &group.clients {
                let old_group = state.server.groups.iter().find(|old| {
                    old.clients
                        .iter()
                        .any(|old_client| old_client.id == client.id)
                });
                if let Some(old_group) = old_group
                    && old_group.id != group.id
                    && !self.snapcast_runtime.owns_move(&client.id)
                {
                    moves.push((snapcast_client_label(client), snapcast_group_label(group)));
                }
            }
        }
        moves
    }

    /// The display label of the stream the held state knows, or the id the
    /// notification named. The Snapserver names a stream by its id, so the
    /// held stream is the display name; an id the state no longer holds falls
    /// back to the reported one.
    fn snapcast_stream_label(&self, stream_id: &str) -> String {
        let Some(state) = self.snapcast_runtime.snap_state.as_ref() else {
            return stream_id.to_owned();
        };
        state
            .server
            .streams
            .iter()
            .find(|stream| stream.id == stream_id)
            .map_or_else(|| stream_id.to_owned(), |stream| stream.id.clone())
    }

    /// The display label of the group the held state knows, or its id.
    fn snapcast_group_label(&self, group_id: &str) -> String {
        let Some(state) = self.snapcast_runtime.snap_state.as_ref() else {
            return group_id.to_owned();
        };
        state
            .server
            .groups
            .iter()
            .find(|group| group.id == group_id)
            .map_or_else(|| group_id.to_owned(), snapcast_group_label)
    }
}

/// The numeric id a response carries, as the pending map keys it. mbv never
/// sends a string or null id, so such a response is never one of ours.
fn numeric_id(id: &RpcId) -> Option<u64> {
    match id {
        RpcId::Number(value) => u64::try_from(*value).ok(),
        _ => None,
    }
}

/// The label a toast gives one Snapclient: its configured name, its host
/// name, or its id.
fn snapcast_client_label(client: &Snapclient) -> String {
    if let Some(config) = &client.config
        && !config.name.is_empty()
    {
        return config.name.clone();
    }
    if let Some(host) = &client.host
        && let Some(name) = &host.name
        && !name.is_empty()
    {
        return name.clone();
    }
    client.id.clone()
}

/// The label a toast gives one group: its name, or its id.
fn snapcast_group_label(group: &SnapGroup) -> String {
    match &group.name {
        Some(name) if !name.is_empty() => name.clone(),
        _ => group.id.clone(),
    }
}
