//! The Owner attach campaign (design D9 of the archived `add-tauri-gui-client`): the core
//! thread's phase before any window exists. It finds the Owner, starts one
//! from the `mbv-owner` program when none runs, and attaches, and it follows a
//! shutting-down Owner up. The campaign ends with the `App`, or with an
//! [`AttachFailure`] that carries the report text the launch prints before it
//! exits (`gui-attach-before-window` design D3).

use std::cell::Cell;
use std::fmt;
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use mbv_client_core::{
    App, ClientCapabilities, ClientCapability, Config, OwnerStartOptions, OwnerState, attach_owner,
    exclusive_owner_refusal_text, find_owner, owner_program, start_owner,
};
use mbv_remote_player::RemotePlayerError;

/// The wait between the shutting-down Owner's polls, as the TUI's run waits
/// (`startup::run_local_instance`).
const OWNER_WAIT_POLL: Duration = Duration::from_millis(100);

/// How long the wait for a shutting-down Owner lasts before the campaign
/// reports the still-shutting-down text, as the TUI's run waits.
const OWNER_WAIT_LIMIT: Duration = Duration::from_secs(10);

/// The still-shutting-down text, as the TUI's run answers a wait that
/// outlives its deadline.
const STILL_SHUTTING_DOWN: &str = "the local owner is still shutting down; stop the Owner with the Tray's Quit item, or end the `mbv-owner` process.";

/// The text for an Owner program that did not start.
fn start_failed_text(error: &RemotePlayerError) -> String {
    format!("failed to start Owner process: {error}")
}

/// The text for a single-instance probe that failed.
fn probe_failed_text(error: &io::Error) -> String {
    format!("single-instance check failed: {error}")
}

/// How the campaign ended without an `App` (`gui-attach-before-window` design
/// D3): the report text the launch prints before it exits. It is the text the
/// campaign's terminal state carried — the refusal text, the exclusive-owner
/// text, the still-shutting-down text, or a start, probe, or attach failure's
/// text.
#[derive(Debug)]
pub struct AttachFailure {
    text: String,
}

impl AttachFailure {
    /// The failure over its report text. The core thread reports its own
    /// pre-campaign failures with it too: a runtime directory that is
    /// missing and a configuration that does not load
    /// (`gui-attach-before-window` design D1).
    pub(crate) fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

impl fmt::Display for AttachFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for AttachFailure {}

/// One poll of a shutting-down Owner (design D9). Production checks the
/// campaign's deadline and then probes; the tests inject the outcome. Every
/// outcome resolves one campaign step, as the TUI's run returns the probe's
/// state and its loop acts on it: the wind-down's repeated attach attempts
/// come from the campaign loop re-entering the wait, not from the wait
/// polling internally.
#[derive(Debug)]
pub enum OwnerWait {
    /// The Owner exited: the lock is free, so the campaign starts an Owner
    /// and attaches.
    Exited,
    /// The probe sees a live Owner that accepts connections — another Client
    /// started a healthy Owner between polls, or the wind-down's socket still
    /// accepts. The campaign attaches to it and lets the handshake decide;
    /// it starts no second Owner, as the TUI's run attaches to the probe's
    /// state verbatim.
    Attachable,
    /// The probe sees a live Owner that refuses connections: the campaign
    /// reports the refusal text, as the TUI's run does.
    Refused,
    /// The wait's deadline passed while the Owner still ran.
    TimedOut,
    /// The probe itself failed.
    Probe(io::Error),
}

/// The Owner steps the campaign runs (design D9). Production calls the `mbv`
/// library's public steps; the tests inject every outcome, so no live Owner,
/// socket, or process runs (design D13).
pub trait OwnerSteps {
    /// `find_owner`: the single-instance probe.
    fn find(&self) -> io::Result<OwnerState>;
    /// `start_owner` from the `mbv-owner` program the campaign resolved.
    fn start(&self, program: &Path) -> Result<(), RemotePlayerError>;
    /// `attach_owner` as a Client of the running Owner.
    fn attach(&self, program: &Path) -> Result<App, RemotePlayerError>;
    /// One poll of a shutting-down Owner.
    fn wait_tick(&self) -> OwnerWait;
    /// The refusal text for an Owner that holds the lock but accepts no
    /// connections (`refusal_text`).
    fn refusal_text(&self) -> String;
}

/// The campaign (`gui-attach-before-window` design D3): the Owner steps that
/// resolve an attach outcome. It runs in the core thread before any window
/// exists, so it holds no channel and no section sink, and it reports a
/// failure as text rather than as a window state.
pub struct AttachCampaign<'a> {
    steps: &'a dyn OwnerSteps,
    /// The wait between the shutting-down Owner's polls. Production keeps
    /// `OWNER_WAIT_POLL`; the tests zero it, so a poll step never blocks.
    poll_interval: Duration,
}

