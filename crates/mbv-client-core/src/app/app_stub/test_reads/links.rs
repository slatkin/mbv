//! The two-Player-link fixture (`split-tui-gui-clients` row 2.3, correction
//! round 1), and the link-source facts a tick test stages or asserts
//! (`split-tui-gui-clients` design D4b rule 5, row 2.4): the active and
//! suspended Players, the Behavior endpoint that names the Owner a link
//! connects to, the direct-remote facts a routed peer leaves, the panel
//! targets a Sessions test offers, and the Playlists sidebar's fixture.
//!
//! The fixture exists for one contract: a reply that names a link must reach
//! that link's Player and no other. A single stub Player cannot tell the two
//! links apart, which is exactly how an inverted link mapping went unnoticed.

use super::super::App;
use crate::app::dispatch::session::switch::RemoteExit;
use crate::app::inbox::{AppEvent, LinkId};
use mbv_ctrl::CtrlCmd;
use mbv_remote_player::RemoteEvent;
use mbv_snapcast::SnapcastEvent;
use std::sync::mpsc;

impl App {
    /// Put a stub Player on the active connection that advertises `compat`,
    /// and answer the receiver of the commands it is sent. A test that scripts
    /// an Owner's advertised output capabilities and observes what a target
    /// activation sends takes this: the fixture names the compatibility the
    /// fabrication installs, not the fields that carry it.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn set_player_with_compatibility_for_test(
        &mut self,
        compat: mbv_ctrl::CtrlCompatibility,
    ) -> mpsc::Receiver<CtrlCmd> {
        let (mut remote, _, cmd_rx) =
            mbv_remote_player::RemotePlayer::stub_with_command_rx(Vec::new(), 0);
        remote.set_ctrl_compatibility_for_test(compat);
        self.player = mbv_player::PlayerProxy::from_remote(remote, false);
        self.player_link = LinkId::fresh();
        cmd_rx
    }

    /// Offer `sessions` as the Sessions the last `/Sessions` load reported,
    /// and `receivers` as the cast receivers discovery found.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_sessions_and_receivers_for_test(
        &mut self,
        sessions: Vec<mbv_emby::SessionInfo>,
        receivers: Vec<mbv_cast::discovery::CastReceiver>,
    ) {
        self.sessions = sessions;
        self.cast_receivers = receivers;
    }

    /// Put a stub Player on the active connection, and keep what it receives.
    #[cfg(any(test, feature = "test"))]
    pub fn set_player_for_test(&mut self) {
        let cmd_rx = self.set_player_with_command_rx_for_test();
        ACTIVE_COMMANDS.with(|slot| *slot.borrow_mut() = Some(cmd_rx));
    }

    /// Put a stub Player on the active connection and answer the receiver of
    /// what it is sent, leaving both on this `App`: what a test that observes
    /// the commands its own actions send reads.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn set_player_with_command_rx_for_test(&mut self) -> mpsc::Receiver<CtrlCmd> {
        let (remote, _, cmd_rx) =
            mbv_remote_player::RemotePlayer::stub_with_command_rx(Vec::new(), 0);
        remote.update_status(|status| status.volume_max = 100);
        self.player = mbv_player::PlayerProxy::from_remote(remote, false);
        self.player_link = LinkId::fresh();
        cmd_rx
    }

    /// Hold `player` as the Player on the active connection: the stub a test
    /// built over its own advertised compatibility, whose command channel the
    /// stub recorded as that connection's.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_active_player_for_test(&mut self, player: mbv_player::PlayerProxy) {
        self.player = player;
    }

    /// Rewrite the active player's status through `edit`, as a status drain
    /// leaves it.
    #[cfg(any(test, feature = "test"))]
    pub fn edit_player_status_for_test(
        &mut self,
        edit: impl FnOnce(&mut mbv_ctrl::player::PlayerStatus),
    ) {
        self.player.update_status(edit);
    }

    /// Suspend a stub home link, and keep what it receives. The active
    /// connection keeps answering for the peer link beside it.
    #[cfg(any(test, feature = "test"))]
    pub fn set_suspended_local_for_test(&mut self) {
        let (remote, _, cmd_rx) =
            mbv_remote_player::RemotePlayer::stub_with_command_rx(Vec::new(), 0);
        self.suspended_local = Some(crate::app::state::playback::SuspendedLocalSession {
            player: mbv_player::PlayerProxy::from_remote(remote, false),
            player_link: LinkId::fresh(),
        });
        HOME_COMMANDS.with(|slot| *slot.borrow_mut() = Some(cmd_rx));
    }

    /// Whether the active connection has received a `ReportPinnedWindow` with
    /// `pinned` since the last take, draining what it received.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn took_pinned_window_report_on_active_for_test(&mut self, pinned: bool) -> bool {
        ACTIVE_COMMANDS.with(|slot| took_pinned_window_report(slot, pinned))
    }

    /// Whether the suspended home link has received a `ReportPinnedWindow` with
    /// `pinned` since the last take, draining what it received.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn took_pinned_window_report_on_home_for_test(&mut self, pinned: bool) -> bool {
        HOME_COMMANDS.with(|slot| took_pinned_window_report(slot, pinned))
    }

    /// Put `event` in the mailbox under the current Snapcast worker start's
    /// token, as the worker sends it, so the next worker phase applies it
    /// (design D9). Sent on the calling thread; no socket opens.
    ///
    /// # Panics
    ///
    /// Panics when the core's mailbox holds no receiver.
    #[cfg(any(test, feature = "test"))]
    #[doc(hidden)]
    pub fn land_snapcast_event_for_test(&self, event: SnapcastEvent) {
        assert!(
            self.inbox.sender().send(AppEvent::Snapcast {
                tag: self.snapcast_runtime.worker_tag(),
                event: Box::new(event),
            }),
            "the core mailbox holds a receiver"
        );
    }

    /// Start a Snapcast worker phase, as the Snapcast setup does, so a landed
    /// `SnapcastEvent` carries the current worker's token (design D9). No
    /// socket opens.
    #[cfg(any(test, feature = "test"))]
    #[doc(hidden)]
    pub fn record_snapcast_worker_start_for_test(&mut self) {
        self.snapcast_runtime.record_worker_start();
    }

    /// Put a `StatusUpdated` of the active link in the mailbox, as the active
    /// connection's reader sends it, so the next Owner phase reports
    /// `OwnerStatus` (design D9). Sent on the calling thread; no socket opens.
    ///
    /// # Panics
    ///
    /// Panics when the core's mailbox holds no receiver.
    #[cfg(any(test, feature = "test"))]
    #[doc(hidden)]
    pub fn land_owner_status_for_test(&self) {
        assert!(
            self.inbox.sender().send(AppEvent::Owner {
                link: self.player_link,
                event: Box::new(RemoteEvent::StatusUpdated),
            }),
            "the core mailbox holds a receiver"
        );
    }

    /// Attach a stub peer Owner exactly as the Sessions-panel's direct-remote
    /// connect does, so a test drives the disconnect and hand-off paths the
    /// production switch runs. `items` becomes the peer's queue and
    /// `peer_cmd_rx` answers what the peer is sent.
    #[cfg(any(test, feature = "test"))]
    pub fn switch_to_direct_remote_for_test(
        &mut self,
        device_name: &str,
        items: Vec<mbv_emby_model::EmbyItem>,
        endpoint: &mbv_remote_player::DaemonEndpoint,
    ) {
        let (remote, _) = mbv_remote_player::RemotePlayer::stub(items, 0);
        let sess = mbv_emby::test_support::make_session(device_name, "mbv");
        self.switch_to_direct_remote(&sess, remote, LinkId::fresh(), endpoint);
    }

    /// Attach a caller-built peer Owner exactly as the Sessions-panel's
    /// direct-remote connect does, so a test that holds the peer's command
    /// receiver (to assert the peer was sent nothing) installs that same
    /// connection. `device_name` is the peer's name, as the Session reports it.
    #[cfg(any(test, feature = "test"))]
    pub fn attach_direct_remote_for_test(
        &mut self,
        device_name: &str,
        remote: mbv_remote_player::RemotePlayer,
        peer_events: LinkId,
        endpoint: &mbv_remote_player::DaemonEndpoint,
    ) {
        let sess = mbv_emby::test_support::make_session(device_name, "mbv");
        self.switch_to_direct_remote(&sess, remote, peer_events, endpoint);
    }

    /// Whether the home link is suspended behind a peer connection.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn home_link_is_suspended_for_test(&self) -> bool {
        self.suspended_local.is_some()
    }

    /// Whether a peer's queue is held beside the home queue: the state a
    /// direct remote-control connection installs.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn has_remote_view_for_test(&self) -> bool {
        self.remote_view.is_some()
    }

    /// Hold `endpoint` as the endpoint this Client connects to: `Local` for a
    /// local-daemon Owner, `Tcp`/`Unix` for a routed peer.
    #[cfg(any(test, feature = "test"))]
    pub fn set_player_endpoint_for_test(&mut self, endpoint: mbv_remote_player::DaemonEndpoint) {
        self.player_endpoint = Some(endpoint);
    }

    /// The endpoint this Client connects to.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn player_endpoint_for_test(&self) -> Option<&mbv_remote_player::DaemonEndpoint> {
        self.player_endpoint.as_ref()
    }

    /// Set the local Owner connection count, as a connection that re-attached
    /// leaves it (`gui-pin-window` D12). A test that observes the pinned fact's
    /// re-report on a new connection drives this count.
    #[cfg(any(test, feature = "test"))]
    pub fn set_local_owner_connections_for_test(&mut self, connections: u64) {
        self.local_owner_connections = connections;
    }

    /// Whether a direct remote-control connection to a peer is held.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn direct_remote_connected_for_test(&self) -> bool {
        self.direct_remote_connected
    }

    /// The peer's name this Client labels its direct connection with.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn direct_remote_label_for_test(&self) -> Option<&str> {
        self.direct_remote_label.as_deref()
    }

    /// The Emby Session id the peer's direct connection was established over.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn direct_remote_session_id_for_test(&self) -> Option<&str> {
        self.direct_remote_session_id.as_deref()
    }

    /// Hold the routed-peer facts as a direct connect leaves them, then offer
    /// `target` as the one panel target the Sessions panel lists.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_direct_remote_for_test(
        &mut self,
        endpoint: mbv_remote_player::DaemonEndpoint,
        session_id: String,
        label: String,
    ) {
        self.player_endpoint = Some(endpoint);
        self.direct_remote_connected = true;
        self.direct_remote_session_id = Some(session_id);
        self.direct_remote_label = Some(label);
    }

    /// Offer `targets` as the panel targets the Sessions panel lists, as a
    /// target rebuild from a `/Sessions` load leaves them.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_panel_targets_for_test(
        &mut self,
        targets: Vec<crate::app::state::panel_targets::PanelTarget>,
    ) {
        self.panel_targets = targets;
    }

    /// Offer `playlists` as the Playlists tab's rows, each one a sidebar
    /// carrier row targeted by its own id, with the sidebar closed so a test
    /// observes the open its own action runs.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_playlists_for_test(&mut self, playlists: Vec<mbv_emby_model::EmbyItem>) {
        self.playlists = playlists;
        self.playlists_open = None;
        self.playlists_open_items.clear();
    }
}

