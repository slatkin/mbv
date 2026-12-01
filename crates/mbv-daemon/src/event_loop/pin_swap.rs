//! Pin-swap state machine for the daemon event loop (tray-pin-swap design
//! D3). One swap runs at a time: the machine picks the direction and the
//! target Client from the ctrl registry, asks the runtime hook for the
//! replacement command, waits for the target's `SwapPrepared`, then spawns
//! the replacement and waits for it to attach (the admission exception,
//! task 3.4, completes the swap). Every failure path notifies and returns
//! the machine to `Idle`, leaving the old Client attached.

use crate::DaemonEvent;
use crate::core::{NotifyHook, SwapCommandHook, SwapDirection};
use crate::ctrl::{ClientRegistry, CtrlClientId, SwapSurface};
use mbv_ctrl::{CtrlEvent, SWAP_TOKEN_ENV};
use std::process::Command;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A swap must complete — the replacement Client attached — within this
/// window of the click (design D3). One deadline covers both the Prepare
/// phase and the wait for the replacement to attach.
const SWAP_DEADLINE: Duration = Duration::from_secs(10);

/// The reason a second start returns while a swap is in flight (spec
/// pin-swap "Second click during a swap").
const BUSY_MESSAGE: &str = "a panel swap is already running";

/// The reason a second `open` returns while an Open launch is in flight
/// (spec pin-swap "Open shares the Pin swap launch rules").
const OPEN_BUSY_MESSAGE: &str = "mbv is already opening";

/// The one-shot admission token of the swap currently `Awaiting` its
/// replacement (tray-pin-swap design D4). The machine publishes it when it
/// spawns the replacement and clears it whenever the swap leaves `Awaiting`;
/// the ctrl admission path consumes it when a Hello presents it, so it works
/// for one connection only. Shared behind an `Arc` because admission runs on
/// the per-connection ctrl threads, not on the event loop.
#[derive(Default)]
pub(crate) struct PendingSwapToken {
    token: Mutex<Option<String>>,
}

impl PendingSwapToken {
    pub(crate) fn publish(&self, token: String) {
        *self.token.lock().unwrap() = Some(token);
    }

    /// Consumes the pending token when `candidate` matches it. `true` means
    /// this Hello is the replacement Client attaching; the token is spent —
    /// a second presenting Hello finds nothing pending.
    pub(crate) fn take_matching(&self, candidate: Option<&str>) -> bool {
        let mut pending = self.token.lock().unwrap();
        let matched = candidate.is_some() && pending.as_deref() == candidate;
        if matched {
            *pending = None;
        }
        matched
    }

    fn clear(&self) {
        *self.token.lock().unwrap() = None;
    }
}

/// What the launch in flight is for. `Preparing` is always a swap (it has a
/// target and waits for `SwapPrepared`), so `LaunchKind` lives on `Awaiting`
/// only (spec pin-swap "Open shares the Pin swap launch rules").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LaunchKind {
    /// Replace one Client with another (the Pin swap).
    Swap,
    /// Start a fresh GUI Client window with no effect on any attached Client.
    Open,
}

impl LaunchKind {
    /// The busy refusal for a second request while this kind is in flight.
    fn busy(self) -> &'static str {
        match self {
            LaunchKind::Swap => BUSY_MESSAGE,
            LaunchKind::Open => OPEN_BUSY_MESSAGE,
        }
    }

    /// The abandon reason when the deadline passes before the launch
    /// attaches.
    fn timed_out(self) -> &'static str {
        match self {
            LaunchKind::Swap => "panel swap timed out; the old client stays attached",
            LaunchKind::Open => "opening mbv timed out",
        }
    }

    /// The abandon reason when the replacement process could not start.
    fn spawn_failed(self, program: &str, error: &std::io::Error) -> String {
        match self {
            LaunchKind::Swap => format!("panel swap could not start {program}: {error}"),
            LaunchKind::Open => format!("could not open mbv: could not start {program}: {error}"),
        }
    }

    /// The abandon reason when the replacement process exited before it
    /// attached.
    fn child_failed(self) -> &'static str {
        match self {
            LaunchKind::Swap => "panel swap abandoned: the new client exited before attaching",
            LaunchKind::Open => "opening mbv failed: the new client exited before attaching",
        }
    }

    /// The Owner-log line when the launch process spawns.
    fn spawned_message(self) -> &'static str {
        match self {
            LaunchKind::Swap => "panel swap replacement client spawned",
            LaunchKind::Open => "open window client spawned",
        }
    }

    /// The Owner-log line when the launch process fails to spawn.
    fn spawn_failed_message(self) -> &'static str {
        match self {
            LaunchKind::Swap => "panel swap spawn failed",
            LaunchKind::Open => "open window client spawn failed",
        }
    }
}

