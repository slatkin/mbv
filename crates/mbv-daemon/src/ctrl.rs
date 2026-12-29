//! Ctrl transport registry shared by the daemon event-loop modules.

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mbv_ctrl::{
    AttachedClients, AttachedClientsCell, AttachedSnapshot, CtrlEvent, DisconnectReason,
    PinnedSurfaceState,
};
use mbv_queue::NamedQueueId;

mod output_devices;
mod pinned_window;

pub(crate) use pinned_window::{PinnedWindow, ReportedPinnedWindow};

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
    /// The one-shot admission token of a window launch waiting for its
    /// window (tray-pin-swap design D4), shared with the
    /// [`OpenLaunchState`](crate::event_loop::OpenLaunchState) machine, which
    /// publishes and clears it; the admission path consumes it.
    pending_open: Arc<crate::PendingOpenToken>,
    /// The window video route the Owner holds (add-gui-inline-video design D5,
    /// D6): the Client whose window hosts the mpv core of a video run. It sits
    /// beside the connection it belongs to, so it ends with that connection.
    pub(crate) window_video_route: Option<crate::window_video::WindowVideoRoute>,
    /// The run counter of the window video route (add-gui-inline-video design
    /// D3): one per Owner, not one per route value, so the number a run start
    /// asks for is never handed out twice, and a reply for a run of a replaced
    /// route cannot answer the new route's request.
    next_window_video_run: Arc<std::sync::atomic::AtomicU64>,
    /// The newest output-device state this Owner published, or `None` before
    /// its first publish (output-priority design D7). The ctrl accept path
    /// seeds a peer that advertised `output-devices` from it, so a peer that
    /// attaches after a change still gets the current state once.
    output_devices: Option<mbv_ctrl::OutputDevicesState>,
}

/// Which role a ctrl connection plays, classified from its Hello
/// (tray-pin-swap design D7). `Client` is a full TUI; the two admin roles
/// are restricted single-command connections, and `Follower` is a restricted
/// transport-only one. All of them keep the admin admission and registry
/// rules — never a driver, never held, never a Pin target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CtrlConnectionRole {
    Client,
    ServiceSetupAdmin,
    OwnerAction,
    /// A connection that follows this Owner's playback: it receives status and
    /// sends transport commands, and holds no Client place (design D9 of
    /// `owner-publishes-remote-mpris`).
    Follower,
}

/// Transport identity for a ctrl client connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtrlTransport {
    /// Local Unix socket listener.
    Local,
    /// TCP listener.
    Tcp,
}

/// Which `QueueItem` kinds a ctrl peer transports in unified-queue
/// commands, snapshots, and broadcasts, each independently negotiated at
/// Hello (`abs-queue` for Audiobookshelf episodes, `abs-book-queue` for
/// books, `twitch-queue` for Twitch, `subsonic-queue` for Subsonic,
/// `filesystem-queue` for Filesystem; specs *Twitch item transport is
/// additively negotiated*, *Subsonic item transport is additively negotiated*,
/// and *Filesystem item transport is additively negotiated*). Gates transport
/// in both directions: the slots the Owner sends and the items a peer submits.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub(crate) struct QueueTransport {
    pub(crate) abs_episode: bool,
    pub(crate) abs_book: bool,
    pub(crate) twitch: bool,
    /// The `subsonic-queue` transport (add-subsonic-service design D10). A
    /// state rather than a bool, like [`NamedQueues`], keeps this struct and
    /// `DaemonHelloCaps` under the excessive-bools lint.
    pub(crate) subsonic: SubsonicQueueTransport,
    /// The `filesystem-queue` transport (add-filesystem-service design D8), a
    /// state for the same reason as [`Self::subsonic`].
    pub(crate) filesystem: FilesystemQueueTransport,
}

/// Whether one Hello advertised an optional capability. A state rather than a
/// bool keeps [`PeerHelloCapabilities`] and `DaemonHelloCaps` under the
/// excessive-bools lint.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub(crate) enum Capability {
    /// The peer did not advertise the capability.
    #[default]
    Unsupported,
    /// The peer advertised the capability.
    Supported,
}

impl Capability {
    /// The capability a Hello advertised.
    pub(crate) fn of(advertised: bool) -> Self {
        if advertised {
            Self::Supported
        } else {
            Self::Unsupported
        }
    }

    /// Whether the peer advertised the capability.
    pub(crate) fn is_supported(self) -> bool {
        self == Self::Supported
    }
}

/// The `subsonic-queue` transport of `QueueItem::Subsonic`.
pub(crate) type SubsonicQueueTransport = Capability;

/// The `filesystem-queue` transport of `QueueItem::Filesystem`.
pub(crate) type FilesystemQueueTransport = Capability;

