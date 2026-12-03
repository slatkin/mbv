//! The local `snapclient` process: host identity, the command line mbv
//! launches it with, and the pure decision function the supervisor applies.
//!
//! This module holds no process control. The supervisor thread, the real
//! launcher, signal handling, and stderr reading live outside it; the
//! [`Launcher`] seam is what tests replace.

mod process;

use std::io;

pub use process::ProcessHandle;

/// The host id mbv's snapclient reports to the Snapserver: `mbv-<hostname>`,
/// with the hostname read from `/proc/sys/kernel/hostname`.
#[must_use]
pub fn host_id() -> String {
    let hostname = std::fs::read_to_string("/proc/sys/kernel/hostname")
        .unwrap_or_else(|_| "unknown".to_string());
    host_id_from(&hostname)
}

/// The pure host-id rule: `mbv-` plus the trimmed hostname.
#[must_use]
pub fn host_id_from(hostname: &str) -> String {
    format!("mbv-{}", hostname.trim())
}

/// One prepared child-process invocation: the program and its argument list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandLine {
    pub program: String,
    pub args: Vec<String>,
}

/// The command line a local snapclient launches with for one Snapserver
/// streaming endpoint (`host:port`): pulse output, logs on stderr, and the
/// `tcp://` stream URL.
#[must_use]
pub fn command_line(host_id: &str, address: &str) -> CommandLine {
    CommandLine {
        program: "snapclient".to_string(),
        args: vec![
            "--hostID".to_string(),
            host_id.to_string(),
            "--player".to_string(),
            "pulse".to_string(),
            "--logsink".to_string(),
            "stderr".to_string(),
            format!("tcp://{address}"),
        ],
    }
}

/// The play-here setting the supervisor decides from: whether the user wants
/// local playback, and the `host:port` streaming endpoint a started child
/// connects to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayHereSetting {
    pub on: bool,
    pub address: String,
}

/// What the supervisor last observed, feeding the next decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// The play-here setting changed (including its first application).
    SettingChanged,
    /// The child process exited.
    ChildExited,
    /// A spawn attempt failed because the program is missing
    /// (`io::ErrorKind::NotFound`).
    SpawnNotFound,
}

/// The supervisor's running-child bookkeeping the decision function reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildStatus {
    /// A child is currently running.
    pub running: bool,
    /// The address the running child was started with; empty when no child
    /// runs.
    pub running_address: String,
    /// Spawn gave up on a missing program; holds until the setting changes.
    pub gave_up: bool,
}

/// What the supervisor does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Start a child for the current setting.
    Start,
    /// Stop the running child.
    Stop,
    /// Stop the running child and start a new one (the endpoint changed).
    Restart,
    /// The program is missing: do not retry until the setting changes.
    GiveUp,
    /// Nothing changes.
    Hold,
}

/// The pure decision the supervisor applies, a function of the play-here
/// setting, the child bookkeeping, and the last observation. A missing
/// program is never retried: `SpawnNotFound` yields [`Decision::GiveUp`],
/// and a give-up holds across child events until the setting itself
/// changes. A child exit restarts only while play-here is on.
#[must_use]
pub fn decide(setting: &PlayHereSetting, status: &ChildStatus, trigger: Trigger) -> Decision {
    if trigger == Trigger::SpawnNotFound {
        return Decision::GiveUp;
    }
    if !setting.on {
        return if status.running {
            Decision::Stop
        } else {
            Decision::Hold
        };
    }
    if status.gave_up && trigger != Trigger::SettingChanged {
        return Decision::Hold;
    }
    if !status.running {
        return Decision::Start;
    }
    if trigger == Trigger::SettingChanged && status.running_address != setting.address {
        return Decision::Restart;
    }
    Decision::Hold
}

/// The process-control seam the supervisor drives and tests fake: spawn one
/// prepared command line, stop the running child. `spawn` reports
/// `io::ErrorKind::NotFound` when the program is missing.
pub trait Launcher {
    fn spawn(&mut self, command: &CommandLine) -> io::Result<()>;
    fn stop(&mut self);
}

