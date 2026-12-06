use mbv_audiobookshelf::AudiobookshelfUser;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_emby::EmbyClient;
use mbv_snapcast::{Coalesced, PendingRequest, RpcRequests, SnapState, SnapcastSender};
use mbv_subsonic::{MusicFolder, SubsonicClient};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

/// The concrete Emby runtime. No placeholder client is created when Emby is
/// absent; `client` is populated only after a real setup is selected.
#[derive(Debug)]
pub(in crate::app) struct EmbyRuntime {
    pub(in crate::app) client: Option<Arc<Mutex<EmbyClient>>>,
    pub(in crate::app) state: ServiceState,
    generation: SetupGeneration,
}

impl Default for EmbyRuntime {
    fn default() -> Self {
        Self::new(false)
    }
}

impl EmbyRuntime {
    pub fn ready(client: Arc<Mutex<EmbyClient>>) -> Self {
        Self {
            client: Some(client),
            state: ServiceState::Ready,
            generation: SetupGeneration::default(),
        }
    }

    #[must_use]
    pub fn new(configured: bool) -> Self {
        Self {
            client: None,
            state: if configured {
                ServiceState::Connecting
            } else {
                ServiceState::NotConfigured
            },
            generation: SetupGeneration::default(),
        }
    }

    #[must_use]
    pub const fn generation(&self) -> SetupGeneration {
        self.generation
    }

    fn begin_attempt(&mut self) -> SetupGeneration {
        self.generation = self.generation.next();
        self.state = ServiceState::Connecting;
        self.generation
    }

    /// Start a retry without discarding the last usable runtime.
    pub(crate) fn begin_retry(&mut self) -> SetupGeneration {
        self.begin_attempt()
    }

    pub(crate) fn begin_setup(&mut self) -> SetupGeneration {
        self.begin_attempt()
    }

    pub fn cancel_setup(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        if !self.accepts(generation) {
            return false;
        }
        self.generation = self.generation.next();
        self.state = state;
        true
    }

    pub(crate) fn remove_setup(&mut self) -> SetupGeneration {
        self.generation = self.generation.next();
        self.client = None;
        self.state = ServiceState::NotConfigured;
        self.generation
    }

    #[must_use]
    pub fn accepts(&self, generation: SetupGeneration) -> bool {
        self.generation == generation
    }
}

/// Runtime-only Audiobookshelf identity and availability. The API key is
/// intentionally absent; callers load it from the Service secret boundary.
#[derive(Debug)]
pub(in crate::app) struct AudiobookshelfRuntime {
    pub(in crate::app) user: Option<AudiobookshelfUser>,
    pub(in crate::app) state: ServiceState,
    generation: SetupGeneration,
}

impl AudiobookshelfRuntime {
    #[must_use]
    pub fn new(configured: bool) -> Self {
        Self {
            user: None,
            state: if configured {
                ServiceState::Connecting
            } else {
                ServiceState::NotConfigured
            },
            generation: SetupGeneration::default(),
        }
    }

    #[must_use]
    pub const fn generation(&self) -> SetupGeneration {
        self.generation
    }

    pub(crate) fn begin_setup(&mut self) -> SetupGeneration {
        self.generation = self.generation.next();
        self.state = ServiceState::Connecting;
        self.generation
    }

    pub fn complete(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        if !self.accepts(generation) {
            return false;
        }
        self.state = state;
        true
    }

    pub(crate) fn begin_validation(&mut self) -> SetupGeneration {
        self.generation = self.generation.next();
        self.state = ServiceState::Connecting;
        self.generation
    }

    pub(crate) fn remove_setup(&mut self) -> SetupGeneration {
        self.generation = self.generation.next();
        self.user = None;
        self.state = ServiceState::NotConfigured;
        self.generation
    }

    pub(crate) fn commit_ready(
        &mut self,
        generation: SetupGeneration,
        user: AudiobookshelfUser,
    ) -> bool {
        if self.generation != generation {
            return false;
        }
        self.user = Some(user);
        self.state = ServiceState::Ready;
        true
    }

