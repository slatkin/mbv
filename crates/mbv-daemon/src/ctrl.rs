//! Ctrl transport registry shared by the daemon event-loop modules.

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mbv_ctrl::{AttachedClients, AttachedClientsCell, CtrlEvent, DisconnectReason};
use mbv_queue::NamedQueueId;

pub(crate) type CtrlClientId = u64;
pub(crate) type CtrlSender = mpsc::Sender<CtrlOutbound>;

pub(crate) enum CtrlOutbound {
    Event(String),
    /// Writer-thread barrier used during daemon shutdown. The ack is sent
    /// only after all earlier events have been written and flushed to the
    /// socket, so process exit cannot discard a queued shutdown notice.
    Flush(mpsc::Sender<()>),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum AuthorityHolder {
    #[default]
    None,
    Ctrl,
    EmbyRemote,
}

#[derive(Default)]
pub(crate) struct CtrlClients {
    next_id: CtrlClientId,
    connection: Vec<CtrlClient>,
    held_client: bool,
    merged_tx: Option<mpsc::Sender<crate::DaemonEvent>>,
    pub(crate) shutting_down: bool,
    pub(crate) authority: AuthorityHolder,
    /// Shared with the [`DaemonPlayerHandle`](crate::DaemonPlayerHandle) so
    /// the Tray can read which local Clients are attached without touching
    /// the registry. Refreshed on connect and disconnect (design D1).
    attached_clients: Arc<AttachedClientsCell>,
    /// The one-shot admission token of a Pin swap waiting for its
    /// replacement (tray-pin-swap design D4), shared with the
    /// [`PinSwapState`](crate::event_loop::PinSwapState) machine, which
    /// publishes and clears it; the admission path consumes it.
    pending_swap: Arc<crate::PendingSwapToken>,
}

/// Which role a ctrl connection plays, classified from its Hello
/// (tray-pin-swap design D7). `Client` is a full TUI; the two admin roles
/// are restricted single-command connections that keep the admin admission
/// and registry rules — never a driver, never held, never a Pin target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CtrlConnectionRole {
    Client,
    ServiceSetupAdmin,
    OwnerAction,
}

/// Transport identity for a ctrl client connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtrlTransport {
    /// Local Unix socket listener.
    Local,
    /// TCP listener.
    Tcp,
}

/// Which swap-capable surface a ctrl client runs on, derived at Hello from
/// the `pin-swap` and `pinned-surface` capabilities (tray-pin-swap design
/// D2, as amended: a pinned Client is a Pinned target even without
/// `pin-swap`). Only a Terminal target requires `pin-swap`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SwapSurface {
    Terminal,
    Pinned,
}

/// Which `QueueItem` kinds a ctrl peer transports in unified-queue
/// commands, snapshots, and broadcasts, each independently negotiated at
/// Hello (`abs-queue` for Audiobookshelf episodes, `abs-book-queue` for
/// books, `twitch-queue` for Twitch; spec *Twitch item transport is
/// additively negotiated*). Gates transport in both directions: the slots
/// the Owner sends and the items a peer submits.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub(crate) struct QueueTransport {
    pub(crate) abs_episode: bool,
    pub(crate) abs_book: bool,
    pub(crate) twitch: bool,
}

/// Whether one Hello advertised `named-queues` (gui-named-queues design D3).
/// The capability is a state, not a trailing flag: a peer either holds several
/// Named queues and reads the `NamedQueue*` events, or it holds one queue and
/// receives no Named-queue event at all.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum NamedQueues {
    /// The peer did not advertise `named-queues`.
    #[default]
    Unsupported,
    /// The peer advertised `named-queues`.
    Supported,
}

impl NamedQueues {
    /// The capability a Hello advertised.
    pub(crate) fn of(advertised: bool) -> Self {
        if advertised {
            Self::Supported
        } else {
            Self::Unsupported
        }
    }

    /// Whether this peer reads the Named-queue events.
    pub(crate) fn is_supported(self) -> bool {
        self == Self::Supported
    }
}

