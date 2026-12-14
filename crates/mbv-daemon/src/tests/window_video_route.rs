//! The window video route on the Owner's ctrl path (add-gui-inline-video tasks
//! 5.1, 5.2): the offer and withdrawal the ctrl handler records, and the role
//! gate the packaged owner puts in front of all four route commands. The route
//! value's own behavior — the core request, its reply, and the withdrawal — is
//! asserted in `ctrl/tests.rs`.

use super::*;
use crate::window_video::WindowVideoCoreOutcome;

/// Connects one local Client that advertised `window-video-route`, returning its
/// id and the receiver of the events the Owner sends it.
pub(super) fn connect_route_host(
    clients: &mut CtrlClients,
) -> (crate::CtrlClientId, mpsc::Receiver<CtrlOutbound>) {
    let (tx, rx) = mpsc::channel();
    let id = clients.connect_with_role(
        tx,
        CtrlTransport::Local,
        false,
        false,
        crate::ctrl::PeerHelloCapabilities {
            window_video_route: crate::ctrl::Capability::Supported,
            ..crate::ctrl::PeerHelloCapabilities::default()
        },
        crate::ctrl::CtrlConnectionRole::Client,
    );
    (id, rx)
}

/// One Controller connection that advertised `window-video-route`, with the
/// registry and Owner state a route command runs against.
struct RouteHarness {
    player: mbv_player::Player,
    client: Arc<Mutex<EmbyClient>>,
    owner: DaemonPlayerOwner,
    shared_queue: SharedQueueState,
    registry: Arc<Mutex<CtrlClients>>,
    client_id: crate::CtrlClientId,
    merged_tx: mpsc::Sender<DaemonEvent>,
    reply_tx: mpsc::Sender<CtrlOutbound>,
    reply_rx: mpsc::Receiver<CtrlOutbound>,
    /// The holder's own connection: kept open for the length of a test, so the
    /// core request reaches it.
    holder_rx: mpsc::Receiver<CtrlOutbound>,
    role: crate::DaemonRole,
}

impl RouteHarness {
    /// A harness whose one attached Client holds the route capability.
    fn new(role: crate::DaemonRole) -> Self {
        let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
        let registry = Arc::new(Mutex::new(test_clients(merged_tx.clone())));
        let (client_id, holder_rx) = connect_route_host(&mut registry.lock().unwrap());
        let (reply_tx, reply_rx) = mpsc::channel();
        Self {
            player: cold_player(),
            client: Arc::new(Mutex::new(EmbyClient::new(Config::default()))),
            owner: DaemonPlayerOwner::default(),
            shared_queue: shared_queue_state(),
            registry,
            client_id,
            merged_tx,
            reply_tx,
            reply_rx,
            holder_rx,
            role,
        }
    }

    /// Runs one route command through the role-gated ctrl handler.
    fn run(&mut self, cmd: CtrlCmd) {
        handle_ctrl_for_role(
            cmd,
            CtrlContext {
                reply_tx: &self.reply_tx,
                client_id: self.client_id,
                client: &self.client,
                player: &self.player,
                audio_only: false,
                owner: &mut self.owner,
                shared_queue: &self.shared_queue,
                ctrl_clients: &self.registry,
                audiobookshelf: None,
                subsonic: None,
                snapclient: None,
                merged_tx: &self.merged_tx,
                owner_settings: crate::owner_settings::fixed_reader(false),
                role: self.role,
                op: std::cell::Cell::new(None),
            },
        );
    }

    /// Whether the Owner holds a route.
    fn route_held(&self) -> bool {
        self.registry.lock().unwrap().window_video_route.is_some()
    }

    /// The next reply the Owner sent the requesting connection.
    fn recv(&self) -> CtrlEvent {
        recv_event(&self.reply_rx)
    }
}

/// Contract: add-gui-inline-video design D5, D6 — a Local offer records the
/// route, and the withdrawal clears it.
#[test]
fn a_local_offer_then_a_withdrawal_leaves_no_route() {
    let mut harness = RouteHarness::new(crate::DaemonRole::Local);

    harness.run(CtrlCmd::WindowVideoRouteOffer);
    assert!(harness.route_held());

    harness.run(CtrlCmd::WindowVideoRouteWithdraw);
    assert!(!harness.route_held());
}

