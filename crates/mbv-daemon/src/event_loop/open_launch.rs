//! GUI window launch state for the daemon event loop (tray-pin-swap design
//! D3, as amended by add-gui-pin-window D13). The Tray's Pin with no
//! attached GUI window and the `Open` Owner action start one GUI Client
//! window at a time. The Tray's Pin and Unpin of an attached GUI window are
//! `SetPinnedWindow` requests and never reach this machine's launch path.
//! The launched window attaches with the one-shot token, and the admission
//! path completes the launch (design D4). A launch that fails notifies the
//! user and returns the machine to `Idle`.
//!
//! The TUI Pin swap is removed: no Client is replaced, and no Client is asked
//! to prepare or to quit.

use crate::DaemonEvent;
use crate::ctrl::ClientRegistry;
use crate::runtime_hooks::{LaunchFlavor, NotifyHook, OpenCommandHook};
use mbv_ctrl::{CtrlEvent, SWAP_TOKEN_ENV};
use std::process::Command;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A launch must attach within this window of the click (design D3).
const LAUNCH_DEADLINE: Duration = Duration::from_secs(10);

/// The reason a second request returns while a launch is in flight (spec
/// pin-swap "Second click during a swap", as amended).
const BUSY_MESSAGE: &str = "mbv is already opening";

/// The one-shot admission token of the launch currently `Awaiting` its
/// window (tray-pin-swap design D4). The machine publishes it when it
/// spawns the window and clears it whenever the launch leaves `Awaiting`;
/// the ctrl admission path consumes it when a Hello presents it, so it works
/// for one connection only. Shared behind an `Arc` because admission runs on
/// the per-connection ctrl threads, not on the event loop.
#[derive(Default)]
pub(crate) struct PendingOpenToken {
    token: Mutex<Option<String>>,
}

impl PendingOpenToken {
    pub(crate) fn publish(&self, token: String) {
        *self.token.lock().unwrap() = Some(token);
    }

    /// Consumes the pending token when `candidate` matches it. `true` means
    /// this Hello is the launched window attaching; the token is spent — a
    /// second presenting Hello finds nothing pending.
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

/// One launch in flight, from the click to the window's attach or the
/// abandon (design D3).
enum Phase {
    Idle,
    /// The window process spawned; waiting for it to attach. The admission
    /// path consumes the token and completes the launch.
    Awaiting {
        token: String,
        deadline: Instant,
    },
}

/// The loop's window launch state: the phase, the runtime hooks, and the
/// merged event channel the child-waiter thread reports on. `poll(now)` takes
/// an injected `Instant`, so tests drive the deadline without sleeping.
pub(crate) struct OpenLaunchState {
    phase: Phase,
    open_command: OpenCommandHook,
    notify: NotifyHook,
    merged_tx: mpsc::Sender<DaemonEvent>,
    /// Shared with the ctrl admission path (design D4).
    pending_token: Arc<PendingOpenToken>,
}

impl OpenLaunchState {
    pub(crate) fn new(
        open_command: OpenCommandHook,
        notify: NotifyHook,
        merged_tx: mpsc::Sender<DaemonEvent>,
        pending_token: Arc<PendingOpenToken>,
    ) -> Self {
        Self {
            phase: Phase::Idle,
            open_command,
            notify,
            merged_tx,
            pending_token,
        }
    }

    /// Resolves the launch command through the runtime hook, notifying the
    /// user on failure. `launch` names the launch in the Owner log.
    fn resolve_command(
        &self,
        flavor: LaunchFlavor,
        launch: &'static str,
    ) -> Result<Command, String> {
        match (self.open_command)(flavor) {
            Ok(command) => Ok(command),
            Err(reason) => {
                tracing::warn!(
                    name: "daemon.open_launch.unresolvable",
                    target: "open_launch",
                    reason = %reason,
                    "{launch} command unresolvable"
                );
                (self.notify)(&reason);
                Err(reason)
            }
        }
    }

    /// The Tray's Pin and Unpin (add-gui-pin-window design D13). A pinned GUI
    /// window is unpinned, and an unpinned one is pinned, each by one
    /// `SetPinnedWindow`. With no GUI window attached, Pin opens a GUI window
    /// born pinned. A pinned TUI panel is not a Tray target. `Err` means the
    /// click did nothing: the busy refusal, or an unresolvable command after
    /// the user was notified.
    pub(crate) fn start(
        &mut self,
        now: Instant,
        ctrl_clients: &ClientRegistry,
    ) -> Result<(), String> {
        if !matches!(self.phase, Phase::Idle) {
            return Err(BUSY_MESSAGE.to_string());
        }
        let clients = ctrl_clients.lock().unwrap();
        if let Some(window) = clients.newest_pinned_window() {
            clients.send_to_client(window, &CtrlEvent::SetPinnedWindow { pinned: false });
            return Ok(());
        }
        if let Some(window) = clients.newest_unpinned_window() {
            clients.send_to_client(window, &CtrlEvent::SetPinnedWindow { pinned: true });
            return Ok(());
        }
        drop(clients);
        self.open_with(now, LaunchFlavor::Pinned)
    }

