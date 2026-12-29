//! The Owner's one GUI window on its ctrl path (add-gui-inline-video task 10.2,
//! design D16, D18): the answer a launch's `FocusGuiWindow` receives, the pin
//! request that precedes it, and the role gate the packaged owner puts in front
//! of it. The hello-side refusal is asserted in `core_ctrl_spawn/tests.rs`.

use super::*;

/// Attaches one local GUI window that advertised `single-gui-window` and
/// `pinned-window`, reporting `pinned`. Returns the receiver of the events the
/// Owner sends it.
fn attach_gui_window(clients: &mut CtrlClients, pinned: bool) -> mpsc::Receiver<CtrlOutbound> {
    let (tx, rx) = mpsc::channel();
    let id = clients.connect_with_role(
        tx,
        CtrlTransport::Local,
        false,
        false,
        crate::ctrl::PeerHelloCapabilities {
            pinned_window: crate::ctrl::PinnedWindow::Supported,
            single_gui_window: crate::ctrl::Capability::Supported,
            ..crate::ctrl::PeerHelloCapabilities::default()
        },
        crate::ctrl::CtrlConnectionRole::Client,
    );
    clients.set_pinned_window_reported(id, pinned, false);
    rx
}

/// Connects the launch's own `OwnerAction` connection: it sends the focus
/// request and receives the answer.
fn connect_launch(clients: &mut CtrlClients) -> crate::CtrlClientId {
    let (tx, _rx) = mpsc::channel();
    clients.connect_with_role(
        tx,
        CtrlTransport::Local,
        false,
        false,
        crate::ctrl::PeerHelloCapabilities::default(),
        crate::ctrl::CtrlConnectionRole::OwnerAction,
    )
}

/// The registry and Owner state one `FocusGuiWindow` runs against.
struct FocusHarness {
    player: mbv_player::Player,
    client: Arc<Mutex<EmbyClient>>,
    owner: DaemonPlayerOwner,
    shared_queue: SharedQueueState,
    registry: Arc<Mutex<CtrlClients>>,
    /// The launch's own connection, which sends the request.
    client_id: crate::CtrlClientId,
    merged_tx: mpsc::Sender<DaemonEvent>,
    reply_tx: mpsc::Sender<CtrlOutbound>,
    reply_rx: mpsc::Receiver<CtrlOutbound>,
    /// The attached GUI window's connection, when the harness attached one.
    window_rx: Option<mpsc::Receiver<CtrlOutbound>>,
    role: crate::DaemonRole,
}

impl FocusHarness {
    /// A harness with a GUI window reporting `pinned`, or with none attached.
    fn new(role: crate::DaemonRole, window: Option<bool>) -> Self {
        let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
        let registry = Arc::new(Mutex::new(test_clients(merged_tx.clone())));
        let window_rx =
            window.map(|pinned| attach_gui_window(&mut registry.lock().unwrap(), pinned));
        let client_id = connect_launch(&mut registry.lock().unwrap());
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
            window_rx,
            role,
        }
    }

    /// Runs one focus request through the role-gated ctrl handler.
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
                filesystem_share: None,
            },
        );
    }

    /// The next event the Owner sent the launch's connection.
    fn recv(&self) -> CtrlEvent {
        recv_event(&self.reply_rx)
    }

    /// Every event the Owner sent the attached GUI window.
    fn window_events(&self) -> Vec<CtrlEvent> {
        let window_rx = self.window_rx.as_ref().expect("a GUI window is attached");
        std::iter::from_fn(|| window_rx.try_recv().ok())
            .filter_map(|outbound| match outbound {
                CtrlOutbound::Event(json) => serde_json::from_str(&json).ok(),
                CtrlOutbound::Flush(_) => None,
            })
            .collect()
    }
}

/// Contract: add-gui-inline-video design D18 — a launch's focus request asks
/// the attached GUI window to come forward with the launch's token and answers
/// `GuiWindowFocused`, so the launch exits without opening a second window.
#[test]
fn a_launch_brings_the_attached_gui_window_forward() {
    let mut harness = FocusHarness::new(crate::DaemonRole::Local, Some(false));

    harness.run(CtrlCmd::FocusGuiWindow {
        activation_token: Some("token-launch".to_string()),
        pin: false,
    });

    assert!(matches!(harness.recv(), CtrlEvent::GuiWindowFocused));
    let events = harness.window_events();
    assert_eq!(events.len(), 1, "the window is asked once: {events:?}");
    let CtrlEvent::FocusWindow { activation_token } = &events[0] else {
        panic!("expected a focus request, got {:?}", events[0]);
    };
    assert_eq!(activation_token.as_deref(), Some("token-launch"));
}

/// Contract: spec gui-single-window "No window is open" — with no GUI window
/// attached the Owner answers `NoGuiWindow`, so the launch opens its own.
#[test]
fn a_launch_with_no_gui_window_attached_is_answered_no_gui_window() {
    let mut harness = FocusHarness::new(crate::DaemonRole::Local, None);

    harness.run(CtrlCmd::FocusGuiWindow {
        activation_token: Some("token-launch".to_string()),
        pin: false,
    });

    assert!(matches!(harness.recv(), CtrlEvent::NoGuiWindow));
}

/// Contract: spec gui-single-window "A pinned launch pins the open window" —
/// a pinned launch pins an unpinned window through the existing pin path, and
/// only then asks it to come forward.
#[test]
fn a_pinned_launch_pins_an_unpinned_window_before_it_comes_forward() {
    let mut harness = FocusHarness::new(crate::DaemonRole::Local, Some(false));

    harness.run(CtrlCmd::FocusGuiWindow {
        activation_token: None,
        pin: true,
    });

    let events = harness.window_events();
    assert!(
        matches!(
            events.first(),
            Some(CtrlEvent::SetPinnedWindow { pinned: true })
        ),
        "the window pins first: {events:?}"
    );
    assert!(
        matches!(events.get(1), Some(CtrlEvent::FocusWindow { .. })),
        "the window comes forward second: {events:?}"
    );
    assert_eq!(events.len(), 2, "nothing else is sent: {events:?}");
    assert!(matches!(harness.recv(), CtrlEvent::GuiWindowFocused));
}

/// Contract: spec gui-single-window "A pinned window shows its panel" — a
/// window that already reports pinned is asked only to come forward, so a
/// pinned launch changes no panel.
#[test]
fn a_pinned_launch_leaves_a_pinned_window_pinned() {
    let mut harness = FocusHarness::new(crate::DaemonRole::Local, Some(true));

    harness.run(CtrlCmd::FocusGuiWindow {
        activation_token: None,
        pin: true,
    });

    let events = harness.window_events();
    assert!(
        matches!(events.as_slice(), [CtrlEvent::FocusWindow { .. }]),
        "a pinned window is asked only to come forward: {events:?}"
    );
}

/// Contract: design D16, D18 — one GUI window is a local-Owner rule, so a
/// packaged `mbvd` refuses the focus request with one reason and asks no
/// window.
#[test]
fn the_packaged_owner_refuses_the_focus_request() {
    let mut harness = FocusHarness::new(crate::DaemonRole::Packaged, Some(false));

    harness.run(CtrlCmd::FocusGuiWindow {
        activation_token: None,
        pin: false,
    });

    let reply = harness.recv();
    let CtrlEvent::CommandRejected(reason) = reply else {
        panic!("expected a rejection, got {reply:?}");
    };
    assert_eq!(
        reason,
        "a single GUI window is supported only by the Stay-alive owner"
    );
    assert!(
        harness.window_events().is_empty(),
        "the refused request asks no window"
    );
}