/// The optional per-peer capabilities negotiated at Hello beyond the
/// Audiobookshelf progress pair, each independently advertised (see the
/// `CTRL_CAP_*` docs): owner-queue source updates, the playback-output
/// surfaces, Named queues, and the per-item-kind queue transports
/// ([`QueueTransport`]).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct PeerHelloCapabilities {
    pub(crate) owner_queue_source_update: bool,
    pub(crate) playback_output: bool,
    pub(crate) emby_session_output: bool,
    /// The Named-queue capability the peer advertised (design D3). A peer
    /// without it never receives one of those events.
    pub(crate) named_queues: NamedQueues,
    pub(crate) queue_transport: QueueTransport,
    /// The `pinned-window` capability the peer advertised (add-gui-pin-window
    /// D12). Only such a peer may report its window pinned.
    pub(crate) pinned_window: PinnedWindow,
}

/// Whether one Hello advertised `pinned-window` (add-gui-pin-window D12). A
/// state rather than a bool, like [`NamedQueues`], keeps
/// [`PeerHelloCapabilities`] under the excessive-bools lint.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum PinnedWindow {
    /// The peer did not advertise `pinned-window`.
    #[default]
    Unsupported,
    /// The peer advertised `pinned-window`.
    Supported,
}

impl PinnedWindow {
    /// The capability a Hello advertised.
    pub(crate) fn of(advertised: bool) -> Self {
        if advertised {
            Self::Supported
        } else {
            Self::Unsupported
        }
    }

    /// Whether this peer may report its window pinned.
    pub(crate) fn is_supported(self) -> bool {
        self == Self::Supported
    }
}

/// The pinned surface the pinned-panel toggle reaches (add-gui-pin-window
/// D12): the newest attached one of either kind.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PinnedSurfaceTarget {
    /// A GUI Client that reported its window pinned; it receives
    /// `CtrlEvent::TogglePinnedWindow`.
    Window(CtrlClientId),
    /// A pinned TUI panel; the Owner runs the toggle hook.
    Panel,
}

struct CtrlClient {
    id: CtrlClientId,
    tx: CtrlSender,
    transport: CtrlTransport,
    /// Capabilities advertised by this peer at Hello.
    abs_progress: bool,
    abs_book_progress: bool,
    capabilities: PeerHelloCapabilities,
    /// The resting Named queue this connection shows, kept current by its own
    /// `CtrlCmd::NamedQueueShow` (gui-named-queues design D3). It lives with
    /// the connection, so it ends with the connection; `None` while the peer
    /// shows the current queue.
    shows_named_queue: Option<NamedQueueId>,
    role: CtrlConnectionRole,
    swap_surface: Option<SwapSurface>,
    /// The pinned state this connection last reported with
    /// `CtrlCmd::ReportPinnedWindow` (add-gui-pin-window D12). It lives with
    /// the connection, so it ends with it. It is not `swap_surface`: Pin swap
    /// never reads it.
    pinned_window_reported: bool,
}

pub(crate) type ClientRegistry = Arc<Mutex<CtrlClients>>;

/// Send an event to a single ctrl-socket client, rather than every connected
/// TUI. Used for per-request responses like a command rejection (#90).
pub(crate) fn send_to(client: &CtrlSender, event: &CtrlEvent) {
    if let Some(json) = serialize_ctrl_event(event) {
        let _ = client.send(CtrlOutbound::Event(json));
    }
}

/// Shared by `broadcast` and `send_to` so both go through one serialization
/// path instead of repeating `serde_json::to_string(event).ok()` inline.
pub(crate) fn serialize_ctrl_event(event: &CtrlEvent) -> Option<String> {
    serde_json::to_string(event).ok()
}

/// The output state a peer receives (emby-session-owner-output design D3): a
/// peer that did not negotiate `emby-session-output` sees `Local` instead of
/// an Emby Session output, so an older Client never holds a state its wire
/// shape cannot carry.
pub(crate) fn output_state_for_peer(
    state: &mbv_ctrl::OutputState,
    supports_emby_session_output: bool,
) -> mbv_ctrl::OutputState {
    match state {
        mbv_ctrl::OutputState::EmbySession { .. } if !supports_emby_session_output => {
            mbv_ctrl::OutputState::Local
        }
        other => other.clone(),
    }
}