/// One swap in flight, from the click to the replacement Client's attach or
/// the abandon (design D3).
enum Phase {
    Idle,
    /// `SwapPrepare` sent; waiting for the target's `SwapPrepared`.
    Preparing {
        target: CtrlClientId,
        command: Command,
        deadline: Instant,
    },
    /// Replacement process spawned; waiting for it to attach (task 3.4's
    /// admission exception consumes the token and completes the swap).
    Awaiting {
        target: Option<CtrlClientId>,
        token: String,
        deadline: Instant,
        kind: LaunchKind,
    },
}

/// The loop's Pin-swap state: the phase, the runtime hooks, and the merged
/// event channel the child-waiter thread reports on. `poll(now)` takes an
/// injected `Instant`, so tests drive the deadline without sleeping.
pub(crate) struct PinSwapState {
    phase: Phase,
    swap_command: SwapCommandHook,
    notify: NotifyHook,
    merged_tx: mpsc::Sender<DaemonEvent>,
    /// Shared with the ctrl admission path (design D4).
    pending_token: Arc<PendingSwapToken>,
}

impl PinSwapState {
    pub(crate) fn new(
        swap_command: SwapCommandHook,
        notify: NotifyHook,
        merged_tx: mpsc::Sender<DaemonEvent>,
        pending_token: Arc<PendingSwapToken>,
    ) -> Self {
        Self {
            phase: Phase::Idle,
            swap_command,
            notify,
            merged_tx,
            pending_token,
        }
    }

    /// Resolves the launch command through the runtime hook, notifying the
    /// user on failure. `launch` names the launch in the Owner log.
    fn resolve_command(
        &self,
        direction: SwapDirection,
        launch: &'static str,
    ) -> Result<Command, String> {
        match (self.swap_command)(direction) {
            Ok(command) => Ok(command),
            Err(reason) => {
                tracing::warn!(
                    name: "daemon.pin_swap.unresolvable",
                    target: "pin_swap",
                    reason = %reason,
                    "{launch} command unresolvable"
                );
                (self.notify)(&reason);
                Err(reason)
            }
        }
    }

    /// The Tray's Pin and Unpin, and the `swap-panel` Owner action (add-gui-pin-window
    /// design D13). The GUI window takes the request first: a pinned GUI window is
    /// unpinned, and an unpinned one is pinned, each by one `SetPinnedWindow`. No
    /// TUI is launched for a GUI window. A pinned TUI panel still swaps back to a
    /// terminal (Unpin, as before). With no pinned surface, the GUI window opens
    /// born pinned. `Err` means the click did nothing: the busy refusal, or an
    /// unresolvable command after the user was notified.
    pub(crate) fn start(
        &mut self,
        now: Instant,
        ctrl_clients: &ClientRegistry,
    ) -> Result<(), String> {
        if !matches!(self.phase, Phase::Idle) {
            return Err(self.busy_message().to_string());
        }
        let deadline = now + SWAP_DEADLINE;
        let clients = ctrl_clients.lock().unwrap();
        if let Some(window) = clients.newest_pinned_window() {
            clients.send_to_client(window, &CtrlEvent::SetPinnedWindow { pinned: false });
            return Ok(());
        }
        if let Some(panel) = clients.newest_swap_client(SwapSurface::Pinned) {
            // The command is resolved before `SwapPrepare` goes out, so an Unpin
            // that cannot run saves nothing and touches no Client (design D5).
            let command = match self.resolve_command(SwapDirection::Unpin, "panel swap") {
                Ok(command) => command,
                Err(reason) => {
                    drop(clients);
                    return Err(reason);
                }
            };
            clients.send_to_client(panel, &CtrlEvent::SwapPrepare);
            tracing::info!(name: "daemon.pin_swap.prepare_sent", target: "pin_swap", client = %panel, direction = ?SwapDirection::Unpin, "SwapPrepare sent to the swap target");
            self.phase = Phase::Preparing {
                target: panel,
                command,
                deadline,
            };
            return Ok(());
        }
        if let Some(window) = clients.newest_unpinned_window() {
            clients.send_to_client(window, &CtrlEvent::SetPinnedWindow { pinned: true });
            return Ok(());
        }
        drop(clients);
        self.open_with(now, SwapDirection::OpenPinned)
    }

