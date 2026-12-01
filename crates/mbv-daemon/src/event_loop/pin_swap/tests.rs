//! Tests of the Pin-swap state machine (`pin_swap.rs`): the phase transitions, the
//! deadline, and the Tray's routing of Pin and Unpin.

use super::*;
use crate::ctrl::{
    CtrlClients, CtrlConnectionRole, CtrlOutbound, CtrlTransport, PeerHelloCapabilities,
    PinnedWindow,
};

type NotifyCalls = Arc<Mutex<Vec<String>>>;

/// A swap-command hook that never runs: the returned command is only
/// carried through the `Preparing` phase, never spawned (no real process
/// in the tests that use this hook).
fn fake_command() -> SwapCommandHook {
    Box::new(|_direction| Ok(Command::new("mbv-test-never-spawned")))
}

fn unresolvable_command() -> SwapCommandHook {
    Box::new(|_direction| Err("no terminal is configured".to_string()))
}

fn notify_recorder() -> (NotifyHook, NotifyCalls) {
    let calls: NotifyCalls = Arc::new(Mutex::new(Vec::new()));
    let hook: NotifyHook = Box::new({
        let calls = Arc::clone(&calls);
        move |message: &str| calls.lock().unwrap().push(message.to_string())
    });
    (hook, calls)
}

fn pending_token() -> Arc<PendingSwapToken> {
    Arc::new(PendingSwapToken::default())
}

fn notified(calls: &NotifyCalls) -> Vec<String> {
    calls.lock().unwrap().clone()
}

/// A registry with one local pinned TUI panel attached, plus the receiver
/// of that Client's event stream.
fn registry_with_pinned_panel() -> (ClientRegistry, mpsc::Receiver<CtrlOutbound>) {
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let clients = Arc::new(Mutex::new(CtrlClients::new(
        merged_tx,
        Arc::new(mbv_ctrl::AttachedClientsCell::default()),
        Arc::new(PendingSwapToken::default()),
    )));
    let (client_tx, client_rx) = mpsc::channel::<CtrlOutbound>();
    clients.lock().unwrap().connect_with_role(
        client_tx,
        CtrlTransport::Local,
        false,
        false,
        PeerHelloCapabilities::default(),
        Some(SwapSurface::Pinned),
        CtrlConnectionRole::Client,
    );
    (clients, client_rx)
}

/// A registry with one local GUI window attached that reported its pin
/// state, plus the receiver of its event stream.
fn registry_with_gui_window(pinned: bool) -> (ClientRegistry, mpsc::Receiver<CtrlOutbound>) {
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let clients = Arc::new(Mutex::new(CtrlClients::new(
        merged_tx,
        Arc::new(mbv_ctrl::AttachedClientsCell::default()),
        Arc::new(PendingSwapToken::default()),
    )));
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
        None,
        CtrlConnectionRole::Client,
    );
    clients
        .lock()
        .unwrap()
        .set_pinned_window_reported(id, pinned);
    (clients, client_rx)
}

/// The first event the Client received, decoded back to a `CtrlEvent`.
fn last_client_event(client_rx: &mpsc::Receiver<CtrlOutbound>) -> Option<CtrlEvent> {
    let event = client_rx.try_recv().ok()?;
    let CtrlOutbound::Event(json) = event else {
        return None;
    };
    serde_json::from_str(&json).ok()
}

/// Contract: spec pin-swap "New Client never attaches" — past the 10 s
/// deadline the swap abandons, the user is notified that it timed out,
/// and the machine is idle again so a later click can start a swap.
#[test]
fn deadline_abandons_and_notifies() {
    let (clients, client_rx) = registry_with_pinned_panel();
    let (notify, calls) = notify_recorder();
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let mut swap = PinSwapState::new(fake_command(), notify, merged_tx, pending_token());
    let start = Instant::now();

    swap.start(start, &clients).unwrap();
    assert!(matches!(
        last_client_event(&client_rx),
        Some(CtrlEvent::SwapPrepare)
    ));

    swap.poll(start);
    assert!(matches!(swap.phase, Phase::Preparing { .. }));

    swap.poll(start + SWAP_DEADLINE);
    let messages = notified(&calls);
    assert_eq!(messages.len(), 1);
    assert!(messages[0].contains("timed out"));
    assert!(matches!(swap.phase, Phase::Idle));
    // Not busy any more: a later click starts a swap instead of being
    // refused.
    swap.start(start + SWAP_DEADLINE, &clients).unwrap();
}