impl CtrlClients {
    pub(crate) fn new(
        merged_tx: mpsc::Sender<crate::DaemonEvent>,
        attached_clients: Arc<AttachedClientsCell>,
        pending_swap: Arc<crate::PendingSwapToken>,
    ) -> Self {
        Self {
            merged_tx: Some(merged_tx),
            attached_clients,
            pending_swap,
            ..Self::default()
        }
    }

    /// The pending Pin-swap admission token (design D4). The registry only
    /// carries it: the machine publishes and clears it, the admission path
    /// consumes it.
    pub(crate) fn pending_swap(&self) -> &crate::PendingSwapToken {
        &self.pending_swap
    }

    fn notify_last_client_gone(&self, was_nonempty: bool) {
        if was_nonempty
            && self.connection.is_empty()
            && self.held_client
            && let Some(merged_tx) = &self.merged_tx
        {
            let _ = merged_tx.send(crate::DaemonEvent::LastClientGone);
        }
    }

    fn retain_clients(&mut self, keep: impl FnMut(&CtrlClient) -> bool) {
        let before = self.connection.len();
        self.connection.retain(keep);
        self.notify_last_client_gone(before > 0);
        if self.connection.len() != before {
            self.refresh_attached_clients();
        }
    }

    /// Append `tx` as a new ctrl connection. Multiple clients may coexist.
    /// Does NOT override authority if it is currently `EmbyRemote` — the new
    /// client receives broadcasts but its commands are rejected until
    /// authority returns to `Ctrl`. A non-Client role keeps the admin
    /// registry rules (design D7): never a driver, never held, never a Pin
    /// target.
    /// Connects `tx` as a new ctrl connection. `abs_progress` and
    /// `abs_book_progress` carry the Audiobookshelf progress negotiations;
    /// `capabilities` carries the remaining Hello capabilities including the
    /// per-item-kind queue transports.
    pub(crate) fn connect_with_role(
        &mut self,
        tx: CtrlSender,
        transport: CtrlTransport,
        abs_progress: bool,
        abs_book_progress: bool,
        capabilities: PeerHelloCapabilities,
        swap_surface: Option<SwapSurface>,
        role: CtrlConnectionRole,
    ) -> CtrlClientId {
        let id = self.next_id;
        self.next_id += 1;
        self.held_client |= role == CtrlConnectionRole::Client;
        // A non-Client role is never a Pin target (design D7), whatever its
        // Hello advertised.
        let swap_surface = match role {
            CtrlConnectionRole::Client => swap_surface,
            CtrlConnectionRole::ServiceSetupAdmin | CtrlConnectionRole::OwnerAction => None,
        };
        self.connection.push(CtrlClient {
            id,
            tx,
            transport,
            abs_progress,
            abs_book_progress,
            capabilities,
            shows_named_queue: None,
            role,
            swap_surface,
            pinned_window_reported: false,
        });
        if role == CtrlConnectionRole::Client && self.authority == AuthorityHolder::None {
            self.authority = AuthorityHolder::Ctrl;
        }
        self.refresh_attached_clients();
        id
    }

    /// Recomputes the shared attached-Clients state from the current
    /// connection set (design D1): `Pinned` when a local Client runs the
    /// pinned surface, otherwise `Unpinned` when at least one local
    /// connection has the `Client` role (whether or not it advertises
    /// `pin-swap`), otherwise `None`. Owner-action and admin roles and TCP
    /// connections never count. Called on connect and on every disconnect
    /// path (`remove` and dropped-peer pruning both funnel through
    /// `retain_clients`).
    fn refresh_attached_clients(&mut self) {
        let attached = if self.newest_swap_client(SwapSurface::Pinned).is_some() {
            AttachedClients::Pinned
        } else if self.connection.iter().any(|client| {
            client.role == CtrlConnectionRole::Client && client.transport == CtrlTransport::Local
        }) {
            AttachedClients::Unpinned
        } else {
            AttachedClients::None
        };
        self.attached_clients.store(attached);
    }