/// The synchronous supervisor core: it holds the setting and the child
/// bookkeeping and executes each [`Decision`] through its [`Launcher`]. No
/// thread and no waiting lives here; the caller feeds it setting changes
/// and child events.
pub struct Supervisor<L> {
    launcher: L,
    setting: PlayHereSetting,
    status: ChildStatus,
}

impl<L> std::fmt::Debug for Supervisor<L> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Supervisor")
            .field("setting", &self.setting)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

impl<L: Launcher> Supervisor<L> {
    pub fn new(launcher: L, setting: PlayHereSetting) -> Self {
        let mut supervisor = Self {
            launcher,
            setting,
            status: ChildStatus {
                running: false,
                running_address: String::new(),
                gave_up: false,
            },
        };
        supervisor.act(Trigger::SettingChanged);
        supervisor
    }

    /// Apply a changed play-here setting.
    pub fn apply_setting(&mut self, setting: PlayHereSetting) {
        self.setting = setting;
        self.act(Trigger::SettingChanged);
    }

    /// The running child exited.
    pub fn child_exited(&mut self) {
        self.status.running = false;
        self.status.running_address.clear();
        self.act(Trigger::ChildExited);
    }

    /// True when the supervisor gave up on a missing program and waits for
    /// the next setting change.
    #[must_use]
    pub fn gave_up(&self) -> bool {
        self.status.gave_up
    }

    /// True when the current play-here setting is on. The process layer
    /// reads it to interpose the restart backoff.
    #[must_use]
    pub(crate) fn play_here_on(&self) -> bool {
        self.setting.on
    }

    /// The launcher, for the process layer's child bookkeeping.
    pub(crate) fn launcher(&self) -> &L {
        &self.launcher
    }

    /// The launcher, mutable, for the process layer's stop and retire.
    pub(crate) fn launcher_mut(&mut self) -> &mut L {
        &mut self.launcher
    }

    fn act(&mut self, trigger: Trigger) {
        // While play-here is off nothing should run, so a give-up on a
        // missing program is irrelevant: the latch clears, and turning
        // play-here back on tries the program again. Without this, a
        // disabling act after a give-up would still answer "program
        // missing" for a child it was asked to stop.
        if !self.setting.on {
            self.status.gave_up = false;
        }
        match decide(&self.setting, &self.status, trigger) {
            Decision::Start => self.spawn(),
            Decision::Restart => {
                self.launcher.stop();
                self.spawn();
            }
            Decision::Stop => {
                self.launcher.stop();
                self.status.running = false;
                self.status.running_address.clear();
            }
            Decision::GiveUp => {
                self.status.running = false;
                self.status.running_address.clear();
                self.status.gave_up = true;
                // The one missing-program record every apply path shares:
                // the Tray toggle queues its setting fire-and-forget, so the
                // reply-wait report the daemon used to log reaches no one,
                // and the supervisor's own log is the one place the fact
                // survives.
                tracing::warn!(
                    name: "snapcast.snapclient.program_missing",
                    target: "snapcast",
                    "the snapclient program is missing; play-here stays on until a setting change"
                );
            }
            Decision::Hold => {}
        }
    }

    fn spawn(&mut self) {
        let command = command_line(&host_id(), &self.setting.address);
        match self.launcher.spawn(&command) {
            Ok(()) => {
                self.status.running = true;
                self.status
                    .running_address
                    .clone_from(&self.setting.address);
                self.status.gave_up = false;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                self.act(Trigger::SpawnNotFound);
            }
            Err(error) => {
                // The retry loop on the supervisor thread restarts after the
                // backoff while the setting stays on, so the failure must be
                // named in the trace: no child runs, no waiter thread
                // exists, and nothing else reports why.
                tracing::warn!(
                    name: "snapcast.snapclient.spawn_failed",
                    target: "snapcast",
                    error = %error,
                    "snapclient spawn failed; retrying after the backoff"
                );
                self.status.running = false;
                self.status.running_address.clear();
            }
        }
    }
}