    pub fn cancel_setup(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        if !self.accepts(generation) {
            return false;
        }
        self.generation = self.generation.next();
        self.state = state;
        true
    }

    #[must_use]
    pub fn accepts(&self, generation: SetupGeneration) -> bool {
        self.generation == generation
    }
}

/// Runtime-only Subsonic availability and the state of the committed setup
/// (change `add-subsonic-service`, design D9). The password never lives here:
/// the client of the committed setup carries it, and the Service secret
/// boundary is its only store. `folders` is the Music folder list a startup
/// asked the server for.
#[derive(Debug)]
pub(in crate::app) struct SubsonicRuntime {
    pub(in crate::app) state: ServiceState,
    generation: SetupGeneration,
    /// The client of the committed setup, built from the values that setup
    /// validated.
    pub(in crate::app) client: Option<SubsonicClient>,
    /// The server's Music folders, as `getMusicFolders` listed them.
    pub(in crate::app) folders: Vec<MusicFolder>,
}

impl SubsonicRuntime {
    #[must_use]
    pub fn new(configured: bool) -> Self {
        Self {
            state: if configured {
                ServiceState::Connecting
            } else {
                ServiceState::NotConfigured
            },
            generation: SetupGeneration::default(),
            client: None,
            folders: Vec::new(),
        }
    }

    #[must_use]
    pub const fn generation(&self) -> SetupGeneration {
        self.generation
    }

    pub(crate) fn begin_setup(&mut self) -> SetupGeneration {
        self.generation = self.generation.next();
        self.state = ServiceState::Connecting;
        self.generation
    }

    /// Report the state a finished attempt leaves, without moving the
    /// generation: the completion's own generation gate already ran.
    pub fn complete(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        if !self.accepts(generation) {
            return false;
        }
        self.state = state;
        true
    }

    pub(crate) fn commit_ready(
        &mut self,
        generation: SetupGeneration,
        client: SubsonicClient,
    ) -> bool {
        if self.generation != generation {
            return false;
        }
        self.client = Some(client);
        self.state = ServiceState::Ready;
        true
    }

    pub fn cancel_setup(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        if !self.accepts(generation) {
            return false;
        }
        self.generation = self.generation.next();
        self.state = state;
        true
    }

    /// Removal invalidates every in-flight completion and drops the client
    /// and the folder list with the setup that named them.
    pub(crate) fn remove_setup(&mut self) -> SetupGeneration {
        self.generation = self.generation.next();
        self.client = None;
        self.folders.clear();
        self.state = ServiceState::NotConfigured;
        self.generation
    }

    #[must_use]
    pub fn accepts(&self, generation: SetupGeneration) -> bool {
        self.generation == generation
    }
}

