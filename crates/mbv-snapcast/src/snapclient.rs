//! The local `snapclient` process: host identity, the command line mbv
//! launches it with, and the pure decision function the supervisor applies.
//!
//! This module holds no process control. The supervisor thread, the real
//! launcher, signal handling, and stderr reading live outside it; the
//! [`Launcher`] seam is what tests replace.

mod process;

use std::io;

pub use process::ProcessHandle;

use crate::endpoint::TlsOptions;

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

/// The `snapclient --mixer` value. A closed set: the argument accepts exactly
/// these four values, so an invalid mixer cannot exist at this layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mixer {
    Software,
    Hardware,
    Script,
    None,
}

impl Mixer {
    /// The `--mixer` argument value for this mixer.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Software => "software",
            Self::Hardware => "hardware",
            Self::Script => "script",
            Self::None => "none",
        }
    }
}

/// The `snapclient --player` value: which audio backend the child drives. A
/// closed set: the argument accepts exactly these two values, so an invalid
/// player cannot exist at this layer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Player {
    /// The PulseAudio/PipeWire player, snapclient's default backend.
    #[default]
    Pulse,
    /// The ALSA player, the one backend that applies `--soundcard` and
    /// `--latency`.
    Alsa,
}

impl Player {
    /// The `--player` argument value for this player.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pulse => "pulse",
            Self::Alsa => "alsa",
        }
    }
}

/// The optional local launch options beyond the Snapserver endpoint: the audio
/// player, the audio mixer, the output sound card, the local device latency,
/// and the stream's TLS. The player is always named on the command line; the
/// sound card and the latency apply only under [`Player::Alsa`], because
/// snapclient's pulse player ignores both. An absent option adds no argument,
/// so the launched command line keeps snapclient's own default; an absent
/// `tls` streams over plain TCP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapclientOptions {
    pub player: Player,
    pub mixer: Option<Mixer>,
    pub soundcard: Option<String>,
    pub latency_ms: Option<u32>,
    pub tls: Option<TlsOptions>,
}

/// The command line a local snapclient launches with for one Snapserver
/// streaming endpoint (`host:port`): the host id, the chosen player, logs on
/// stderr, the launch options that apply, and the stream URL — `tcp://`, or
/// `wss://` with the certificate flags when the options carry TLS (change
/// `add-snapcast-wss`, design D8). `--key-password` and `--daemon` are never
/// emitted.
#[must_use]
pub fn command_line(host_id: &str, address: &str, options: &SnapclientOptions) -> CommandLine {
    let mut args = vec![
        "--hostID".to_string(),
        host_id.to_string(),
        "--player".to_string(),
        options.player.as_str().to_string(),
        "--logsink".to_string(),
        "stderr".to_string(),
    ];
    if let Some(mixer) = options.mixer {
        args.push("--mixer".to_string());
        args.push(mixer.as_str().to_string());
    }
    // The sound card and the latency configure the ALSA player only: the pulse
    // player ignores both arguments, so a Pulse child is launched without them
    // whatever the record still holds.
    if options.player == Player::Alsa {
        // An empty sound card names no device: snapclient would fail to open
        // it, so an empty value means the same as an absent one.
        if let Some(soundcard) = options.soundcard.as_ref().filter(|card| !card.is_empty()) {
            args.push("--soundcard".to_string());
            args.push(soundcard.clone());
        }
        if let Some(latency_ms) = options.latency_ms {
            args.push("--latency".to_string());
            args.push(latency_ms.to_string());
        }
    }
    match &options.tls {
        Some(tls) => {
            push_tls_args(&mut args, tls);
            args.push(format!("wss://{address}"));
        }
        None => args.push(format!("tcp://{address}")),
    }
    CommandLine {
        program: "snapclient".to_string(),
        args,
    }
}

/// The certificate flags of a TLS stream. `--server-cert` is always passed —
/// without it snapclient does not verify the server at all — bare to verify
/// against snapclient's default certificates, or `=<ca>` for the CA file
/// (the `=` form, because the flag's value is optional). The client pair adds
/// `--cert` and `--cert-key`.
fn push_tls_args(args: &mut Vec<String>, tls: &TlsOptions) {
    args.push(match &tls.ca_file {
        Some(ca_file) => format!("--server-cert={}", ca_file.display()),
        None => "--server-cert".to_string(),
    });
    if let Some(client) = &tls.client_cert {
        args.push("--cert".to_string());
        args.push(client.cert_file.display().to_string());
        args.push("--cert-key".to_string());
        args.push(client.key_file.display().to_string());
    }
}

/// The play-here setting the supervisor decides from: whether the user wants
/// local playback, the `host:port` streaming endpoint a started child
/// connects to, and the launch options that child runs with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayHereSetting {
    pub on: bool,
    pub address: String,
    pub player: Player,
    pub mixer: Option<Mixer>,
    pub soundcard: Option<String>,
    pub latency_ms: Option<u32>,
    /// The stream's TLS; `None` streams over plain TCP.
    pub tls: Option<TlsOptions>,
}

impl PlayHereSetting {
    /// The launch options this setting carries.
    #[must_use]
    pub fn options(&self) -> SnapclientOptions {
        SnapclientOptions {
            player: self.player,
            mixer: self.mixer,
            soundcard: self.soundcard.clone(),
            latency_ms: self.latency_ms,
            tls: self.tls.clone(),
        }
    }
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
    /// The full setting the running child was started with; `None` when no
    /// child runs.
    pub running_setting: Option<PlayHereSetting>,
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
    /// Stop the running child and start a new one (the setting changed).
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
/// changes. A child exit restarts only while play-here is on. The restart
/// comparison covers the whole setting, not just the endpoint: an option-only
/// change restarts the child too.
#[must_use]
pub fn decide(setting: &PlayHereSetting, status: &ChildStatus, trigger: Trigger) -> Decision {
    if trigger == Trigger::SpawnNotFound {
        return Decision::GiveUp;
    }
    if !setting.on {
        return if status.running_setting.is_some() {
            Decision::Stop
        } else {
            Decision::Hold
        };
    }
    if status.gave_up && trigger != Trigger::SettingChanged {
        return Decision::Hold;
    }
    if status.running_setting.is_none() {
        return Decision::Start;
    }
    if trigger == Trigger::SettingChanged && status.running_setting.as_ref() != Some(setting) {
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
                running_setting: None,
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
        self.status.running_setting = None;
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
                self.status.running_setting = None;
            }
            Decision::GiveUp => {
                self.status.running_setting = None;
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
        let command = command_line(&host_id(), &self.setting.address, &self.setting.options());
        match self.launcher.spawn(&command) {
            Ok(()) => {
                self.status.running_setting = Some(self.setting.clone());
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
                self.status.running_setting = None;
            }
        }
    }
}