/// Whether `slot`'s stub Player received a `ReportPinnedWindow` carrying
/// `pinned` since the last take, draining what it received.
fn took_pinned_window_report(
    slot: &std::cell::RefCell<Option<mpsc::Receiver<CtrlCmd>>>,
    pinned: bool,
) -> bool {
    let mut slot = slot.borrow_mut();
    let Some(receiver) = slot.as_mut() else {
        return false;
    };
    receiver.try_iter().any(
        |command| matches!(command, CtrlCmd::ReportPinnedWindow { pinned: sent, .. } if sent == pinned),
    )
}

impl App {
    /// Attach `remote` as the direct peer behind the caller's `sess`, exactly
    /// as the Sessions-panel's direct-remote connect does, so a test that
    /// crafts the Session's identity (its id, its endpoint command) installs
    /// that same connection. `peer_events` carries what the peer sends.
    #[cfg(any(test, feature = "test"))]
    pub fn attach_direct_peer_for_test(
        &mut self,
        sess: &mbv_emby::SessionInfo,
        remote: mbv_remote_player::RemotePlayer,
        peer_events: LinkId,
        endpoint: &mbv_remote_player::DaemonEndpoint,
    ) {
        self.switch_to_direct_remote(sess, remote, peer_events, endpoint);
    }