/// The concrete Snapcast runtime (change `add-snapcast-service`, design D3).
/// Snapcast is unauthenticated, so `state` is never `NeedsAuthentication`.
/// The worker starts only through setup or startup, so `sender` stays `None`
/// until then; `event_tx` is cloned into the worker at its start and
/// `event_rx` drains on the Client tick. `snap_state` is the last server
/// snapshot the worker reported; `pending` maps one in-flight request id to
/// what it asked, so a response can be applied and an error can name its
/// action.
///
/// `Debug` is hand-written because the worker handle prints as noise; the
/// service state, the setup generation, and whether the worker is started
/// are the useful summary.
pub(in crate::app) struct SnapcastRuntime {
    pub(in crate::app) state: ServiceState,
    generation: SetupGeneration,
    worker_generation: Option<SetupGeneration>,
    /// The token naming the worker start the runtime listens to: every event
    /// carries it, so a replaced worker's late events drop instead of
    /// mutating what came after it.
    worker_tag: u64,
    pub(in crate::app) sender: Option<SnapcastSender>,
    pub(in crate::app) event_tx: mpsc::Sender<(u64, mbv_snapcast::SnapcastEvent)>,
    pub(in crate::app) event_rx: mpsc::Receiver<(u64, mbv_snapcast::SnapcastEvent)>,
    pub(in crate::app) snap_state: Option<SnapState>,
    pub(in crate::app) pending: std::collections::HashMap<u64, PendingRequest>,
    /// This machine's Snapclient identity (`mbv-` and the host name), read
    /// once at construction: the id the local Owner's Snapclient registers
    /// under, which the Snapcast projection marks its row with. The
    /// supervisor's spawn reads [`mbv_snapcast::host_id`] fresh instead.
    pub(in crate::app) this_machine_id: String,
    /// The request-id counter every outbound request takes its id from. It
    /// never resets: the worker's handshake ids are its own and never cross
    /// the pending map, so a monotonic counter keeps every in-flight id
    /// unique across worker replacements.
    pub(in crate::app) rpc: RpcRequests,
    /// The slider coalescing machine (`add-snapcast-service` design D3):
    /// keyed by one Snapclient id and the property its slider sets
    /// (`"volume"` or `"latency"` — a group volume slider decomposes into
    /// its member Snapclients), at most one request in flight and one value
    /// pending per key.
    pub(in crate::app) sliders: Coalesced<(String, &'static str), i64>,
}

impl SnapcastRuntime {
    #[must_use]
    pub fn new(configured: bool) -> Self {
        let (event_tx, event_rx) = mpsc::channel();
        Self {
            state: if configured {
                ServiceState::Connecting
            } else {
                ServiceState::NotConfigured
            },
            generation: SetupGeneration::default(),
            worker_generation: None,
            worker_tag: 0,
            sender: None,
            event_tx,
            event_rx,
            snap_state: None,
            pending: std::collections::HashMap::new(),
            this_machine_id: mbv_snapcast::host_id(),
            rpc: RpcRequests::new(),
            sliders: Coalesced::new(),
        }
    }

    /// Record the generation the worker started at and hand back the token
    /// that names this start: an event applies only while the runtime still
    /// sits on that generation and the token is still the current one.
    pub(crate) fn record_worker_start(&mut self) -> u64 {
        self.worker_tag += 1;
        self.worker_generation = Some(self.generation);
        self.worker_tag
    }

    /// Whether a worker event applies: it carries the current worker start's
    /// token, and no setup, removal, or cancellation has moved the generation
    /// on since that worker started.
    #[must_use]
    pub(in crate::app) fn worker_events_current(&self, tag: u64) -> bool {
        tag == self.worker_tag && self.worker_generation == Some(self.generation)
    }

    /// Re-adopt the still-running worker after a failed or cancelled
    /// re-setup: the worker never stopped, so its events are current again
    /// under the generation the attempt left behind. No-op without a
    /// running worker.
    ///
    /// The attempt moved the generation, so every event that arrived while
    /// it ran — a `Ready`, a `Lost`, and possibly the answer to a request
    /// still in flight — was dropped with it. The held state can therefore
    /// be stale until the next `Server.OnUpdate` or reconnect; a fresh
    /// `Server.GetStatus` queues the catch-up, and its answer replaces the
    /// held state.
    ///
    /// Re-adoption forgets the requests in flight when the attempt began,
    /// exactly as a connection loss does. That discard is safe: an answer
    /// that arrived during the attempt was dropped, so no in-flight request
    /// is guaranteed an answer, and without the forget a coalescing slot
    /// waiting on one would latch and keep that Snapclient's slider silent
    /// until some later connection loss. The worker did keep running, so an
    /// answer can still arrive after the re-adoption; it finds no pending
    /// entry, and the response path ignores an id no entry holds. The
    /// queued `Server.GetStatus` answers on the same socket after whatever
    /// is in flight, so the held state converges on the server's.
    pub(crate) fn readopt_worker(&mut self) {
        if self.sender.is_none() {
            return;
        }
        self.worker_generation = Some(self.generation);
        self.forget_unanswered_requests();
        self.queue_server_get_status();
    }

    /// Send one `Server.GetStatus` through the running worker and remember
    /// it, so its answer replaces the held state. A frame the worker did not
    /// take records nothing: no response will ever answer it (PR 1091
    /// review, 2026-12-03).
    fn queue_server_get_status(&mut self) {
        let Some(sender) = &self.sender else {
            return;
        };
        let request = self.rpc.server_get_status();
        if sender.send(&request) {
            self.pending
                .insert(request.id(), PendingRequest::of(&request));
        }
    }