/// `named-queues` (gui-named-queues design D3): a peer either holds several
/// Named queues and reads the `NamedQueue*` events, or it holds one queue and
/// receives no Named-queue event at all.
pub(crate) type NamedQueues = Capability;

/// The optional per-peer capabilities negotiated at Hello beyond the
/// Audiobookshelf progress pair, each independently advertised (see the
/// `CTRL_CAP_*` docs): owner-queue source updates, the playback-output
/// surfaces, Named queues, the window video route, and the per-item-kind queue
/// transports ([`QueueTransport`]).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct PeerHelloCapabilities {
    pub(crate) owner_queue_source_update: bool,
    pub(crate) playback_output: bool,
    pub(crate) emby_session_output: bool,
    /// The `window-video-route` capability the peer advertised
    /// (add-gui-inline-video design D6). Only such a peer may offer its window
    /// as the host of a run's mpv core.
    pub(crate) window_video_route: Capability,
    /// The Named-queue capability the peer advertised (design D3). A peer
    /// without it never receives one of those events.
    pub(crate) named_queues: NamedQueues,
    pub(crate) queue_transport: QueueTransport,
    /// The `pinned-window` capability the peer advertised (add-gui-pin-window
    /// D12). Only such a peer may report its window pinned.
    pub(crate) pinned_window: PinnedWindow,
    /// The `single-gui-window` capability the peer advertised
    /// (add-gui-inline-video design D16). A GUI Client marks its window with
    /// it, so the Owner keeps at most one attached and brings it forward.
    pub(crate) single_gui_window: Capability,
    /// The `output-devices` capability the peer advertised (output-priority
    /// design D6). Only such a peer receives this machine's output-device
    /// state; the packaged `mbvd` never advertises it.
    pub(crate) output_devices: Capability,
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
    /// The pinned state this connection last reported with
    /// `CtrlCmd::ReportPinnedWindow` (add-gui-pin-window D12). It lives with
    /// the connection, so it ends with it.
    pinned_window: ReportedPinnedWindow,
}

pub(crate) type ClientRegistry = Arc<Mutex<CtrlClients>>;

