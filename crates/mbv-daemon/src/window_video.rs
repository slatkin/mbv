//! The Owner's window video route (add-gui-inline-video design D3, D5, D6): a
//! Client's window hosts the mpv core of a video playback run, and the Owner
//! asks that Client for one core per run.
//!
//! The Owner holds at most one route, recorded on the ctrl registry beside the
//! connection that offered it, so the route ends with that connection. A run
//! start asks the route for a core and waits for the Client's reply; the ctrl
//! handler routes the reply back to that wait.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use mbv_ctrl::CtrlEvent;
use mbv_player::{Player, WindowRoute};

use crate::ctrl::{CtrlClientId, CtrlClients, CtrlOutbound, CtrlSender, serialize_ctrl_event};

/// The core request and reply vocabulary the Player's run start owns (design D3):
/// the Owner asks the holder for a core through the same request counter, reply
/// type, and wait the Player waits on, so the two sides cannot drift.
pub use mbv_player::{WindowVideoCoreOutcome, WindowVideoCoreReply, WindowVideoCoreWait};

/// The run start waiting on the route holder's reply (design D3, D6). A newer
/// request replaces it: only one run starts at a time.
#[derive(Debug)]
struct PendingWindowVideoCore {
    run: u64,
    reply: mpsc::Sender<WindowVideoCoreReply>,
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
    /// Whether the Owner still holds this route, shared with the Player's copy
    /// of it (design D6): [`WindowVideoRoute::withdraw`] ends it, so the
    /// Player's next run start stops choosing a host that is gone.
    live: Arc<AtomicBool>,
}

impl WindowVideoRoute {
    /// The route holding connection `holder`, whose events go through `tx`.
    /// `next_run` is the Owner's run counter, shared with every route value it
    /// installs after this one: a run number the Owner has spent is never
    /// spent again, so a reply for a run of a route it has since replaced can
    /// never answer the new route's request (design D3).
    pub(crate) fn new(holder: CtrlClientId, tx: CtrlSender, next_run: Arc<AtomicU64>) -> Self {
        Self {
            holder,
            tx,
            next_run,
            pending: Arc::new(Mutex::new(None)),
            live: Arc::new(AtomicBool::new(true)),
        }
    }

    /// Whether connection `id` holds this route.
    pub(crate) fn holds(&self, id: CtrlClientId) -> bool {
        self.holder == id
    }

    /// Ends the route (design D5, D6): the Owner withdrew it, replaced it, or its
    /// holder's connection closed. A run start waiting on it fails as a
    /// withdrawal, and the Player's copy of the route reports itself ended, so
    /// the next run start spawns its own child instead of failing on it.
    ///
    /// A withdrawal the holder has not answered yet leaves it making a core no
    /// run will connect, so the holder is told to end that core (change
    /// `toggle-video-in-window`, review finding 4).
    pub(crate) fn withdraw(&self) {
        self.live.store(false, Ordering::Relaxed);
        let dropped = self.pending.lock().unwrap().take();
        if let Some(waiting) = dropped {
            self.stop_core(waiting.run);
        }
    }

    /// Tells the holder to stop the core it is making for `run` (review finding
    /// 4): the Owner asked for that core and then withdrew the request, so no
    /// run will connect it.
    fn stop_core(&self, run: u64) {
        let sent = serialize_ctrl_event(&CtrlEvent::WindowVideoCoreStop { run })
            .is_some_and(|json| self.tx.send(CtrlOutbound::Event(json)).is_ok());
        if !sent {
            tracing::debug!(
                name: "daemon.window_video.stop_unsent",
                target: "daemon",
                run,
                "the holder could not be told to stop the core it is making"
            );
        }
    }

    /// Asks the holder to host the mpv core of the next run: `socket_path` is
    /// the IPC socket the core listens on and `options` the run's mpv options
    /// (design D3, D6). `None` when the holder's connection has already closed,
    /// so the run start spawns its own child instead.
    ///
    /// The wait is registered before the request goes out: the holder can answer
    /// as soon as it reads the event, and a reply that reached `complete` first
    /// would find no `pending` to answer. A send that fails clears it again, so
    /// no start waits on a request the holder never received.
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
        let (reply, replies) = mpsc::channel();
        *self.pending.lock().unwrap() = Some(PendingWindowVideoCore { run, reply });
        let event = CtrlEvent::WindowVideoCoreRequest {
            run,
            socket_path,
            options,
        };
        let sent = serialize_ctrl_event(&event)
            .is_some_and(|json| self.tx.send(CtrlOutbound::Event(json)).is_ok());
        if !sent {
            self.pending
                .lock()
                .unwrap()
                .take_if(|waiting| waiting.run == run);
            return None;
        }
        Some(WindowVideoCoreWait::new(run, replies))
    }

    /// The Player's route to this route (design D5): the Player's run start asks
    /// the holder for its mpv core through the request and run counter here, so
    /// the Owner keeps one route rather than two that can drift. The Player's
    /// copy shares this route's liveness, so a route that ended after the copy
    /// was set is no longer a host.
    #[must_use]
    pub(crate) fn player_route(&self) -> WindowRoute {
        let route = self.clone();
        WindowRoute::new(move |socket_path, options| route.request_core(socket_path, options))
            .while_live(Arc::clone(&self.live))
    }

    /// Routes the holder's reply to the run start waiting for it (design D3,
    /// D6). A reply from any other connection, or for another run, changes
    /// nothing.
    pub(crate) fn complete(&self, id: CtrlClientId, run: u64, outcome: WindowVideoCoreOutcome) {
        if !self.holds(id) {
            return;
        }
        let mut pending = self.pending.lock().unwrap();
        if let Some(waiting) = pending.take_if(|waiting| waiting.run == run) {
            let _ = waiting.reply.send(WindowVideoCoreReply { run, outcome });
        }
    }
}

/// Hands the route the registry holds to `player` (design D5, D6): an offer
/// installs it, and a withdrawal or a holder disconnect clears it, so the next
/// video run plays on the route the Owner holds and spawns its own child once it
/// holds none. The control path calls this after every change to the recorded
/// route, and the route it hands over carries the registry route's liveness, so
/// a registry drop this call did not follow is still no host for a run.
pub(crate) fn sync_player_route(clients: &CtrlClients, player: &Player) {
    let route = clients
        .window_video_route
        .as_ref()
        .map(WindowVideoRoute::player_route);
    player.set_window_route(route);
}