    /// The newest local-transport Client whose swap surface is `surface`
    /// (design D3): with [`SwapSurface::Pinned`] this is the pinned Client
    /// the Unpin direction replaces; with [`SwapSurface::Terminal`] it is
    /// the last-connected unpinned Client the Pin direction replaces (spec
    /// pin-swap "Pin replaces the newest unpinned Client"). Only
    /// local-transport Clients count (spec pin-swap "The Tray offers one Pin
    /// swap action").
    pub(crate) fn newest_swap_client(&self, surface: SwapSurface) -> Option<CtrlClientId> {
        self.connection
            .iter()
            .rev()
            .find(|client| {
                client.transport == CtrlTransport::Local && client.swap_surface == Some(surface)
            })
            .map(|client| client.id)
    }

    /// Records the pinned state connection `id` reports. Only a peer that
    /// advertised `pinned-window` at Hello may report it; a report from any
    /// other peer is ignored and the stored fact stays as it was.
    pub(crate) fn set_pinned_window_reported(&mut self, id: CtrlClientId, pinned: bool) {
        if let Some(client) = self
            .connection
            .iter_mut()
            .find(|client| client.id == id && client.capabilities.pinned_window.is_supported())
        {
            client.pinned_window_reported = pinned;
        }
    }

    /// The newest attached `Client` that is a pinned surface of either kind
    /// (add-gui-pin-window D12). A connection that reported its window pinned
    /// is a GUI target. Otherwise a local connection with the
    /// [`SwapSurface::Pinned`] surface is a TUI target. Pin swap still reads
    /// only [`Self::newest_swap_client`].
    pub(crate) fn newest_pinned_surface(&self) -> Option<PinnedSurfaceTarget> {
        self.connection
            .iter()
            .rev()
            .filter(|client| client.role == CtrlConnectionRole::Client)
            .find_map(|client| {
                if client.pinned_window_reported {
                    Some(PinnedSurfaceTarget::Window(client.id))
                } else if client.transport == CtrlTransport::Local
                    && client.swap_surface == Some(SwapSurface::Pinned)
                {
                    Some(PinnedSurfaceTarget::Panel)
                } else {
                    None
                }
            })
    }

    pub(crate) fn remove(&mut self, id: CtrlClientId) {
        self.retain_clients(|client| client.id != id);
        if self.connection.is_empty() && self.authority == AuthorityHolder::Ctrl {
            self.authority = AuthorityHolder::None;
        }
    }

    pub(crate) fn has_client(&self, id: CtrlClientId) -> bool {
        self.connection.iter().any(|c| c.id == id)
    }

    pub(crate) fn is_local_client(&self, id: CtrlClientId) -> bool {
        self.connection
            .iter()
            .any(|c| c.id == id && c.transport == CtrlTransport::Local)
    }

    pub(crate) fn transport(&self, id: CtrlClientId) -> Option<CtrlTransport> {
        self.connection
            .iter()
            .find(|client| client.id == id)
            .map(|client| client.transport)
    }

