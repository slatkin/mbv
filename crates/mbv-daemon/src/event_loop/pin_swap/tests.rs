//! Tests of the window launch state (`pin_swap.rs`): the phase transitions,
//! the deadline, and the Tray's routing of Pin and Unpin to the GUI window.

use super::*;
use crate::ctrl::{
    CtrlClients, CtrlConnectionRole, CtrlOutbound, CtrlTransport, PeerHelloCapabilities,
    PinnedWindow,
};

type NotifyCalls = Arc<Mutex<Vec<String>>>;
type AskedDirections = Arc<Mutex<Vec<SwapDirection>>>;

/// The reason the refusing hook gives. No test spawns a process.
const REFUSED: &str = "no GUI client is available";

/// A launch hook that records each direction it is asked for and refuses,
/// so no process spawns.
fn refusing_hook() -> (SwapCommandHook, AskedDirections) {
    let asked: AskedDirections = Arc::new(Mutex::new(Vec::new()));
    let hook: SwapCommandHook = Box::new({
        let asked = Arc::clone(&asked);
        move |direction| {
            asked.lock().unwrap().push(direction);
            Err(REFUSED.to_string())
        }
    });
    (hook, asked)
}

/// A launch state with a refusing hook and a notify recorder.
fn machine() -> (PinSwapState, AskedDirections, NotifyCalls) {
    let (hook, asked) = refusing_hook();
    let calls: NotifyCalls = Arc::new(Mutex::new(Vec::new()));
    let notify: NotifyHook = Box::new({
        let calls = Arc::clone(&calls);
        move |message: &str| calls.lock().unwrap().push(message.to_string())
    });
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let state = PinSwapState::new(
        hook,
        notify,
        merged_tx,
        Arc::new(PendingSwapToken::default()),
    );
    (state, asked, calls)
}

fn empty_registry() -> ClientRegistry {
    Arc::new(Mutex::new(CtrlClients::new(
        mpsc::channel::<DaemonEvent>().0,
        Arc::new(mbv_ctrl::AttachedClientsCell::default()),
        Arc::new(PendingSwapToken::default()),
    )))
}

/// Attaches one local GUI window that reported its pin state. Returns its
/// receiver so a test can read what the window was sent.
fn attach_gui_window(clients: &ClientRegistry, pinned: bool) -> mpsc::Receiver<CtrlOutbound> {
    let (client_tx, client_rx) = mpsc::channel::<CtrlOutbound>();
    let capabilities = PeerHelloCapabilities {
        pinned_window: PinnedWindow::Supported,
        ..PeerHelloCapabilities::default()
    };
    let id = clients.lock().unwrap().connect_with_role(
        client_tx,
        CtrlTransport::Local,
        false,
        false,
        capabilities,
        false,
        CtrlConnectionRole::Client,
    );
    clients
        .lock()
        .unwrap()
        .set_pinned_window_reported(id, pinned, false);
    client_rx
}

/// Attaches one local TUI in a pinned panel: a pinned-surface Client that
/// never advertises `pinned-window`.
fn attach_pinned_tui(clients: &ClientRegistry) -> mpsc::Receiver<CtrlOutbound> {
    let (client_tx, client_rx) = mpsc::channel::<CtrlOutbound>();
    clients.lock().unwrap().connect_with_role(
        client_tx,
        CtrlTransport::Local,
        false,
        false,
        PeerHelloCapabilities::default(),
        true,
        CtrlConnectionRole::Client,
    );
    client_rx
}

/// The first event the Client received, decoded back to a `CtrlEvent`.
fn last_client_event(client_rx: &mpsc::Receiver<CtrlOutbound>) -> Option<CtrlEvent> {
    let event = client_rx.try_recv().ok()?;
    let CtrlOutbound::Event(json) = event else {
        return None;
    };
    serde_json::from_str(&json).ok()
}

fn notified(calls: &NotifyCalls) -> Vec<String> {
    calls.lock().unwrap().clone()
}

/// Contract: add-gui-pin-window design D13 — the Tray's Unpin asks a pinned
/// GUI window to unpin. No launch runs.
#[test]
fn tray_unpin_asks_a_pinned_gui_window_to_unpin() {
    let (mut swap, asked, calls) = machine();
    let clients = empty_registry();
    let window = attach_gui_window(&clients, true);

    swap.start(Instant::now(), &clients).unwrap();

    assert!(matches!(
        last_client_event(&window),
        Some(CtrlEvent::SetPinnedWindow { pinned: false })
    ));
    assert!(asked.lock().unwrap().is_empty());
    assert!(matches!(swap.phase, Phase::Idle));
    assert_eq!(notified(&calls), Vec::<String>::new());
}

/// Contract: add-gui-pin-window design D13 — the Tray's Pin asks an unpinned
/// GUI window to pin. No launch runs.
#[test]
fn tray_pin_asks_an_unpinned_gui_window_to_pin() {
    let (mut swap, asked, _calls) = machine();
    let clients = empty_registry();
    let window = attach_gui_window(&clients, false);

    swap.start(Instant::now(), &clients).unwrap();

    assert!(matches!(
        last_client_event(&window),
        Some(CtrlEvent::SetPinnedWindow { pinned: true })
    ));
    assert!(asked.lock().unwrap().is_empty());
    assert!(matches!(swap.phase, Phase::Idle));
}

