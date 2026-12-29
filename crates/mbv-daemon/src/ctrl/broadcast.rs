//! Fan-out of ctrl events to the connected peers: who receives what, and the
//! drop-on-failed-send rule that keeps a dead writer out of the registry.
//!
//! Split from `ctrl.rs` so the registry stays under the file-length bound; the
//! methods reach the registry's own fields, which its submodules share.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use mbv_ctrl::{CtrlEvent, DisconnectReason};
use mbv_queue::NamedQueueId;

use super::{
    CtrlClient, CtrlClientId, CtrlClients, CtrlOutbound, QueueTransport, output_state_for_peer,
    send_to, serialize_ctrl_event,
};

impl CtrlClients {
    /// Sends `event` to connection `id`. `false` when no such connection is
    /// attached or its writer thread is gone, so a caller that must answer for
    /// delivery can tell a queued request from a lost one.
    pub(crate) fn send_to_client(&self, id: CtrlClientId, event: &CtrlEvent) -> bool {
        let Some(client) = self.connection.iter().find(|client| client.id == id) else {
            return false;
        };
        send_to(&client.tx, event)
    }

    /// Broadcast `json` to all connected ctrl clients. Removes any client
    /// whose channel has failed (broken pipe / disconnected).
    pub(crate) fn broadcast_to_all(&mut self, json: &str) {
        self.retain_clients(|client| {
            client
                .tx
                .send(CtrlOutbound::Event(json.to_string()))
                .is_ok()
        });
    }

    /// Broadcasts a unified-queue state event gated per client, excluding
    /// `except` when provided: `json_for` projects the event for one peer's
    /// negotiated queue transports ([`QueueTransport`]). A `None` projection
    /// skips that peer. Callers memoize the serialization so each distinct
    /// transport combination serializes once.
    ///
    /// Mirrors `broadcast_to_all`'s drop-on-failed-send behavior.
    pub(crate) fn broadcast_state_gated(
        &mut self,
        mut json_for: impl FnMut(QueueTransport) -> Option<String>,
        except: Option<CtrlClientId>,
    ) {
        self.retain_clients(|client| {
            if except == Some(client.id) {
                return true;
            }
            let Some(json) = json_for(client.capabilities.queue_transport) else {
                return true;
            };
            client.tx.send(CtrlOutbound::Event(json)).is_ok()
        });
    }

    /// Sends redacted Audiobookshelf progress `json` only to clients that
    /// advertised `abs-progress` at Hello. Peers lacking the capability are
    /// silently skipped (not dropped) — mirrors `broadcast_state_gated`'s
    /// drop-on-failed-send semantics for the peers that do receive it.
    pub(crate) fn broadcast_progress_gated(&mut self, json: &str) {
        self.broadcast_gated(json, |client| client.abs_progress);
    }

    /// Sends redacted Audiobookshelf book progress `json` only to clients
    /// that advertised `abs-book-progress` at Hello.
    pub(crate) fn broadcast_book_progress_gated(&mut self, json: &str) {
        self.broadcast_gated(json, |client| client.abs_book_progress);
    }

    /// Sends the playback-output state only to clients that negotiated
    /// `playback-output` at Hello (cast-owner-output design D3). A peer that
    /// did not negotiate `emby-session-output` receives `Local` in its place
    /// (emby-session-owner-output design D3), so it never keeps a stale Cast
    /// state. Peers lacking `playback-output` are silently skipped, mirroring
    /// `broadcast_progress_gated`.
    pub(crate) fn broadcast_playback_output_gated(&mut self, state: &mbv_ctrl::OutputState) {
        self.retain_clients(|client| {
            if !client.capabilities.playback_output {
                return true;
            }
            let state = output_state_for_peer(state, client.capabilities.emby_session_output);
            let Some(json) = serialize_ctrl_event(&CtrlEvent::PlaybackOutput(state)) else {
                return true;
            };
            client.tx.send(CtrlOutbound::Event(json)).is_ok()
        });
    }

    /// Sends `json` to each client `wants` admits. Clients it rejects keep
    /// their connection and get nothing.
    pub(super) fn broadcast_gated(&mut self, json: &str, wants: impl Fn(&CtrlClient) -> bool) {
        self.retain_clients(|client| {
            if !wants(client) {
                return true;
            }
            client
                .tx
                .send(CtrlOutbound::Event(json.to_string()))
                .is_ok()
        });
    }

    /// Sends one resting queue's snapshot to the connections that show it,
    /// except `except`: `json_for` projects the event for one peer's negotiated
    /// queue transports, and a `None` projection skips that peer (gui-named-queues
    /// design D3). A peer that did not negotiate `named-queues`, or shows another
    /// queue, gets nothing. Mirrors `broadcast_state_gated`'s drop-on-failed-send
    /// behavior.
    pub(crate) fn broadcast_named_queue_snapshot(
        &mut self,
        queue: NamedQueueId,
        except: Option<CtrlClientId>,
        mut json_for: impl FnMut(QueueTransport) -> Option<String>,
    ) {
        self.retain_clients(|client| {
            if except == Some(client.id)
                || !client.capabilities.named_queues.is_supported()
                || client.shows_named_queue != Some(queue)
            {
                return true;
            }
            let Some(json) = json_for(client.capabilities.queue_transport) else {
                return true;
            };
            client.tx.send(CtrlOutbound::Event(json)).is_ok()
        });
    }

    /// Sends `json` to every connection that negotiated `named-queues`. A peer
    /// without the capability keeps its connection and receives nothing
    /// (gui-named-queues design D3: a Client without the capability receives
    /// nothing new).
    pub(crate) fn broadcast_named_queue_event(&mut self, json: &str) {
        self.broadcast_gated(json, |client| {
            client.capabilities.named_queues.is_supported()
        });
    }

    /// Broadcast a `Disconnected` notification to all connected ctrl clients
    /// without closing their connections. Used for Emby remote authority
    /// transitions — clients observe the authority change but stay connected.
    pub(crate) fn notify_disconnected_all(&self, reason: DisconnectReason) {
        for client in &self.connection {
            send_to(&client.tx, &CtrlEvent::Disconnected { reason });
        }
    }

    /// Wait until every currently connected writer has drained the events
    /// queued before its barrier. A single deadline bounds the whole client
    /// set; a broken or non-reading socket must not hold daemon shutdown
    /// forever.
    pub(crate) fn flush_writers(&self, timeout: Duration) {
        let acks: Vec<_> = self
            .connection
            .iter()
            .filter_map(|client| {
                let (ack_tx, ack_rx) = mpsc::channel();
                client
                    .tx
                    .send(CtrlOutbound::Flush(ack_tx))
                    .ok()
                    .map(|()| ack_rx)
            })
            .collect();
        let deadline = Instant::now() + timeout;
        for ack_rx in acks {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let _ = ack_rx.recv_timeout(remaining);
        }
    }
}