/// Contract: spec pin-swap "Second click during a swap" — a request while
/// the machine is not `Idle` starts nothing and returns the busy refusal.
#[test]
fn second_click_while_running_is_refused() {
    let (clients, client_rx) = registry_with_pinned_panel();
    let (notify, calls) = notify_recorder();
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let mut swap = PinSwapState::new(fake_command(), notify, merged_tx, pending_token());
    let now = Instant::now();

    swap.start(now, &clients).unwrap();
    let busy = swap.start(now, &clients);

    assert_eq!(busy, Err(BUSY_MESSAGE.to_string()));
    // Still exactly one `SwapPrepare`: the refused click sent nothing.
    assert!(matches!(
        last_client_event(&client_rx),
        Some(CtrlEvent::SwapPrepare)
    ));
    assert!(client_rx.try_recv().is_err());
    assert_eq!(notified(&calls), Vec::<String>::new());
    assert!(matches!(swap.phase, Phase::Preparing { .. }));
}

/// Contract: spec pin-swap "Neither set" — an unresolvable command
/// notifies the user with the reason, sends no `SwapPrepare`, and the
/// machine stays idle.
#[test]
fn unresolvable_command_notifies_without_swapping() {
    let (clients, client_rx) = registry_with_pinned_panel();
    let (notify, calls) = notify_recorder();
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let mut swap = PinSwapState::new(unresolvable_command(), notify, merged_tx, pending_token());
    let now = Instant::now();

    let result = swap.start(now, &clients);

    assert_eq!(result, Err("no terminal is configured".to_string()));
    assert_eq!(
        notified(&calls),
        vec!["no terminal is configured".to_string()]
    );
    assert!(client_rx.try_recv().is_err());
    assert!(matches!(swap.phase, Phase::Idle));
}

/// Contract: tray-pin-swap design D4 / task 3.4 — when the replacement
/// Client attaches (the admission path consumed the pending token), the
/// replaced target is told to quit and the machine returns to `Idle`, so
/// a later click can start a new swap.
#[test]
fn swap_admitted_sends_swap_quit_to_the_target_and_returns_to_idle() {
    let (clients, client_rx) = registry_with_pinned_panel();
    let (notify, calls) = notify_recorder();
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let mut swap = PinSwapState::new(fake_command(), notify, merged_tx, pending_token());
    let target = clients
        .lock()
        .unwrap()
        .newest_swap_client(SwapSurface::Pinned);
    swap.phase = Phase::Awaiting {
        target,
        token: "token-1".to_string(),
        deadline: Instant::now(),
        kind: LaunchKind::Swap,
    };

    swap.on_swap_admitted("token-1", &clients);

    assert!(matches!(
        last_client_event(&client_rx),
        Some(CtrlEvent::SwapQuit)
    ));
    assert!(matches!(swap.phase, Phase::Idle));
    assert_eq!(notified(&calls), Vec::<String>::new());
}

/// Contract: reviewer finding in tray-pin-swap tasks 3.3–3.4 — a stale
/// or mismatched `SwapPrepared`-style admit must not disturb a swap that
/// is still live: the phase and the pending token stay untouched, so the
/// real replacement can still attach and complete the swap.
#[test]
fn mismatched_admit_leaves_the_live_swap_untouched() {
    let (clients, client_rx) = registry_with_pinned_panel();
    let (notify, calls) = notify_recorder();
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let pending = pending_token();
    let mut swap = PinSwapState::new(fake_command(), notify, merged_tx, Arc::clone(&pending));
    let target = clients
        .lock()
        .unwrap()
        .newest_swap_client(SwapSurface::Pinned);
    swap.phase = Phase::Awaiting {
        target,
        token: "token-live".to_string(),
        deadline: Instant::now(),
        kind: LaunchKind::Swap,
    };
    pending.publish("token-live".to_string());

    swap.on_swap_admitted("token-stale", &clients);

    assert!(
        matches!(&swap.phase, Phase::Awaiting { token, .. } if token == "token-live"),
        "stale admit disturbed the live swap"
    );
    assert!(pending.take_matching(Some("token-live")));
    assert!(client_rx.try_recv().is_err());
    assert_eq!(notified(&calls), Vec::<String>::new());
}

/// Contract: spec pin-swap "Open starts a terminal Client" — `open`
/// asks the hook for the terminal command without reading the registry:
/// when the command is unresolvable it notifies, sends no `SwapPrepare`,
/// and stays idle. (Hermetic: the hook refuses, so no process spawns.)
#[test]
fn open_resolves_without_touching_attached_clients() {
    let (_clients, client_rx) = registry_with_pinned_panel();
    let (notify, calls) = notify_recorder();
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let hook: SwapCommandHook = Box::new({
        let asked = Arc::clone(&asked);
        move |direction| {
            asked.lock().unwrap().push(direction);
            Err("no terminal is configured".to_string())
        }
    });
    let mut swap = PinSwapState::new(hook, notify, merged_tx, pending_token());
    let now = Instant::now();

    let result = swap.open(now);

    assert_eq!(result, Err("no terminal is configured".to_string()));
    assert_eq!(*asked.lock().unwrap(), vec![SwapDirection::Open]);
    assert!(
        client_rx.try_recv().is_err(),
        "open must not send SwapPrepare"
    );
    assert!(matches!(swap.phase, Phase::Idle));
    assert_eq!(
        notified(&calls),
        vec!["no terminal is configured".to_string()]
    );
}