/// Send an event to a single ctrl-socket client, rather than every connected
/// TUI. Used for per-request responses like a command rejection (#90).
///
/// `false` when the event could not be queued: either it does not serialize or
/// the client's writer thread is gone. A caller that has to answer for delivery
/// reads it; the rest ignore it.
pub(crate) fn send_to(client: &CtrlSender, event: &CtrlEvent) -> bool {
    serialize_ctrl_event(event).is_some_and(|json| client.send(CtrlOutbound::Event(json)).is_ok())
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
        pending_open: Arc<crate::PendingOpenToken>,
    ) -> Self {
        Self {
            merged_tx: Some(merged_tx),
            attached_clients,
            pending_open,
            ..Self::default()
        }
    }

    /// The pending Pin-swap admission token (design D4). The registry only
    /// carries it: the machine publishes and clears it, the admission path
    /// consumes it.
    pub(crate) fn pending_open(&self) -> &crate::PendingOpenToken {
        &self.pending_open
    }

    /// Reports the loss of the last Client to the daemon loop. A follower keeps
    /// no Client place, so its connection never keeps a Stay-alive-off Owner
    /// alive (design D9 of `owner-publishes-remote-mpris`): the report follows
    /// `has_driver`, not the connection count.
    fn notify_last_client_gone(&self, had_driver: bool) {
        if had_driver
            && !self.has_driver()
            && self.held_client
            && let Some(merged_tx) = &self.merged_tx
        {
            let _ = merged_tx.send(crate::DaemonEvent::LastClientGone);
        }
    }

    fn retain_clients(&mut self, keep: impl FnMut(&CtrlClient) -> bool) {
        let had_driver = self.has_driver();
        let before = self.connection.len();
        self.connection.retain(keep);
        self.notify_last_client_gone(had_driver);
        if self.connection.len() != before {
            self.drop_route_of_a_closed_holder();
            self.refresh_attached_clients();
        }
    }

    /// Ends the window video route when its holder's connection closed
    /// (add-gui-inline-video design D6): a run start waiting on the route sees
    /// the drop as a withdrawal.
    fn drop_route_of_a_closed_holder(&mut self) {
        let connection = &self.connection;
        let closed = self
            .window_video_route
            .take_if(|route| !connection.iter().any(|client| route.holds(client.id)));
        if let Some(route) = closed {
            route.withdraw();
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
        role: CtrlConnectionRole,
    ) -> CtrlClientId {
        let id = self.next_id;
        self.next_id += 1;
        self.held_client |= role == CtrlConnectionRole::Client;
        self.connection.push(CtrlClient {
            id,
            tx,
            transport,
            abs_progress,
            abs_book_progress,
            capabilities,
            shows_named_queue: None,
            role,
            pinned_window: ReportedPinnedWindow::Unpinned,
        });
        if role == CtrlConnectionRole::Client && self.authority == AuthorityHolder::None {
            self.authority = AuthorityHolder::Ctrl;
        }
        self.refresh_attached_clients();
        id
    }

    /// Recomputes the shared attached-Clients state from the current
    /// connection set (design D1): `Pinned` when a local GUI window reports
    /// pinned, otherwise `Unpinned` when at least one local connection has the
    /// `Client` role, otherwise `None`. Owner-action and admin roles and TCP
    /// connections never count. Called on connect and on every disconnect
    /// path (`remove` and dropped-peer pruning both funnel through
    /// `retain_clients`).
    fn refresh_attached_clients(&mut self) {
        let attached = if self.newest_pinned_window().is_some() {
            AttachedClients::Pinned
        } else if self.connection.iter().any(|client| {
            client.role == CtrlConnectionRole::Client && client.transport == CtrlTransport::Local
        }) {
            AttachedClients::Unpinned
        } else {
            AttachedClients::None
        };
        // The Tray's Show/Hide item reads the pinned surface (local-daemon-tray
        // spec); the enum above does not. Both facts are published in one step
        // so the Tray never reads a mixed pair.
        self.attached_clients
            .publish(AttachedSnapshot::new(attached, self.pinned_surface_state()));
    }

    /// The pinned surface the Tray's Show/Hide item reads: the newest attached
    /// pinned GUI window, which is the one the Owner's toggle reaches.
    fn pinned_surface_state(&self) -> PinnedSurfaceState {
        match self.newest_pinned_surface() {
            None => PinnedSurfaceState::None,
            Some(id) => {
                let hidden = self.connection.iter().any(|client| {
                    client.id == id && client.pinned_window == ReportedPinnedWindow::Hidden
                });
                if hidden {
                    PinnedSurfaceState::WindowHidden
                } else {
                    PinnedSurfaceState::WindowShown
                }
            }
        }
    }

    /// Records `id` as the window video route holder (add-gui-inline-video
    /// design D5, D6): a different window's offer replaces the holder and fails
    /// the previous route's waiting start as a withdrawal, while the holder's own
    /// re-offer (the Client re-evaluates its offer on a setting toggle or a
    /// reconnect) changes nothing. Only a local `Client` holds a route: a peer
    /// that did not advertise `window-video-route`, an admin role, and a TCP
    /// connection all host no run's core, so their offer changes nothing. Task
    /// 4.3 of the change hands the recorded route to the Player's route setter.
    pub(crate) fn set_window_video_route(&mut self, id: CtrlClientId) {
        if self
            .window_video_route
            .as_ref()
            .is_some_and(|route| route.holds(id))
        {
            return;
        }
        let holder = self
            .connection
            .iter()
            .find(|client| {
                client.id == id
                    && client.role == CtrlConnectionRole::Client
                    && client.transport == CtrlTransport::Local
                    && client.capabilities.window_video_route.is_supported()
            })
            .map(|client| client.tx.clone());
        let Some(tx) = holder else { return };
        if let Some(previous) = &self.window_video_route {
            previous.withdraw();
        }
        self.window_video_route = Some(crate::window_video::WindowVideoRoute::new(
            id,
            tx,
            Arc::clone(&self.next_window_video_run),
        ));
    }

    /// Clears the window video route when `id` holds it (design D6): a
    /// withdrawal from any other connection changes nothing, and a run start
    /// waiting on the route fails as a withdrawal.
    pub(crate) fn clear_window_video_route(&mut self, id: CtrlClientId) {
        if let Some(route) = self.window_video_route.take_if(|route| route.holds(id)) {
            route.withdraw();
        }
    }

    /// Routes the route holder's reply to the run start waiting for it (design
    /// D3, D6). A reply from any other connection, or for another run, changes
    /// nothing.
    pub(crate) fn complete_window_video_core(
        &self,
        id: CtrlClientId,
        run: u64,
        outcome: crate::window_video::WindowVideoCoreOutcome,
    ) {
        if let Some(route) = &self.window_video_route {
            route.complete(id, run, outcome);
        }
    }

    /// Records the pinned and hidden state connection `id` reports. Only a peer
    /// that advertised `pinned-window` at Hello may report it; a report from any
    /// other peer is ignored and the stored fact stays as it was. An unpinned
    /// report stores a shown panel, so a later pin starts from shown.
    pub(crate) fn set_pinned_window_reported(
        &mut self,
        id: CtrlClientId,
        pinned: bool,
        hidden: bool,
    ) {
        if let Some(client) = self
            .connection
            .iter_mut()
            .find(|client| client.id == id && client.capabilities.pinned_window.is_supported())
        {
            client.pinned_window = ReportedPinnedWindow::from_report(pinned, hidden);
        }
        // A pinned GUI window counts as an attached pinned Client (design D13), so
        // the Tray's state follows the report.
        self.refresh_attached_clients();
    }

    /// The attached GUI window (add-gui-inline-video design D16): the newest
    /// local `Client` whose Hello advertised `single-gui-window`. The Owner
    /// keeps at most one, and it is the only peer that receives `FocusWindow`.
    pub(crate) fn gui_window(&self) -> Option<CtrlClientId> {
        self.newest_local_client_where(|client| {
            client.capabilities.single_gui_window.is_supported()
        })
    }

    /// Asks the attached GUI window to come forward (add-gui-inline-video
    /// design D18): with `pin` and a window that does not report pinned, the
    /// existing pin path asks it to pin first, and only a window that advertised
    /// `pinned-window` is asked. `false` means no GUI window is attached, or its
    /// writer is gone, so nothing was sent and a launch opens its own window.
    pub(crate) fn focus_gui_window(&self, activation_token: Option<String>, pin: bool) -> bool {
        let Some(window) = self.gui_window() else {
            return false;
        };
        let pinned = self.connection.iter().any(|client| {
            client.id == window
                && client.capabilities.pinned_window.is_supported()
                && client.pinned_window.is_pinned()
        });
        if pin && !pinned {
            self.send_to_client(window, &CtrlEvent::SetPinnedWindow { pinned: true });
        }
        self.send_to_client(window, &CtrlEvent::FocusWindow { activation_token })
    }

    /// The newest local Client whose window reported pinned (add-gui-pin-window
    /// D13). The Tray's Unpin asks this window to unpin.
    pub(crate) fn newest_pinned_window(&self) -> Option<CtrlClientId> {
        self.newest_pinned_window_where(true)
    }

    /// The newest local Client that can pin its window and reports it unpinned
    /// (add-gui-pin-window D13). The Tray's Pin asks this window to pin.
    pub(crate) fn newest_unpinned_window(&self) -> Option<CtrlClientId> {
        self.newest_pinned_window_where(false)
    }

    /// The newest local `Client` with the `pinned-window` capability whose
    /// reported state is `pinned`.
    fn newest_pinned_window_where(&self, pinned: bool) -> Option<CtrlClientId> {
        self.newest_local_client_where(|client| {
            client.capabilities.pinned_window.is_supported()
                && client.pinned_window.is_pinned() == pinned
        })
    }

    /// The newest local `Client` connection that `keep` accepts.
    fn newest_local_client_where(
        &self,
        keep: impl Fn(&CtrlClient) -> bool,
    ) -> Option<CtrlClientId> {
        self.connection
            .iter()
            .rev()
            .find(|client| {
                client.role == CtrlConnectionRole::Client
                    && client.transport == CtrlTransport::Local
                    && keep(client)
            })
            .map(|client| client.id)
    }

    /// The newest attached `Client` whose window reported pinned (add-gui-pin-window
    /// D12). The pinned-window toggle reaches it.
    pub(crate) fn newest_pinned_surface(&self) -> Option<CtrlClientId> {
        self.connection
            .iter()
            .rev()
            .filter(|client| client.role == CtrlConnectionRole::Client)
            .find(|client| client.pinned_window.is_pinned())
            .map(|client| client.id)
    }

    pub(crate) fn remove(&mut self, id: CtrlClientId) {
        self.retain_clients(|client| client.id != id);
        // Authority belongs to the Clients, so a follower that stays never holds
        // it (design D9 of `owner-publishes-remote-mpris`).
        if !self.has_driver() && self.authority == AuthorityHolder::Ctrl {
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

    /// Sends `event` to connection `id`. `false` when no such connection is
    /// attached or its writer thread is gone, so a caller that must answer for
    /// delivery can tell a queued request from a lost one.
    pub(crate) fn send_to_client(&self, id: CtrlClientId, event: &CtrlEvent) -> bool {
        let Some(client) = self.connection.iter().find(|client| client.id == id) else {
            return false;
        };
        send_to(&client.tx, event)
    }

    pub(crate) fn has_driver(&self) -> bool {
        self.connection
            .iter()
            .any(|client| client.role == CtrlConnectionRole::Client)
    }

    /// Whether a connection reads the status broadcast: a Client or a follower.
    /// Admission and exit keep asking [`Self::has_driver`], so the two answers
    /// differ exactly while a follower follows (design D9 of
    /// `owner-publishes-remote-mpris`).
    pub(crate) fn has_status_reader(&self) -> bool {
        self.connection.iter().any(|client| {
            matches!(
                client.role,
                CtrlConnectionRole::Client | CtrlConnectionRole::Follower
            )
        })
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
mod tests;