/// Contract: add-gui-pin-window design D13 — with no GUI window attached, the
/// Tray's Pin opens the GUI window born pinned, and the user is notified when
/// the launch cannot run.
#[test]
fn tray_pin_with_no_gui_window_opens_a_born_pinned_gui() {
    let (mut swap, asked, calls) = machine();
    let clients = empty_registry();

    let result = swap.start(Instant::now(), &clients);

    assert_eq!(result, Err(REFUSED.to_string()));
    assert_eq!(*asked.lock().unwrap(), vec![SwapDirection::OpenPinned]);
    assert_eq!(notified(&calls), vec![REFUSED.to_string()]);
}

/// Contract: GUI pin supersedes TUI pin (add-gui-pin-window design D13, as
/// amended by the TUI Pin-swap removal). A pinned TUI panel is not a Tray
/// target: Pin opens a GUI window born pinned and sends the TUI nothing.
#[test]
fn tray_pin_ignores_a_pinned_tui_panel() {
    let (mut swap, asked, _calls) = machine();
    let clients = empty_registry();
    let panel = attach_pinned_tui(&clients);

    let result = swap.start(Instant::now(), &clients);

    assert_eq!(result, Err(REFUSED.to_string()));
    assert_eq!(*asked.lock().unwrap(), vec![SwapDirection::OpenPinned]);
    assert!(
        panel.try_recv().is_err(),
        "the TUI panel received a request"
    );
}

/// Contract: spec pin-swap "Open starts a GUI Client" — `open` asks the hook
/// for the GUI command and sends nothing to any attached Client.
#[test]
fn open_resolves_without_touching_attached_clients() {
    let (mut swap, asked, calls) = machine();
    let clients = empty_registry();
    let window = attach_gui_window(&clients, true);

    let result = swap.open(Instant::now());

    assert_eq!(result, Err(REFUSED.to_string()));
    assert_eq!(*asked.lock().unwrap(), vec![SwapDirection::Open]);
    assert!(window.try_recv().is_err(), "open must not reach a Client");
    assert!(matches!(swap.phase, Phase::Idle));
    assert_eq!(notified(&calls), vec![REFUSED.to_string()]);
}

/// Contract: spec pin-swap "Second click during a swap" — a request while a
/// launch is in flight is refused with the busy text, asks no hook, and sends
/// nothing.
#[test]
fn second_click_while_running_is_refused() {
    let (mut swap, asked, _calls) = machine();
    swap.phase = Phase::Awaiting {
        token: "token-open".to_string(),
        deadline: Instant::now(),
    };
    let clients = empty_registry();

    let result = swap.start(Instant::now(), &clients);

    assert_eq!(result, Err(BUSY_MESSAGE.to_string()));
    assert!(asked.lock().unwrap().is_empty());
}

/// Contract: spec pin-swap "Open shares the launch rules" — past the deadline
/// without the window attaching, the launch abandons with the timeout text
/// and the machine returns to `Idle`.
#[test]
fn open_deadline_notifies_opening_timed_out() {
    let (mut swap, _asked, calls) = machine();
    let start = Instant::now();
    swap.phase = Phase::Awaiting {
        token: "token-open".to_string(),
        deadline: start + LAUNCH_DEADLINE,
    };

    swap.poll(start + LAUNCH_DEADLINE);

    assert_eq!(notified(&calls), vec!["opening mbv timed out".to_string()]);
    assert!(matches!(swap.phase, Phase::Idle));
}

/// Contract: tray-pin-swap design D4 — the admission of the launch's token
/// completes the launch and returns the machine to `Idle`, with no notice.
#[test]
fn admitted_launch_returns_to_idle() {
    let (mut swap, _asked, calls) = machine();
    swap.pending_token.publish("token-open".to_string());
    swap.phase = Phase::Awaiting {
        token: "token-open".to_string(),
        deadline: Instant::now(),
    };

    swap.on_admitted("token-open");

    assert!(matches!(swap.phase, Phase::Idle));
    assert!(!swap.pending_token.take_matching(Some("token-open")));
    assert_eq!(notified(&calls), Vec::<String>::new());
}

/// Contract: reviewer finding in tray-pin-swap tasks 3.3–3.4 — a stale admit
/// must not disturb a launch that is still live: the phase and the pending
/// token stay untouched, so the real window can still attach.
#[test]
fn mismatched_admit_leaves_the_live_launch_untouched() {
    let (mut swap, _asked, calls) = machine();
    swap.pending_token.publish("token-live".to_string());
    swap.phase = Phase::Awaiting {
        token: "token-live".to_string(),
        deadline: Instant::now(),
    };

    swap.on_admitted("token-stale");

    assert!(
        matches!(&swap.phase, Phase::Awaiting { token, .. } if token == "token-live"),
        "stale admit disturbed the live launch"
    );
    assert!(swap.pending_token.take_matching(Some("token-live")));
    assert_eq!(notified(&calls), Vec::<String>::new());
}