    pub(crate) fn begin_setup(&mut self) -> SetupGeneration {
        self.generation = self.generation.next();
        self.state = ServiceState::Connecting;
        self.generation
    }

    pub fn cancel_setup(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        if !self.accepts(generation) {
            return false;
        }
        self.generation = self.generation.next();
        self.state = state;
        true
    }

    /// Removal invalidates every in-flight completion, stops the worker, and
    /// drops the held server state and the pending requests with it.
    pub(crate) fn remove_setup(&mut self) -> SetupGeneration {
        self.generation = self.generation.next();
        self.stop_worker();
        self.state = ServiceState::NotConfigured;
        self.generation
    }

    /// Stop the worker and drop what it reported. A replacement runs this
    /// before the new worker starts, so no stale state survives the swap.
    pub(crate) fn stop_worker(&mut self) {
        if let Some(sender) = self.sender.take() {
            sender.shutdown();
        }
        self.worker_generation = None;
        self.drop_held_state();
        // Events the stopped worker already reported are stale the moment
        // the held state drops; drain them so a replacement never applies
        // them to its fresh state.
        while self.event_rx.try_recv().is_ok() {}
    }

    /// Drop the server state and every fact that depends on it: the pending
    /// requests no connection will answer, and the coalescing sliders whose
    /// in-flight values are gone with them.
    pub(in crate::app) fn drop_held_state(&mut self) {
        self.snap_state = None;
        self.forget_unanswered_requests();
    }

    /// Forget the requests no answer can reach: the pending map, and the
    /// coalescing sliders whose in-flight values went with them. Both a
    /// connection loss and a re-adoption after a failed or cancelled
    /// re-setup run this, so no unanswered request stays awaited and no
    /// slider slot stays latched.
    fn forget_unanswered_requests(&mut self) {
        self.pending.clear();
        self.sliders = Coalesced::new();
    }

    #[must_use]
    pub fn accepts(&self, generation: SetupGeneration) -> bool {
        self.generation == generation
    }
}

impl std::fmt::Debug for SnapcastRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SnapcastRuntime")
            .field("state", &self.state)
            .field("generation", &self.generation)
            .field("worker_started", &self.sender.is_some())
            .field("event_tx", &self.event_tx)
            .field("event_rx", &self.event_rx)
            .field("has_snap_state", &self.snap_state.is_some())
            .field("pending", &self.pending.len())
            .field("this_machine_id", &self.this_machine_id)
            .field("worker_generation", &self.worker_generation)
            .field("worker_tag", &self.worker_tag)
            .field("rpc", &self.rpc)
            .field("sliders", &self.sliders)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::{EmbyRuntime, ServiceState, SnapcastRuntime};

    #[test]
    fn absent_emby_has_no_client_and_is_not_ready() {
        let runtime = EmbyRuntime::new(false);
        assert_eq!(runtime.state, ServiceState::NotConfigured);
        assert!(runtime.client.is_none());
    }

    #[test]
    fn removal_invalidates_in_flight_completion() {
        let mut runtime = EmbyRuntime::new(true);
        let generation = runtime.generation();
        runtime.remove_setup();
        assert!(!runtime.accepts(generation));
        assert_eq!(runtime.state, ServiceState::NotConfigured);
    }

    /// Owns the construction contract of the Snapcast runtime (change
    /// `add-snapcast-service`, design D3): without a saved setup it is Not
    /// configured; with one it is Connecting but its worker is not started
    /// and no server state is held.
    #[test]
    fn snapcast_runtime_construction() {
        let unconfigured = SnapcastRuntime::new(false);
        assert_eq!(unconfigured.state, ServiceState::NotConfigured);
        assert!(unconfigured.sender.is_none());
        assert!(unconfigured.snap_state.is_none());
        assert!(unconfigured.pending.is_empty());

        let configured = SnapcastRuntime::new(true);
        assert_eq!(configured.state, ServiceState::Connecting);
        assert!(configured.sender.is_none());
        assert!(configured.snap_state.is_none());
    }
}
