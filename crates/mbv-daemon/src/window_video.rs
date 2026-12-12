//! The Owner's window video route (add-gui-inline-video design D3, D5, D6): a
//! Client's window hosts the mpv core of a video playback run, and the Owner
//! asks that Client for one core per run.
//!
//! The Owner holds at most one route, recorded on the ctrl registry beside the
//! connection that offered it, so the route ends with that connection. A run
//! start asks the route for a core and waits for the Client's reply; the ctrl
//! handler routes the reply back to that wait.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use mbv_ctrl::CtrlEvent;

use crate::ctrl::{CtrlClientId, CtrlOutbound, CtrlSender, serialize_ctrl_event};

/// What the route Client replied to one core request (design D3): the run start
/// connects to the core on `Ready`, and fails the run with `Failed`'s reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowVideoCoreOutcome {
    Ready,
    Failed { reason: String },
}

/// The reply a run start waits for after asking the route for an mpv core
/// (design D3, D6). A sender dropped before a reply is a withdrawal: the holder
/// withdrew its offer or its connection closed, and the run fails.
#[derive(Debug)]
pub struct WindowVideoCoreWait {
    run: u64,
    outcome: mpsc::Receiver<WindowVideoCoreOutcome>,
}

impl WindowVideoCoreWait {
    /// The run counter this request carries (design D3): a late reply for an
    /// older run is never this one's.
    #[must_use]
    pub fn run(&self) -> u64 {
        self.run
    }

    /// The channel the Client's reply arrives on.
    #[must_use]
    pub fn outcome(self) -> mpsc::Receiver<WindowVideoCoreOutcome> {
        self.outcome
    }
}

/// The run start waiting on the route holder's reply (design D3, D6). A newer
/// request replaces it: only one run starts at a time.
#[derive(Debug)]
struct PendingWindowVideoCore {
    run: u64,
    reply: mpsc::Sender<WindowVideoCoreOutcome>,
}

/// The window video route the Owner holds (design D5, D6): the ctrl Client
/// whose window hosts the mpv core of a video run. It holds the holder's
/// connection, the counter each core request carries, and the run start waiting
/// for the reply, so the Player's route `StartFn` takes this one value.
#[derive(Clone, Debug)]
pub struct WindowVideoRoute {
    holder: CtrlClientId,
    tx: CtrlSender,
    next_run: Arc<AtomicU64>,
    pending: Arc<Mutex<Option<PendingWindowVideoCore>>>,
}

impl WindowVideoRoute {
    /// The route holding connection `holder`, whose events go through `tx`.
    pub(crate) fn new(holder: CtrlClientId, tx: CtrlSender) -> Self {
        Self {
            holder,
            tx,
            next_run: Arc::new(AtomicU64::new(0)),
            pending: Arc::new(Mutex::new(None)),
        }
    }

    /// Whether connection `id` holds this route.
    pub(crate) fn holds(&self, id: CtrlClientId) -> bool {
        self.holder == id
    }

    /// Drops the waiting run start, if any: the Owner withdrew the route or its
    /// holder's connection closed, and the start fails as a withdrawal
    /// (design D5).
    pub(crate) fn withdraw(&self) {
        self.pending.lock().unwrap().take();
    }

    /// Asks the holder to host the mpv core of the next run: `socket_path` is
    /// the IPC socket the core listens on and `options` the run's mpv options
    /// (design D3, D6). `None` when the holder's connection has already closed,
    /// so the run start spawns its own child instead.
    ///
    /// # Panics
    ///
    /// When the route has asked for `u64::MAX` cores, which no run reaches.
    #[must_use]
    pub fn request_core(
        &self,
        socket_path: String,
        options: Vec<String>,
    ) -> Option<WindowVideoCoreWait> {
        let run = self
            .next_run
            .fetch_add(1, Ordering::Relaxed)
            .checked_add(1)
            .expect("window video route run counter exhausted");
        let event = CtrlEvent::WindowVideoCoreRequest {
            run,
            socket_path,
            options,
        };
        let sent = serialize_ctrl_event(&event)
            .is_some_and(|json| self.tx.send(CtrlOutbound::Event(json)).is_ok());
        if !sent {
            return None;
        }
        let (reply, outcome) = mpsc::channel();
        *self.pending.lock().unwrap() = Some(PendingWindowVideoCore { run, reply });
        Some(WindowVideoCoreWait { run, outcome })
    }

    /// Routes the holder's reply to the run start waiting for it (design D3,
    /// D6). A reply from any other connection, or for another run, changes
    /// nothing.
    pub(crate) fn complete(&self, id: CtrlClientId, run: u64, outcome: WindowVideoCoreOutcome) {
        if !self.holds(id) {
            return;
        }
        let mut pending = self.pending.lock().unwrap();
        match pending.as_ref() {
            Some(waiting) if waiting.run == run => {}
            _ => return,
        }
        if let Some(waiting) = pending.take() {
            let _ = waiting.reply.send(outcome);
        }
    }
}