impl<'a> AttachCampaign<'a> {
    /// A campaign over the Owner steps that resolve its outcomes (design D9).
    #[must_use]
    pub fn new(steps: &'a dyn OwnerSteps) -> Self {
        Self {
            steps,
            poll_interval: OWNER_WAIT_POLL,
        }
    }

    /// Adopts the poll wait a test pins; production keeps `OWNER_WAIT_POLL`.
    /// A zeroed wait makes the shutting-down wait's sleep return at once.
    pub fn set_poll_interval_for_test(&mut self, interval: Duration) {
        self.poll_interval = interval;
    }

    /// Runs the campaign to an attached `App` (design D9). The loop is
    /// `startup::run_local_instance`'s: probe, start an Owner when none runs,
    /// attach, and follow the attach error up. Every terminal outcome returns
    /// the text of the state the TUI Client shows for it.
    pub fn run(&self) -> Result<App, AttachFailure> {
        let program = owner_program();
        let mut state = self.initial_state()?;
        loop {
            match state {
                OwnerState::Start => {
                    if let Err(error) = self.steps.start(&program) {
                        return Err(AttachFailure::new(start_failed_text(&error)));
                    }
                }
                // A live Owner accepts connections; attach alongside it.
                OwnerState::Attach => {
                    tracing::info!(
                        name: "gui_core.owner_process.detected",
                        target: "gui_core",
                        "Owner process detected; attaching"
                    );
                }
                OwnerState::Refuse => {
                    return Err(AttachFailure::new(self.steps.refusal_text()));
                }
            }
            match self.steps.attach(&program) {
                Ok(app) => return Ok(app),
                Err(error) => {
                    state = self.follow_up(&error)?;
                }
            }
        }
    }

    /// The first single-instance probe (design D9). A probe failure reports the
    /// TUI's single-instance text, as `find_owner_or_fatal` does.
    fn initial_state(&self) -> Result<OwnerState, AttachFailure> {
        self.steps
            .find()
            .map_err(|error| AttachFailure::new(probe_failed_text(&error)))
    }

    /// The response an attach error gets (design D9), the outcome form of
    /// `startup::run_local_instance`'s follow-up: wait for a shutting-down
    /// Owner, refuse a second exclusive Client with the shared text, and
    /// report anything else with the exact attach-failed text. Returns the
    /// state the loop re-runs with.
    fn follow_up(&self, error: &RemotePlayerError) -> Result<OwnerState, AttachFailure> {
        if error.is_owner_shutting_down() {
            return self.wait_for_owner_exit();
        }
        if error.is_exclusive_owner() {
            return Err(AttachFailure::new(exclusive_owner_refusal_text(error)));
        }
        Err(AttachFailure::new(format!(
            "failed to attach to Owner process: {error}"
        )))
    }

    /// One paced poll of the shutting-down Owner (design D3, D9). The sleep
    /// comes first, as the TUI's wait sleeps before it probes; a zeroed poll
    /// interval returns at once, so no test sleeps. The campaign loop re-enters
    /// the wait on the wind-down's next shutting-down failure, so the
    /// wind-down's repeated attach attempts pace one probe per entry, exactly
    /// as the TUI's loop re-runs its state.
    fn wait_for_owner_exit(&self) -> Result<OwnerState, AttachFailure> {
        std::thread::sleep(self.poll_interval);
        match self.steps.wait_tick() {
            OwnerWait::Exited => Ok(OwnerState::Start),
            OwnerWait::Attachable => Ok(OwnerState::Attach),
            OwnerWait::Refused => Err(AttachFailure::new(self.steps.refusal_text())),
            OwnerWait::TimedOut => Err(AttachFailure::new(STILL_SHUTTING_DOWN)),
            OwnerWait::Probe(error) => Err(AttachFailure::new(probe_failed_text(&error))),
        }
    }
}