    /// Opens a fresh GUI Client window from an Owner action (spec pin-swap
    /// "Open starts a GUI Client"). With a GUI window attached the Owner brings
    /// it forward and starts no program (add-gui-inline-video design D18); with
    /// none attached the new window attaches with the one-shot token and the
    /// admission path completes the launch.
    pub(crate) fn open(
        &mut self,
        now: Instant,
        ctrl_clients: &ClientRegistry,
    ) -> Result<(), String> {
        if ctrl_clients.lock().unwrap().focus_gui_window(None, false) {
            return Ok(());
        }
        self.open_with(now, LaunchFlavor::Open)
    }

    /// Starts a GUI Client window for `flavor` (`Open` or `Pinned`).
    fn open_with(&mut self, now: Instant, flavor: LaunchFlavor) -> Result<(), String> {
        if !matches!(self.phase, Phase::Idle) {
            return Err(BUSY_MESSAGE.to_string());
        }
        let deadline = now + LAUNCH_DEADLINE;
        let command = self.resolve_command(flavor, "window client")?;
        self.spawn_window(command, deadline);
        Ok(())
    }

    /// Notifies the user, spends any published token, and returns to `Idle`.
    fn abandon(&mut self, reason: &str) {
        (self.notify)(reason);
        self.pending_token.clear();
        self.phase = Phase::Idle;
    }

    /// The child-waiter thread reports the window process's exit. Only a
    /// non-success exit while `Awaiting` abandons the launch: a terminal
    /// emulator that forks and exits 0 is normal and is ignored (design D5).
    pub(crate) fn on_child_exited(&mut self, token: &str, success: bool) {
        let Phase::Awaiting { token: pending, .. } = &self.phase else {
            return;
        };
        if pending != token || success {
            return;
        }
        let reason = "opening mbv failed: the new client exited before attaching";
        tracing::warn!(name: "daemon.open_launch.child_failed", target: "open_launch", reason);
        self.abandon(reason);
    }

    /// Abandons the launch when the deadline passes without the window
    /// attaching (checked with the injected `now`, so tests need no sleep).
    pub(crate) fn poll(&mut self, now: Instant) {
        let deadline = match &self.phase {
            Phase::Idle => return,
            Phase::Awaiting { deadline, .. } => *deadline,
        };
        if now < deadline {
            return;
        }
        let reason = "opening mbv timed out";
        tracing::warn!(name: "daemon.open_launch.timeout", target: "open_launch", reason);
        self.abandon(reason);
    }

    /// The ctrl admission path consumed the pending token: the launched
    /// window attached (tray-pin-swap design D4). The launch completes and
    /// the machine returns to `Idle`. A token that does not match the live
    /// launch is ignored: the phase and the pending token stay untouched, so
    /// a stale admit cannot clear the token of a launch still in flight.
    pub(crate) fn on_admitted(&mut self, token: &str) {
        let matched = matches!(
            &self.phase,
            Phase::Awaiting { token: pending, .. } if pending == token
        );
        if !matched {
            return;
        }
        self.pending_token.clear();
        self.phase = Phase::Idle;
        tracing::info!(name: "daemon.open_launch.attached", target: "open_launch", "window client attached");
    }

    /// Spawns the window with the one-shot token in its environment and
    /// hands the child to a waiter thread that reports the exit status. On a
    /// spawn error the user is notified and the machine returns to `Idle`.
    fn spawn_window(&mut self, mut command: Command, deadline: Instant) {
        let token = uuid::Uuid::new_v4().to_string();
        command.env(SWAP_TOKEN_ENV, &token);
        match command.spawn() {
            Ok(mut child) => {
                let merged_tx = self.merged_tx.clone();
                let waiter_token = token.clone();
                std::thread::spawn(move || {
                    let success = child.wait().is_ok_and(|status| status.success());
                    let _ = merged_tx.send(DaemonEvent::OpenChildExited {
                        token: waiter_token,
                        success,
                    });
                });
                tracing::info!(
                    name: "daemon.open_launch.spawned",
                    target: "open_launch",
                    "open window client spawned"
                );
                self.pending_token.publish(token.clone());
                self.phase = Phase::Awaiting { token, deadline };
            }
            Err(error) => {
                let program = command.get_program().to_string_lossy().into_owned();
                let reason = format!("could not open mbv: could not start {program}: {error}");
                tracing::warn!(
                    name: "daemon.open_launch.spawn_failed",
                    target: "open_launch",
                    program = %program,
                    error = %error,
                    "open window client spawn failed"
                );
                self.abandon(&reason);
            }
        }
    }
}

#[cfg(test)]
mod tests;
