use mbv_audiobookshelf::AudiobookshelfUser;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_emby::EmbyClient;
use mbv_snapcast::{Coalesced, PendingRequest, RpcRequest, RpcRequests, SnapState, SnapcastSender};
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
    /// The changes this client's in-flight requests ask for, by request id, so
    /// the notification that reports one is the user's own change and flashes
    /// no toast. An entry drops with its request's answer, or with the
    /// connection that can no longer answer it.
    pub(in crate::app) own_changes: std::collections::HashMap<u64, OwnChange>,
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

/// One change this client asked the Snapserver for, in flight: the
/// notification that reports it is the user's own change, so it flashes no
/// toast (spec `gui-snapcast-screen` *A change made elsewhere shows a toast*).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) enum OwnChange {
    /// A group moved to a stream, from one `Group.SetStream`.
    Stream { group_id: String, stream_id: String },
    /// Snapclients moved into a group, from one `Group.SetClients`.
    Move { client_ids: Vec<String> },
}

impl OwnChange {
    /// The change `request` asks for, `None` for every request whose
    /// notification has no toast to suppress.
    fn of(request: &RpcRequest) -> Option<Self> {
        let params = request.params()?;
        match request.method() {
            "Group.SetStream" => Some(Self::Stream {
                group_id: params.get("id")?.as_str()?.to_owned(),
                stream_id: params.get("stream_id")?.as_str()?.to_owned(),
            }),
            "Group.SetClients" => {
                let client_ids: Vec<String> = params
                    .get("clients")?
                    .as_array()?
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_owned)
                    .collect();
                (!client_ids.is_empty()).then_some(Self::Move { client_ids })
            }
            _ => None,
        }
    }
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
            own_changes: std::collections::HashMap::new(),
            rpc: RpcRequests::new(),
            sliders: Coalesced::new(),
        }
    }

    /// Record the change one outbound request asks for, so the notification
    /// that reports it flashes no toast: the user made it in mbv.
    pub(in crate::app) fn record_own_change(&mut self, request: &RpcRequest) {
        if let Some(change) = OwnChange::of(request) {
            self.own_changes.insert(request.id(), change);
        }
    }

    /// Forget the own change the request `id` answers, whether the answer was a
    /// result or an error.
    pub(in crate::app) fn forget_own_change(&mut self, id: u64) {
        self.own_changes.remove(&id);
    }

    /// Whether an in-flight request of this client asked for the stream change
    /// the notification reports.
    #[must_use]
    pub(in crate::app) fn owns_stream_change(&self, group_id: &str, stream_id: &str) -> bool {
        self.own_changes.values().any(|change| {
            matches!(
                change,
                OwnChange::Stream {
                    group_id: own_group,
                    stream_id: own_stream,
                } if own_group == group_id && own_stream == stream_id
            )
        })
    }

    /// Whether an in-flight request of this client moved the Snapclient the
    /// membership notification reports.
    #[must_use]
    pub(in crate::app) fn owns_move(&self, client_id: &str) -> bool {
        self.own_changes.values().any(|change| {
            matches!(
                change,
                OwnChange::Move { client_ids } if client_ids.iter().any(|id| id == client_id)
            )
        })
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
    pub(crate) fn readopt_worker(&mut self) {
        if self.sender.is_some() {
            self.worker_generation = Some(self.generation);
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
    /// requests no connection will answer, the own changes they carried, and
    /// the coalescing sliders whose in-flight values are gone with them.
    pub(in crate::app) fn drop_held_state(&mut self) {
        self.snap_state = None;
        self.pending.clear();
        self.own_changes.clear();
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
            .field("own_changes", &self.own_changes.len())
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