    /// The busy refusal for a request while the machine is not `Idle`. The
    /// text names the kind that is in flight: `Preparing` is always a swap.
    fn busy_message(&self) -> &'static str {
        match &self.phase {
            Phase::Idle => BUSY_MESSAGE,
            Phase::Preparing { .. } => LaunchKind::Swap.busy(),
            Phase::Awaiting { kind, .. } => kind.busy(),
        }
    }

    /// Opens a fresh GUI Client window from an Owner action (spec pin-swap
    /// "Open starts a GUI Client"). It reuses the swap launch machine
    /// with no target: no `SwapPrepare` is sent, the registry is not read,
    /// and no attached Client is affected. The replacement attaches with the
    /// one-shot token and the admission path completes the launch as it
    /// completes a swap.
    pub(crate) fn open(&mut self, now: Instant) -> Result<(), String> {
        self.open_with(now, SwapDirection::Open)
    }

    /// Starts a GUI Client window for `direction` (`Open` or `OpenPinned`) with no
    /// target. Shared by `open` and the Tray's Pin with no pinned surface.
    fn open_with(&mut self, now: Instant, direction: SwapDirection) -> Result<(), String> {
        if !matches!(self.phase, Phase::Idle) {
            return Err(self.busy_message().to_string());
        }
        let deadline = now + SWAP_DEADLINE;
        let command = self.resolve_command(direction, "window client")?;
        self.spawn_replacement(command, None, deadline, LaunchKind::Open);
        Ok(())
    }

    /// The target answered `SwapPrepared` (launch state saved): stamp the
    /// one-shot token, spawn, and wait for the replacement to attach. A
    /// `SwapPrepared` from any other Client, or while not `Preparing`, is
    /// ignored.
    pub(crate) fn on_swap_prepared(&mut self, client_id: CtrlClientId) {
        let phase = std::mem::replace(&mut self.phase, Phase::Idle);
        match phase {
            Phase::Preparing {
                target,
                command,
                deadline,
            } if target == client_id => {
                tracing::info!(name: "daemon.pin_swap.prepared", target: "pin_swap", client = %target, "swap target saved launch state; spawning the replacement");
                self.spawn_replacement(command, Some(target), deadline, LaunchKind::Swap);
            }
            other => self.phase = other,
        }
    }

    /// A ctrl Client left. Leaving while `Preparing` abandons the swap — the
    /// target can no longer be replaced. Leaving while `Awaiting` keeps the
    /// swap: it still completes when the replacement attaches (design D3).
    pub(crate) fn on_client_left(&mut self, client_id: CtrlClientId) {
        if let Phase::Preparing { target, .. } = &self.phase
            && *target == client_id
        {
            let reason = "panel swap abandoned: the client being replaced left";
            tracing::warn!(name: "daemon.pin_swap.target_left", target: "pin_swap", client = %client_id, reason);
            self.abandon(reason);
        }
    }

    /// Notifies the user, spends any published token, and returns to `Idle`.
    fn abandon(&mut self, reason: &str) {
        (self.notify)(reason);
        self.pending_token.clear();
        self.phase = Phase::Idle;
    }

    /// The child-waiter thread reports the replacement process's exit. Only
    /// a non-success exit while `Awaiting` abandons the swap: a terminal
    /// emulator that forks and exits 0 is normal and is ignored (design D5).
    pub(crate) fn on_child_exited(&mut self, token: &str, success: bool) {
        let Phase::Awaiting {
            token: pending,
            kind,
            ..
        } = &self.phase
        else {
            return;
        };
        if pending != token || success {
            return;
        }
        let reason = kind.child_failed();
        tracing::warn!(name: "daemon.pin_swap.child_failed", target: "pin_swap", reason);
        self.abandon(reason);
    }

    /// Abandons the swap when the deadline passes without the replacement
    /// attaching (checked with the injected `now`, so tests need no sleep).
    pub(crate) fn poll(&mut self, now: Instant) {
        let (deadline, reason) = match &self.phase {
            Phase::Idle => return,
            Phase::Preparing { deadline, .. } => (*deadline, LaunchKind::Swap.timed_out()),
            Phase::Awaiting { deadline, kind, .. } => (*deadline, kind.timed_out()),
        };
        if now < deadline {
            return;
        }
        tracing::warn!(name: "daemon.pin_swap.timeout", target: "pin_swap", reason);
        self.abandon(reason);
    }

    /// The ctrl admission path consumed the pending token: the replacement
    /// Client attached (tray-pin-swap design D4). The swap completes — the
    /// replaced target is told to quit if it is still attached, and the
    /// machine returns to `Idle`. Any other phase, or a token that does not
    /// match the phase's, is ignored: the phase and the pending token stay
    /// untouched, so a stale admit cannot clear the token of a swap that is
    /// still live.
    pub(crate) fn on_swap_admitted(&mut self, token: &str, ctrl_clients: &ClientRegistry) {
        let matched_target = match &self.phase {
            Phase::Awaiting {
                target,
                token: pending,
                ..
            } if *pending == *token => Some(*target),
            _ => None,
        };
        let Some(target) = matched_target else {
            return;
        };
        self.pending_token.clear();
        self.phase = Phase::Idle;
        let clients = ctrl_clients.lock().unwrap();
        if let Some(target) = target
            && clients.has_client(target)
        {
            clients.send_to_client(target, &CtrlEvent::SwapQuit);
            tracing::info!(name: "daemon.pin_swap.replaced", target: "pin_swap", client = %target, "replacement client attached; SwapQuit sent to the replaced client");
        }
    }

    /// Spawns the replacement with the one-shot token in its environment and
    /// hands the child to a waiter thread that reports the exit status. On a
    /// spawn error the user is notified and the machine returns to `Idle`.
    fn spawn_replacement(
        &mut self,
        mut command: Command,
        target: Option<CtrlClientId>,
        deadline: Instant,
        kind: LaunchKind,
    ) {
        let token = uuid::Uuid::new_v4().to_string();
        command.env(SWAP_TOKEN_ENV, &token);
        match command.spawn() {
            Ok(mut child) => {
                let merged_tx = self.merged_tx.clone();
                let waiter_token = token.clone();
                std::thread::spawn(move || {
                    let success = child.wait().is_ok_and(|status| status.success());
                    let _ = merged_tx.send(DaemonEvent::PinSwapChildExited {
                        token: waiter_token,
                        success,
                    });
                });
                let spawned = kind.spawned_message();
                tracing::info!(
                    name: "daemon.pin_swap.spawned",
                    target: "pin_swap",
                    "{spawned}"
                );
                self.pending_token.publish(token.clone());
                self.phase = Phase::Awaiting {
                    target,
                    token,
                    deadline,
                    kind,
                };
            }
            Err(error) => {
                let program = command.get_program().to_string_lossy();
                let reason = kind.spawn_failed(&program, &error);
                let failed = kind.spawn_failed_message();
                tracing::warn!(
                    name: "daemon.pin_swap.spawn_failed",
                    target: "pin_swap",
                    program = %program,
                    error = %error,
                    "{failed}"
                );
                self.abandon(&reason);
            }
        }
    }
}

#[cfg(test)]
mod tests;