    /// The queue transports client `id` negotiated at Hello. Used to gate
    /// `QueueItem` transport in both directions; an unknown id negotiates
    /// no transports at all.
    pub(crate) fn queue_transport(&self, id: CtrlClientId) -> QueueTransport {
        self.connection
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.capabilities.queue_transport)
            .unwrap_or_default()
    }

    /// Records the resting Named queue connection `id` shows, or clears it with
    /// `None` when the peer shows the current queue (gui-named-queues design D3).
    /// An unknown id subscribes nothing.
    pub(crate) fn show_named_queue(&mut self, id: CtrlClientId, queue: Option<NamedQueueId>) {
        if let Some(client) = self.connection.iter_mut().find(|client| client.id == id) {
            client.shows_named_queue = queue;
        }
    }

    /// Drops every connection's subscription to `queue`: the queue is closed,
    /// or it became the current queue and is read through the current-queue
    /// snapshots from now on (gui-named-queues design D3).
    pub(crate) fn drop_named_queue_shows(&mut self, queue: NamedQueueId) {
        for client in &mut self.connection {
            if client.shows_named_queue == Some(queue) {
                client.shows_named_queue = None;
            }
        }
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

    /// Whether the client `id` advertised `owner-queue-load` support at
    /// Hello.
    pub(crate) fn supports_owner_queue_source_update(&self, id: CtrlClientId) -> bool {
        self.connection
            .iter()
            .find(|c| c.id == id)
            .is_some_and(|c| c.capabilities.owner_queue_source_update)
    }

    pub(crate) fn send_to_client(&self, id: CtrlClientId, event: &CtrlEvent) {
        if let Some(client) = self.connection.iter().find(|client| client.id == id) {
            send_to(&client.tx, event);
        }
    }

    pub(crate) fn has_driver(&self) -> bool {
        self.connection
            .iter()
            .any(|client| client.role == CtrlConnectionRole::Client)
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
    fn broadcast_gated(&mut self, json: &str, wants: impl Fn(&CtrlClient) -> bool) {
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

    pub(crate) fn begin_shutdown(&mut self) {
        self.shutting_down = true;
    }

    pub(crate) fn take_authority_for_emby_remote(&mut self) {
        self.notify_disconnected_all(DisconnectReason::TakenOverByEmbyRemote);
        self.authority = AuthorityHolder::EmbyRemote;
    }
}

pub(crate) fn take_authority_for_emby_remote(ctrl_clients: &ClientRegistry) {
    ctrl_clients
        .lock()
        .unwrap()
        .take_authority_for_emby_remote();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clients() -> CtrlClients {
        let (tx, _rx) = mpsc::channel();
        CtrlClients::new(
            tx,
            Arc::new(AttachedClientsCell::default()),
            Arc::new(crate::PendingSwapToken::default()),
        )
    }

    fn connect_surface(
        clients: &mut CtrlClients,
        transport: CtrlTransport,
        surface: Option<SwapSurface>,
    ) -> CtrlClientId {
        let (tx, _rx) = mpsc::channel();
        clients.connect_with_role(
            tx,
            transport,
            false,
            false,
            PeerHelloCapabilities::default(),
            surface,
            CtrlConnectionRole::Client,
        )
    }

    /// Contract: spec pin-swap "Pin replaces the newest unpinned Client",
    /// two-Client scenario — the Pin target is the terminal Client that
    /// attached last, and falls back to the older one when it leaves.
    #[test]
    fn pin_targets_the_newest_attached_terminal_client() {
        let mut clients = clients();
        let first = connect_surface(
            &mut clients,
            CtrlTransport::Local,
            Some(SwapSurface::Terminal),
        );
        let second = connect_surface(
            &mut clients,
            CtrlTransport::Local,
            Some(SwapSurface::Terminal),
        );

        assert_eq!(
            clients.newest_swap_client(SwapSurface::Terminal),
            Some(second)
        );

        clients.remove(second);

        assert_eq!(
            clients.newest_swap_client(SwapSurface::Terminal),
            Some(first)
        );
    }

    /// Contract: spec pin-swap "The Tray offers one Pin swap action" — only
    /// Clients attached over the local transport count as swap targets, and
    /// a TCP pinned Client never sets the shared flag.
    #[test]
    fn tcp_clients_are_never_swap_clients() {
        let mut clients = clients();
        connect_surface(
            &mut clients,
            CtrlTransport::Tcp,
            Some(SwapSurface::Terminal),
        );
        connect_surface(&mut clients, CtrlTransport::Tcp, Some(SwapSurface::Pinned));

        assert_eq!(clients.newest_swap_client(SwapSurface::Terminal), None);
        assert_eq!(clients.newest_swap_client(SwapSurface::Pinned), None);
        // Two TCP Clients never count as attached local Clients (design D1).
        assert_eq!(clients.attached_clients.load(), AttachedClients::None);
    }

    /// Contract: spec owner-actions "An Owner action request is not a
    /// Client" / design D7 — the two admin roles keep the admin registry
    /// rules: never a driver, never the authority holder.
    #[test]
    fn non_client_roles_are_never_drivers_or_authority_holders() {
        let mut clients = clients();
        let (tx, _rx) = mpsc::channel();
        clients.connect_with_role(
            tx,
            CtrlTransport::Local,
            false,
            false,
            PeerHelloCapabilities::default(),
            None,
            CtrlConnectionRole::OwnerAction,
        );
        let (tx, _rx) = mpsc::channel();
        clients.connect_with_role(
            tx,
            CtrlTransport::Local,
            false,
            false,
            PeerHelloCapabilities::default(),
            None,
            CtrlConnectionRole::ServiceSetupAdmin,
        );

        assert!(!clients.has_driver());
        assert_eq!(clients.authority, AuthorityHolder::None);
    }

    /// Contract: spec pin-swap "The Tray offers Open while no Client is
    /// attached" — the shared state is `Pinned` while a pinned Client is
    /// attached and `None` when it leaves (the Open item shows only for
    /// `None`).
    #[test]
    fn pinned_state_clears_when_the_pinned_client_leaves() {
        let mut clients = clients();
        let pinned = connect_surface(
            &mut clients,
            CtrlTransport::Local,
            Some(SwapSurface::Pinned),
        );

        assert_eq!(clients.attached_clients.load(), AttachedClients::Pinned);

        clients.remove(pinned);

        assert_eq!(clients.attached_clients.load(), AttachedClients::None);
    }

    /// Contract: spec pin-swap "The Tray offers Open while no Client is
    /// attached" — a local Client with no pinned surface reports `Unpinned`
    /// (whether or not it advertises `pin-swap`), while an Owner-action-role
    /// connection alone reports `None`.
    #[test]
    fn unpinned_local_clients_report_unpinned_and_owner_action_roles_report_none() {
        let mut registry = clients();
        connect_surface(&mut registry, CtrlTransport::Local, None);
        assert_eq!(registry.attached_clients.load(), AttachedClients::Unpinned);

        let mut admin_only = clients();
        let (tx, _rx) = mpsc::channel();
        admin_only.connect_with_role(
            tx,
            CtrlTransport::Local,
            false,
            false,
            PeerHelloCapabilities::default(),
            None,
            CtrlConnectionRole::OwnerAction,
        );
        assert_eq!(admin_only.attached_clients.load(), AttachedClients::None);
    }

    fn connect_pinned_window(clients: &mut CtrlClients) -> CtrlClientId {
        let (tx, _rx) = mpsc::channel();
        clients.connect_with_role(
            tx,
            CtrlTransport::Local,
            false,
            false,
            PeerHelloCapabilities {
                pinned_window: PinnedWindow::Supported,
                ..PeerHelloCapabilities::default()
            },
            None,
            CtrlConnectionRole::Client,
        )
    }

    /// Contract: add-gui-pin-window D12 — the toggle reaches the newest
    /// pinned surface of either kind, so the newer of a pinned GUI window and
    /// a pinned TUI panel wins whichever attached last.
    #[test]
    fn the_toggle_reaches_the_newer_of_a_pinned_window_and_a_pinned_panel() {
        let mut clients = clients();
        let window = connect_pinned_window(&mut clients);
        clients.set_pinned_window_reported(window, true);
        connect_surface(
            &mut clients,
            CtrlTransport::Local,
            Some(SwapSurface::Pinned),
        );
        assert_eq!(
            clients.newest_pinned_surface(),
            Some(PinnedSurfaceTarget::Panel)
        );

        let newer_window = connect_pinned_window(&mut clients);
        clients.set_pinned_window_reported(newer_window, true);
        assert_eq!(
            clients.newest_pinned_surface(),
            Some(PinnedSurfaceTarget::Window(newer_window))
        );
    }
}