impl std::fmt::Debug for AttachCampaign<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AttachCampaign")
            .field("poll_interval", &self.poll_interval)
            .finish_non_exhaustive()
    }
}

/// The campaign's production steps (design D9): the Client core's public
/// Owner steps, with the TUI run's one wait deadline for a shutting-down
/// Owner.
#[derive(Debug)]
pub(crate) struct LibraryOwnerSteps<'a> {
    config: &'a Config,
    /// The wait's deadline, set at the first poll and never reset — the TUI
    /// run's one deadline per launch (`startup::run_local_instance`'s
    /// `shutdown_deadline`).
    wait_deadline: Cell<Option<Instant>>,
}

impl<'a> LibraryOwnerSteps<'a> {
    /// The production steps over the campaign's configuration.
    #[must_use]
    pub(crate) fn new(config: &'a Config) -> Self {
        Self {
            config,
            wait_deadline: Cell::new(None),
        }
    }
}

impl OwnerSteps for LibraryOwnerSteps<'_> {
    fn find(&self) -> io::Result<OwnerState> {
        find_owner()
    }

    fn start(&self, program: &Path) -> Result<(), RemotePlayerError> {
        start_owner(&OwnerStartOptions {
            owner_exe: Some(program),
            log_level: None,
        })
    }

    fn attach(&self, program: &Path) -> Result<App, RemotePlayerError> {
        attach_owner(
            self.config,
            Some(program),
            mbv_images::ImageDecode::SourceOnly,
            // The GUI Client shows one queue entry at a time that the user
            // picks, and paints the transport chips and their controls
            // (design D6a).
            ClientCapabilities::empty()
                .with(ClientCapability::ShownQueueEntries)
                .with(ClientCapability::TransportChipKeys)
                // The pin window reports its pinned state and takes the toggle
                // (`add-gui-pin-window` design D12).
                .with(ClientCapability::PinnedWindow)
                // The window can host a video run's mpv core
                // (`add-gui-inline-video` design D7).
                .with(ClientCapability::WindowVideoRoute)
                // This Client is the one GUI window: the Owner refuses a
                // second one over it (`add-gui-inline-video` design D16).
                .with(ClientCapability::SingleGuiWindow)
                // This Client shows this machine's output devices and moves
                // mbv's streams between them (`output-priority` design D6,
                // D9): the claim reaches the local Owner link only, so another
                // machine's Owner never sends its own sinks.
                .with(ClientCapability::OutputDevices),
        )
    }

    fn wait_tick(&self) -> OwnerWait {
        // The deadline is the TUI run's: set at the first poll, never reset,
        // and a past-deadline poll ends the wait (design D9).
        let deadline = if let Some(deadline) = self.wait_deadline.get() {
            deadline
        } else {
            let deadline = Instant::now() + OWNER_WAIT_LIMIT;
            self.wait_deadline.set(Some(deadline));
            deadline
        };
        if Instant::now() >= deadline {
            return OwnerWait::TimedOut;
        }
        match find_owner() {
            // The Owner exited: the lock is free, so the campaign starts an
            // Owner and attaches.
            Ok(OwnerState::Start) => OwnerWait::Exited,
            // A live Owner accepts connections — another Client's healthy
            // Owner, or the wind-down's socket. The campaign attaches to it
            // and lets the handshake decide; it starts no second Owner, as
            // the TUI's run attaches to the probe's state verbatim.
            Ok(OwnerState::Attach) => OwnerWait::Attachable,
            Ok(OwnerState::Refuse) => OwnerWait::Refused,
            Err(error) => OwnerWait::Probe(error),
        }
    }

    fn refusal_text(&self) -> String {
        mbv_client_core::refusal_text()
    }
}
