//! The window video route (add-gui-inline-video design D3, D5): a Client's
//! window hosts the mpv core of a video playback run, so the run start asks
//! that window for one core instead of starting an `mpv` child.
//!
//! The Owner's control path holds the [`WindowRoute`] value the route Client
//! offered and sets it on the `Player`. A run start sends one core request
//! through it and waits for the Client's reply; the Owner routes the reply back
//! to that wait. A run that plays on a route never falls back to a child, so no
//! mpv window opens by surprise (design D3).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use crate::mpv_error::MpvError;
use crate::mpv_session::spawn::{RunHost, StartRequest, Started, connect_socket};

/// What the route Client replied to one core request (design D3): a `Ready`
/// core serves the run's socket, and a `Failed` core fails the run with its
/// reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowVideoCoreOutcome {
    Ready,
    Failed { reason: String },
}

/// One reply from the route Client, tagged with the run it answers (design D3):
/// a reply for another run never satisfies a waiting start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowVideoCoreReply {
    pub run: u64,
    pub outcome: WindowVideoCoreOutcome,
}

/// The reply a run start waits for after asking the route for an mpv core
/// (design D3). A sender dropped before a reply is a withdrawal: the holder
/// withdrew its offer or its connection closed, and the run fails.
#[derive(Debug)]
pub struct WindowVideoCoreWait {
    run: u64,
    replies: mpsc::Receiver<WindowVideoCoreReply>,
}

impl WindowVideoCoreWait {
    /// The wait for run `run`, fed by the reply channel of its core request.
    #[must_use]
    pub fn new(run: u64, replies: mpsc::Receiver<WindowVideoCoreReply>) -> Self {
        Self { run, replies }
    }

    /// The run counter this request carries (design D3): a late reply for an
    /// older run is never this one's.
    #[must_use]
    pub fn run(&self) -> u64 {
        self.run
    }

    /// The channel the Client's reply arrives on.
    #[must_use]
    pub fn replies(self) -> mpsc::Receiver<WindowVideoCoreReply> {
        self.replies
    }
}

/// The core request one run start makes (design D3): the socket the core
/// listens on and the run's mpv options, which are the `spawn_args` list a
/// child gets, so the two hosts cannot drift.
type RequestFn = dyn Fn(String, Vec<String>) -> Option<WindowVideoCoreWait> + Send + Sync;

/// The window video route the Owner holds (design D5): the sender the route
/// start uses for its core request. It is cheap to clone, and a clone carries
/// the same Owner-side route, so a run that already started keeps its host
/// until it ends. A route the Owner has ended hosts no run.
#[derive(Clone)]
pub struct WindowRoute {
    request: Arc<RequestFn>,
    live: Arc<AtomicBool>,
}

impl WindowRoute {
    /// The route that asks its route Client for a core through `request`, which
    /// returns `None` once that Client's connection is gone. The request goes
    /// through the run counter of the Owner's route, so a late reply for an
    /// older run is dropped (design D3).
    #[must_use]
    pub fn new(
        request: impl Fn(String, Vec<String>) -> Option<WindowVideoCoreWait> + Send + Sync + 'static,
    ) -> Self {
        Self {
            request: Arc::new(request),
            live: Arc::new(AtomicBool::new(true)),
        }
    }

    /// The same route, live only while `live` holds `true`: the Owner's route
    /// ends when it withdraws the offer or its holder's connection closes, and
    /// the registry that keeps the flag ends it with the same call that drops
    /// the Owner's side (design D5, D6).
    #[must_use]
    pub fn while_live(self, live: Arc<AtomicBool>) -> Self {
        Self { live, ..self }
    }

    /// Whether the Owner still holds this route (design D5, D6). A run start on
    /// an ended route would fail a run the Owner can still play, so it starts
    /// its own child instead.
    #[must_use]
    pub fn is_live(&self) -> bool {
        self.live.load(Ordering::Relaxed)
    }

    /// Asks the route Client for the mpv core of one run (design D3).
    fn request_core(
        &self,
        socket_path: String,
        options: Vec<String>,
    ) -> Option<WindowVideoCoreWait> {
        (self.request)(socket_path, options)
    }
}

impl std::fmt::Debug for WindowRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowRoute").finish_non_exhaustive()
    }
}

/// The route start (design D3): asks the window for the mpv core of one run,
/// waits `budget` for the reply, and connects the core's socket with the same
/// retry as a child start. The whole start spends that one budget: the connect
/// step gets what the reply wait left, so a slow reply cannot block the player
/// thread for twice the budget. A `failed` reply, a timeout, and a withdrawal
/// each fail the start, and none of them falls back to a child.
pub(crate) fn start_window(
    route: &WindowRoute,
    request: &StartRequest,
    budget: Duration,
) -> Result<Started, MpvError> {
    let socket_path = request.socket_path.display().to_string();
    let deadline = Instant::now() + budget;
    let wait = route
        .request_core(socket_path, request.args.clone())
        .ok_or_else(|| refused("the route Client's connection is gone"))?;
    let run = wait.run();
    let replies = wait.replies();
    match wait_reply(&replies, run, deadline)? {
        WindowVideoCoreOutcome::Ready => {}
        WindowVideoCoreOutcome::Failed { reason } => {
            return Err(refused(&format!("run {run} failed: {reason}")));
        }
    }
    let stream = connect_socket(
        &request.socket_path,
        request.attempts,
        request.interval,
        deadline,
    )?;
    Ok((RunHost::Window, stream))
}

/// Waits for the reply to `run` (design D3), dropping a reply for another run:
/// a late reply for an older run must never satisfy this start. It spends the
/// start's one `deadline`, so the connect step that follows gets what is left of
/// the budget rather than a second one.
fn wait_reply(
    replies: &mpsc::Receiver<WindowVideoCoreReply>,
    run: u64,
    deadline: Instant,
) -> Result<WindowVideoCoreOutcome, MpvError> {
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match replies.recv_timeout(remaining) {
            Ok(reply) if reply.run == run => return Ok(reply.outcome),
            Ok(_) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {
                return Err(refused(&format!("no reply for run {run} in time")));
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(refused(&format!("the route withdrew run {run}")));
            }
        }
    }
}

/// A route start failure names the route (design D3).
fn refused(reason: &str) -> MpvError {
    MpvError::Spawn(format!("window video route: {reason}"))
}