/// Contract: spec pin-swap "Open starts a terminal Client" — the admit
/// of an Open launch's one-shot token completes the launch without a
/// `SwapQuit` (nothing is being replaced) and returns the machine to
/// `Idle`.
#[test]
fn open_admit_completes_without_swap_quit() {
    let (clients, client_rx) = registry_with_pinned_panel();
    let (notify, calls) = notify_recorder();
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let pending = pending_token();
    let mut swap = PinSwapState::new(fake_command(), notify, merged_tx, Arc::clone(&pending));
    pending.publish("token-open".to_string());
    swap.phase = Phase::Awaiting {
        target: None,
        token: "token-open".to_string(),
        deadline: Instant::now(),
        kind: LaunchKind::Open,
    };

    swap.on_swap_admitted("token-open", &clients);

    assert!(
        client_rx.try_recv().is_err(),
        "admit must not send SwapQuit"
    );
    assert!(matches!(swap.phase, Phase::Idle));
    assert_eq!(notified(&calls), Vec::<String>::new());
}

/// Contract: spec pin-swap "Open shares the Pin swap launch rules" —
/// past the deadline without the replacement attaching, the Open launch
/// abandons with the Open timeout text and the machine returns to `Idle`.
#[test]
fn open_deadline_notifies_opening_timed_out() {
    let (notify, calls) = notify_recorder();
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let mut swap = PinSwapState::new(fake_command(), notify, merged_tx, pending_token());
    let start = Instant::now();
    swap.phase = Phase::Awaiting {
        target: None,
        token: "token-open".to_string(),
        deadline: start + SWAP_DEADLINE,
        kind: LaunchKind::Open,
    };

    swap.poll(start + SWAP_DEADLINE);

    assert_eq!(notified(&calls), vec!["opening mbv timed out".to_string()]);
    assert!(matches!(swap.phase, Phase::Idle));
}
/// Contract: add-gui-pin-window design D13 — the Tray's Unpin asks a pinned
/// GUI window to unpin, and no TUI is launched or swapped.
#[test]
fn tray_unpin_asks_a_pinned_gui_window_to_unpin() {
    let (clients, client_rx) = registry_with_gui_window(true);
    let (notify, calls) = notify_recorder();
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let mut swap = PinSwapState::new(fake_command(), notify, merged_tx, pending_token());

    swap.start(Instant::now(), &clients).unwrap();

    assert!(matches!(
        last_client_event(&client_rx),
        Some(CtrlEvent::SetPinnedWindow { pinned: false })
    ));
    assert!(matches!(swap.phase, Phase::Idle));
    assert_eq!(notified(&calls), Vec::<String>::new());
}

/// Contract: add-gui-pin-window design D13 — the Tray's Pin asks an unpinned
/// GUI window to pin, and it never starts a `mbv-tui --pin` replacement.
#[test]
fn tray_pin_asks_an_unpinned_gui_window_to_pin() {
    let (clients, client_rx) = registry_with_gui_window(false);
    let (notify, _calls) = notify_recorder();
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let mut swap = PinSwapState::new(fake_command(), notify, merged_tx, pending_token());

    swap.start(Instant::now(), &clients).unwrap();

    assert!(matches!(
        last_client_event(&client_rx),
        Some(CtrlEvent::SetPinnedWindow { pinned: true })
    ));
    assert!(matches!(swap.phase, Phase::Idle));
}

/// Contract: add-gui-pin-window design D13 — with no pinned surface, the
/// Tray's Pin opens the GUI window born pinned: the hook resolves
/// `OpenPinned`, and no `SwapPrepare` goes to any Client.
#[test]
fn tray_pin_with_no_gui_window_opens_a_born_pinned_gui() {
    let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
    let (notify, _calls) = notify_recorder();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let hook: SwapCommandHook = Box::new({
        let asked = Arc::clone(&asked);
        move |direction| {
            asked.lock().unwrap().push(direction);
            Err("no terminal is configured".to_string())
        }
    });
    let mut swap = PinSwapState::new(hook, notify, merged_tx, pending_token());
    let clients = Arc::new(Mutex::new(CtrlClients::new(
        mpsc::channel::<DaemonEvent>().0,
        Arc::new(mbv_ctrl::AttachedClientsCell::default()),
        Arc::new(PendingSwapToken::default()),
    )));

    let result = swap.start(Instant::now(), &clients);

    assert_eq!(result, Err("no terminal is configured".to_string()));
    assert_eq!(*asked.lock().unwrap(), vec![SwapDirection::OpenPinned]);
}