/// Contract: add-gui-inline-video design D6 — the route ends with its holder's
/// connection, so an offer followed by that connection's close leaves no route.
#[test]
fn an_offer_ends_when_the_holder_connection_closes() {
    let mut harness = RouteHarness::new(crate::DaemonRole::Local);
    harness.run(CtrlCmd::WindowVideoRouteOffer);
    assert!(harness.route_held());

    harness.registry.lock().unwrap().remove(harness.client_id);

    assert!(!harness.route_held());
}

/// Contract: add-gui-inline-video design D6 — the route is a local-Owner
/// feature, so a packaged `mbvd` refuses every one of its four commands with
/// one reason and records no route.
#[test]
fn the_packaged_owner_refuses_every_route_command() {
    for cmd in [
        CtrlCmd::WindowVideoRouteOffer,
        CtrlCmd::WindowVideoRouteWithdraw,
        CtrlCmd::WindowVideoCoreReady { run: 1 },
        CtrlCmd::WindowVideoCoreFailed {
            run: 1,
            reason: "no GL renderer".to_string(),
        },
    ] {
        let mut harness = RouteHarness::new(crate::DaemonRole::Packaged);
        harness.run(cmd);

        let reply = harness.recv();
        let CtrlEvent::CommandRejected(reason) = reply else {
            panic!("expected a rejection, got {reply:?}");
        };
        assert_eq!(
            reason,
            "the window video route is supported only by the Stay-alive owner"
        );
        assert!(!harness.route_held());
    }
}

/// Contract: add-gui-inline-video design D3, D6 — the core request reaches the
/// holder's own connection, and the `ready` command it answers with reaches the
/// waiting start.
#[test]
fn the_ready_command_reaches_the_waiting_start() {
    let mut harness = RouteHarness::new(crate::DaemonRole::Local);
    harness.run(CtrlCmd::WindowVideoRouteOffer);
    let route = harness
        .registry
        .lock()
        .unwrap()
        .window_video_route
        .clone()
        .expect("the offer holds the route");
    let wait = route
        .request_core("/run/mpv.sock".to_string(), Vec::new())
        .expect("the holder receives the core request");
    let run = wait.run();

    let held = harness
        .holder_rx
        .try_recv()
        .expect("the holder receives the core request");
    let CtrlOutbound::Event(json) = held else {
        panic!("expected a control event");
    };
    let request: CtrlEvent = serde_json::from_str(&json).unwrap();
    assert!(
        matches!(request, CtrlEvent::WindowVideoCoreRequest { run: asked, .. } if asked == run),
        "the holder receives the request for run {run}, got {request:?}"
    );

    harness.run(CtrlCmd::WindowVideoCoreReady { run });

    assert_eq!(
        wait.replies()
            .recv()
            .expect("the start receives the reply")
            .outcome,
        WindowVideoCoreOutcome::Ready
    );
}

/// Drops the whole registry — its connections and the route it records — so the
/// only thing left that can keep the holder's channel open is the Player's copy
/// of the route.
fn drop_registry(harness: &mut RouteHarness) {
    let registry = std::mem::take(&mut *harness.registry.lock().unwrap());
    drop(registry);
}

/// Contract: add-gui-inline-video design D5 — an offer installs the route on the
/// Player, so the Owner's next video run starts on that window instead of an mpv
/// child. The Player's copy of the route holds the holder's sender, so the still
/// open channel is the observable.
#[test]
fn a_local_offer_installs_the_route_on_the_player() {
    let mut harness = RouteHarness::new(crate::DaemonRole::Local);

    harness.run(CtrlCmd::WindowVideoRouteOffer);

    drop_registry(&mut harness);
    assert!(holder_connected(&harness.holder_rx));
}

/// Contract: add-gui-inline-video design D5, D6 — a withdrawal clears the Player's
/// route, so a run after it spawns its own child instead of asking a window that
/// withdrew.
#[test]
fn a_withdrawal_clears_the_player_route() {
    let mut harness = RouteHarness::new(crate::DaemonRole::Local);
    harness.run(CtrlCmd::WindowVideoRouteOffer);

    harness.run(CtrlCmd::WindowVideoRouteWithdraw);

    drop_registry(&mut harness);
    assert!(!holder_connected(&harness.holder_rx));
}