    /// Restore local playback mode through the production path, as the
    /// transfer teardown does after a peer link is lost.
    #[cfg(any(test, feature = "test"))]
    pub fn restore_local_mode_for_test(&mut self, status: &str) {
        self.restore_local_mode(status, RemoteExit::Left);
    }

    /// Detach the direct peer through the production path, as a user leaving
    /// remote control does.
    #[cfg(any(test, feature = "test"))]
    pub fn disconnect_remote_for_test(&mut self) {
        self.disconnect_remote();
    }

    /// Note that this run attached a direct peer: the connection fact the
    /// teardown reads when it decides what the saved remote target was.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_direct_remote_connected_for_test(&mut self) {
        self.direct_remote_connected = true;
    }

    /// Hold `output` as the Player's reported playback output, as the Owner's
    /// status reports it: the Cast or Emby Session output a transfer reads at
    /// its attach.
    #[cfg(any(test, feature = "test"))]
    pub fn set_player_output_for_test(&mut self, output: mbv_ctrl::OutputState) {
        self.player.remote().update_playback_output_for_test(output);
    }

    /// Hold `route` as the Service library route this run navigated, as a
    /// routed remote control leaves it: the route the teardown persists.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_active_route_for_test(&mut self, route: Option<String>) {
        self.active_route = route;
    }

    /// Suspend `player` as the home Player link, delivering its events to
    /// `player_link`, exactly as a peer attach leaves the home link: what a
    /// test that holds the home stub daemon observes its suspended link
    /// receives.
    #[cfg(any(test, feature = "test"))]
    pub fn suspend_home_link_for_test(
        &mut self,
        player: mbv_player::PlayerProxy,
        player_link: LinkId,
    ) {
        self.suspended_local = Some(crate::app::state::playback::SuspendedLocalSession {
            player,
            player_link,
        });
    }

    /// Drop the suspended home link, as a home-link loss behind an active
    /// peer attachment leaves the link: `None`, with no restore the real
    /// disconnect path runs.
    #[cfg(any(test, feature = "test"))]
    pub fn drop_suspended_home_link_for_test(&mut self) {
        self.suspended_local = None;
    }

    /// Disconnect the suspended home link's Player, as the test's own stub
    /// daemon teardown does before it joins the daemon thread.
    #[cfg(any(test, feature = "test"))]
    pub fn suspended_home_remote_disconnect_for_test(&mut self) {
        if let Some(link) = self.suspended_local.as_ref() {
            link.player.remote().disconnect();
        }
    }
}

thread_local! {
    /// What the fixture's active stub Player received. Per thread, so two
    /// tests running side by side never read each other's commands.
    static ACTIVE_COMMANDS: std::cell::RefCell<Option<mpsc::Receiver<CtrlCmd>>> =
        const { std::cell::RefCell::new(None) };
    /// What the fixture's suspended home stub Player received.
    static HOME_COMMANDS: std::cell::RefCell<Option<mpsc::Receiver<CtrlCmd>>> =
        const { std::cell::RefCell::new(None) };
}
