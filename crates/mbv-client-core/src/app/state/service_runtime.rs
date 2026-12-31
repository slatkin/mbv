use mbv_audiobookshelf::AudiobookshelfUser;
use mbv_core::service_runtime::{ServiceState, SetupGeneration};
use mbv_emby::EmbyClient;
use mbv_opds::{KosyncStatus, OpdsClient};
use mbv_snapcast::{Coalesced, PendingRequest, RpcRequests, SnapState, SnapcastSender};
use mbv_subsonic::{MusicFolder, SubsonicClient};
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

/// The setup gate every per-Service runtime owns (issue 1109): the generation
/// a completion must still carry, the `ServiceState` the Service reports, and
/// the payload the committed setup carries. `T` is that payload: Emby's
/// client, the Audiobookshelf user, Subsonic's client, and `()` for Snapcast,
/// whose setup commits none.
#[derive(Debug)]
pub(in crate::app) struct SetupGate<T> {
    /// The state the Service reports, as the Clients paint it. Callers read
    /// and set it directly.
    pub(in crate::app) state: ServiceState,
    generation: SetupGeneration,
    /// What the committed setup carries; removal drops it. Callers read and
    /// set it directly.
    pub(in crate::app) committed: Option<T>,
}

/// The state a Service's saved setup and credential leave it in: Not
/// configured without a setup, Needs authentication when the setup's credential
/// is gone, and Connecting when a request can be made. Every Remote Service
/// seeds its runtime and starts its startup worker from this one formula.
#[must_use]
pub(in crate::app) fn initial_service_state(
    configured: bool,
    credential_present: bool,
) -> ServiceState {
    match (configured, credential_present) {
        (false, _) => ServiceState::NotConfigured,
        (true, true) => ServiceState::Connecting,
        (true, false) => ServiceState::NeedsAuthentication,
    }
}

/// The state a Service reports when its startup worker stopped without
/// answering: Unavailable for a launch that had reached Connecting, and the
/// state its saved setup and credential leave otherwise.
#[must_use]
pub(in crate::app) fn startup_disconnect_state(
    configured: bool,
    credential_present: bool,
) -> ServiceState {
    match initial_service_state(configured, credential_present) {
        ServiceState::Connecting => ServiceState::Unavailable,
        state => state,
    }
}

impl<T> SetupGate<T> {
    /// A gate for a Service with a saved setup (`configured`) or without one.
    #[must_use]
    pub fn new(configured: bool) -> Self {
        Self::with_credential(configured, true)
    }

    /// A gate for a Service whose saved setup is `configured` and whose setup's
    /// credential is stored (`credential_present`).
    #[must_use]
    pub fn with_credential(configured: bool, credential_present: bool) -> Self {
        Self {
            state: initial_service_state(configured, credential_present),
            generation: SetupGeneration::default(),
            committed: None,
        }
    }

    #[must_use]
    pub const fn generation(&self) -> SetupGeneration {
        self.generation
    }

    #[must_use]
    pub fn accepts(&self, generation: SetupGeneration) -> bool {
        self.generation == generation
    }

    /// Start an attempt: move the generation on, so every completion of the
    /// setup it replaces is refused, and report Connecting.
    pub(crate) fn begin_setup(&mut self) -> SetupGeneration {
        self.generation = self.generation.next();
        self.state = ServiceState::Connecting;
        self.generation
    }

    /// Move the generation on without changing the state, so every completion
    /// of the attempt it replaces is refused and the Service keeps reporting
    /// what it last answered. The Filesystem folder reads use it: their state
    /// follows the folders and is never Connecting.
    pub(crate) fn advance_generation(&mut self) -> SetupGeneration {
        self.generation = self.generation.next();
        self.generation
    }

    /// Start a startup attempt from the Service's saved setup: a launch with no
    /// setup, or with a setup whose credential is gone, starts no worker and
    /// only reports its state. A servable setup starts one and hands back the
    /// generation it was issued under.
    pub(crate) fn begin_startup(
        &mut self,
        configured: bool,
        credential_present: bool,
    ) -> Option<SetupGeneration> {
        let state = initial_service_state(configured, credential_present);
        if state != ServiceState::Connecting {
            self.state = state;
            return None;
        }
        Some(self.begin_setup())
    }

    /// Report the state a finished attempt leaves, once its generation still
    /// holds. The generation stays: the completion's own gate already ran.
    pub fn complete(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        if !self.accepts(generation) {
            return false;
        }
        self.state = state;
        true
    }

    /// Commit what a finished setup carries, once its generation still holds,
    /// and report Ready.
    pub(crate) fn commit_ready(&mut self, generation: SetupGeneration, payload: T) -> bool {
        if !self.accepts(generation) {
            return false;
        }
        self.committed = Some(payload);
        self.state = ServiceState::Ready;
        true
    }

    /// Abandon an attempt: refuse every later completion of it and report the
    /// state the user's action leaves.
    pub fn cancel_setup(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        if !self.accepts(generation) {
            return false;
        }
        self.generation = self.generation.next();
        self.state = state;
        true
    }

    /// Remove the setup: invalidate every in-flight completion and drop what
    /// the committed setup carried.
    pub(crate) fn remove_setup(&mut self) -> SetupGeneration {
        self.generation = self.generation.next();
        self.committed = None;
        self.state = ServiceState::NotConfigured;
        self.generation
    }
}

/// The attempt-side view of a setup gate, one trait for every Remote Service's
/// runtime whatever its payload. The setup lifecycle reaches each Service's gate
/// through it (`App::setup_gate`), so one code path serves all five.
pub(in crate::app) trait AttemptGate {
    fn state(&self) -> ServiceState;
    fn accepts(&self, generation: SetupGeneration) -> bool;
    fn begin_setup(&mut self) -> SetupGeneration;
    fn complete(&mut self, generation: SetupGeneration, state: ServiceState) -> bool;
}

impl<T> AttemptGate for SetupGate<T> {
    fn state(&self) -> ServiceState {
        self.state
    }

    fn accepts(&self, generation: SetupGeneration) -> bool {
        SetupGate::accepts(self, generation)
    }

    fn begin_setup(&mut self) -> SetupGeneration {
        SetupGate::begin_setup(self)
    }

    fn complete(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        SetupGate::complete(self, generation, state)
    }
}

/// The concrete Emby runtime: a setup gate whose committed payload is the Emby
/// client, and nothing else. No placeholder client is created when Emby is
/// absent; the payload is populated only after a real setup is selected.
pub(in crate::app) type EmbyRuntime = SetupGate<Arc<Mutex<EmbyClient>>>;

impl SetupGate<Arc<Mutex<EmbyClient>>> {
    /// A gate whose committed setup already carries a client.
    pub fn ready(client: Arc<Mutex<EmbyClient>>) -> Self {
        Self {
            state: ServiceState::Ready,
            generation: SetupGeneration::default(),
            committed: Some(client),
        }
    }
}

impl Default for SetupGate<Arc<Mutex<EmbyClient>>> {
    fn default() -> Self {
        Self::new(false)
    }
}

/// Runtime-only Audiobookshelf identity and availability: a setup gate whose
/// committed payload is the Audiobookshelf user. The API key is intentionally
/// absent; callers load it from the Service secret boundary.
pub(in crate::app) type AudiobookshelfRuntime = SetupGate<AudiobookshelfUser>;

/// Runtime-only Subsonic availability and the state of the committed setup
/// (change `add-subsonic-service`, design D9). The password never lives here:
/// the client of the committed setup carries it, and the Service secret
/// boundary is its only store. `folders` is the Music folder list a startup
/// asked the server for.
#[derive(Debug)]
pub(in crate::app) struct SubsonicRuntime {
    pub(in crate::app) gate: SetupGate<SubsonicClient>,
    /// The server's Music folders, as `getMusicFolders` listed them.
    pub(in crate::app) folders: Vec<MusicFolder>,
}

impl SubsonicRuntime {
    #[must_use]
    pub fn new(configured: bool) -> Self {
        Self::with_credential(configured, true)
    }

    /// A runtime for a Service whose saved setup is `configured` and whose
    /// credential is stored (`credential_present`).
    #[must_use]
    pub fn with_credential(configured: bool, credential_present: bool) -> Self {
        Self {
            gate: SetupGate::with_credential(configured, credential_present),
            folders: Vec::new(),
        }
    }

    #[must_use]
    pub const fn generation(&self) -> SetupGeneration {
        self.gate.generation()
    }

    #[must_use]
    pub fn accepts(&self, generation: SetupGeneration) -> bool {
        self.gate.accepts(generation)
    }

    pub fn complete(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        self.gate.complete(generation, state)
    }

    pub(crate) fn commit_ready(
        &mut self,
        generation: SetupGeneration,
        client: SubsonicClient,
    ) -> bool {
        self.gate.commit_ready(generation, client)
    }

    pub fn cancel_setup(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        self.gate.cancel_setup(generation, state)
    }

    /// Removal invalidates every in-flight completion and drops the folder
    /// list with the setup that named it.
    pub(crate) fn remove_setup(&mut self) -> SetupGeneration {
        self.folders.clear();
        self.gate.remove_setup()
    }
}

/// What a validated or started OPDS connection hands the runtime: the client
/// the attempt built from the setup's values, and whether that server answered
/// the `KOSync` probe (change `add-opds-ebook-reader`, design D3).
pub(in crate::app) struct OpdsConnection {
    pub(in crate::app) client: OpdsClient,
    pub(in crate::app) kosync: KosyncStatus,
}

/// Runtime-only OPDS availability and whether the committed server answers
/// `KOSync` (change `add-opds-ebook-reader`, design D3). The password never
/// lives here: the client of the committed setup carries it, and the OPDS
/// secret file is its only store.
pub(in crate::app) struct OpdsRuntime {
    pub(in crate::app) gate: SetupGate<OpdsClient>,
    /// Whether the committed server answers the `KOSync` probe. A setup that
    /// validates or starts reports what its own probe answered; a removal or a
    /// failed attempt reports [`KosyncStatus::Unavailable`], because no
    /// committed connection is left to sync against.
    pub(in crate::app) kosync: KosyncStatus,
    /// The fetch worker seam (change `add-opds-ebook-reader`, review fix for PR
    /// #1166, finding 5), whose shape is
    /// [`OpdsWorker`](crate::app::dispatch::opds::worker::OpdsWorker): every
    /// catalog request and every book file runs off the core thread, and its one
    /// completion lands on the Client's tick. Production spawns the thread; a
    /// test answers the job at once, so no test starts one or waits for one.
    pub(in crate::app) worker: crate::app::dispatch::opds::worker::OpdsWorker,
}

impl OpdsRuntime {
    #[must_use]
    pub fn new(configured: bool) -> Self {
        Self::with_credential(configured, true)
    }

    /// A runtime for a Service whose saved setup is `configured` and whose
    /// credential is stored (`credential_present`).
    #[must_use]
    pub fn with_credential(configured: bool, credential_present: bool) -> Self {
        Self {
            gate: SetupGate::with_credential(configured, credential_present),
            kosync: KosyncStatus::Unavailable,
            worker: Box::new(crate::app::dispatch::opds::worker::spawn_opds_job),
        }
    }

    #[must_use]
    pub const fn generation(&self) -> SetupGeneration {
        self.gate.generation()
    }

    #[must_use]
    pub fn accepts(&self, generation: SetupGeneration) -> bool {
        self.gate.accepts(generation)
    }

    pub fn complete(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        self.gate.complete(generation, state)
    }

    /// Commit what a finished setup carries: the client the attempt built and
    /// the `KOSync` answer its probe gave.
    pub(crate) fn commit_ready(
        &mut self,
        generation: SetupGeneration,
        connection: OpdsConnection,
    ) -> bool {
        if !self.gate.commit_ready(generation, connection.client) {
            return false;
        }
        self.kosync = connection.kosync;
        true
    }

    /// Abandon an attempt: refuse every later completion of it and report the
    /// state the user's action leaves. The `KOSync` answer goes with it.
    pub fn cancel_setup(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        self.kosync = KosyncStatus::Unavailable;
        self.gate.cancel_setup(generation, state)
    }

    /// Removal invalidates every in-flight completion, drops the committed
    /// client, and forgets the server's `KOSync` answer.
    pub(crate) fn remove_setup(&mut self) -> SetupGeneration {
        self.kosync = KosyncStatus::Unavailable;
        self.gate.remove_setup()
    }
}

/// `Debug` is hand-written because [`OpdsClient`] holds a TLS agent the derive
/// cannot print; the state, the generation, and whether a client is committed
/// are the useful summary. The worker seam is a closure, which prints as noise.
impl std::fmt::Debug for OpdsRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpdsRuntime")
            .field("state", &self.gate.state)
            .field("generation", &self.gate.generation())
            .field("client_committed", &self.gate.committed.is_some())
            .field("kosync", &self.kosync)
            .field("worker", &"<opds fetch seam>")
            .finish()
    }
}

/// One added Filesystem folder and whether mbv can read it (change
/// `add-filesystem-service`, design D3): the path as the configuration saved
/// it, and the answer of that folder's own `metadata` read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct FolderStatus {
    pub(in crate::app) path: PathBuf,
    pub(in crate::app) readable: bool,
}

/// The Filesystem Service's state (spec `filesystem-service` *The Filesystem
/// Service state follows its folders*, design D3): Not configured without a
/// folder, Disabled while the Service is off, Ready when one or more added
/// folders can be read, and Unavailable when folders are added and none can
/// be. The Service has no server and no credential, so it is never Connecting
/// or Needs authentication.
#[must_use]
pub(in crate::app) fn filesystem_state(enabled: bool, folders: &[FolderStatus]) -> ServiceState {
    if folders.is_empty() {
        ServiceState::NotConfigured
    } else if !enabled {
        ServiceState::Disabled
    } else if folders.iter().any(|folder| folder.readable) {
        ServiceState::Ready
    } else {
        ServiceState::Unavailable
    }
}

/// Runtime-only Filesystem availability and the folder list a read answered
/// (change `add-filesystem-service`, design D3). Every folder starts unread
/// until its own `metadata` read lands, and the gate carries the generation
/// that read was issued under, so a folder list a toggle or a later read
/// replaced never applies.
#[derive(Debug)]
pub(in crate::app) struct FilesystemRuntime {
    pub(in crate::app) gate: SetupGate<()>,
    pub(in crate::app) folders: Vec<FolderStatus>,
}

impl FilesystemRuntime {
    /// A runtime for the saved `folders`, reporting the state their own answer
    /// gives before any read: no folder is Not configured, a Service turned off
    /// Disabled, and folders Unavailable until one is known readable.
    #[must_use]
    pub fn new(folders: Vec<PathBuf>, enabled: bool) -> Self {
        let folders: Vec<FolderStatus> = folders
            .into_iter()
            .map(|path| FolderStatus {
                path,
                readable: false,
            })
            .collect();
        let mut gate = SetupGate::new(false);
        gate.state = filesystem_state(enabled, &folders);
        Self { gate, folders }
    }

    #[must_use]
    pub fn accepts(&self, generation: SetupGeneration) -> bool {
        self.gate.accepts(generation)
    }

    /// Start a folder read under a generation that refuses the answer of the
    /// read it replaces, and report the state the folders held give a Service
    /// that is `enabled`. The Service is never Connecting, so the read's own
    /// answer is what moves it: folders that are not known readable yet report
    /// Unavailable.
    pub(in crate::app) fn begin_read(&mut self, enabled: bool) -> SetupGeneration {
        let generation = self.gate.advance_generation();
        self.gate.state = filesystem_state(enabled, &self.folders);
        generation
    }

    /// Store a read's answer once its generation still holds, and report the
    /// state the folders now give. A superseded read applies nothing.
    pub(in crate::app) fn apply_read(
        &mut self,
        generation: SetupGeneration,
        folders: Vec<FolderStatus>,
        enabled: bool,
    ) -> bool {
        if !self.accepts(generation) {
            return false;
        }
        self.folders = folders;
        self.gate.state = filesystem_state(enabled, &self.folders);
        true
    }

    /// Stop the runtime: refuse every read in flight and report the state the
    /// folders give a Service that is off. The folder list stays, so turning the
    /// Service back on reads the same folders.
    pub(in crate::app) fn stop(&mut self) {
        self.gate.advance_generation();
        self.gate.state = filesystem_state(false, &self.folders);
    }
}

/// The concrete Snapcast runtime (change `add-snapcast-service`, design D3)./// Snapcast is unauthenticated, so its state is never `NeedsAuthentication`,
/// and its setup commits no payload. The worker starts only through setup or
/// startup, so `sender` stays `None` until then; `event_tx` is cloned into the
/// worker at its start and `event_rx` drains on the Client tick. `snap_state`
/// is the last server snapshot the worker reported; `pending` maps one
/// in-flight request id to what it asked, so a response can be applied and an
/// error can name its action.
///
/// `Debug` is hand-written because the worker handle prints as noise; the
/// service state, the setup generation, and whether the worker is started
/// are the useful summary.
pub(in crate::app) struct SnapcastRuntime {
    pub(in crate::app) gate: SetupGate<()>,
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
            gate: SetupGate::new(configured),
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
        self.worker_generation = Some(self.gate.generation());
        self.worker_tag
    }

    /// Whether a worker event applies: it carries the current worker start's
    /// token, and no setup, removal, or cancellation has moved the generation
    /// on since that worker started.
    #[must_use]
    pub(in crate::app) fn worker_events_current(&self, tag: u64) -> bool {
        tag == self.worker_tag && self.worker_generation == Some(self.gate.generation())
    }

    /// Re-adopt the still-running worker after a failed or cancelled
    /// re-setup: the worker never stopped, so its events are current again
    /// under the generation the attempt left behind. No-op without a
    /// running worker.
    ///
    /// The attempt moved the generation, so every event that arrived while
    /// it ran — a `Ready`, a `Lost`, and possibly the answer to a request
    /// still in flight — was dropped with it. The held state can therefore be
    /// stale until the next `Server.OnUpdate` or reconnect; a fresh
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
        self.worker_generation = Some(self.gate.generation());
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
        self.gate.begin_setup()
    }

    pub fn cancel_setup(&mut self, generation: SetupGeneration, state: ServiceState) -> bool {
        self.gate.cancel_setup(generation, state)
    }

    /// Removal invalidates every in-flight completion, stops the worker, and
    /// drops the held server state and the pending requests with it.
    pub(crate) fn remove_setup(&mut self) -> SetupGeneration {
        self.stop_worker();
        self.gate.remove_setup()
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
        self.gate.accepts(generation)
    }
}

impl std::fmt::Debug for SnapcastRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SnapcastRuntime")
            .field("state", &self.gate.state)
            .field("generation", &self.gate.generation())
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
    use super::{
        EmbyRuntime, ServiceState, SetupGate, SnapcastRuntime, initial_service_state,
        startup_disconnect_state,
    };

    /// Owns the contract every Remote Service's runtime seeds its state from and
    /// reports when its startup worker stops without answering: a saved setup
    /// with its credential starts Connecting and reports Unavailable when the
    /// worker says nothing, one without needs authentication, and no setup is
    /// Not configured.
    #[test]
    fn a_saved_setup_and_its_credential_decide_the_state() {
        assert_eq!(initial_service_state(true, true), ServiceState::Connecting);
        assert_eq!(
            startup_disconnect_state(true, true),
            ServiceState::Unavailable
        );
        assert_eq!(
            initial_service_state(true, false),
            ServiceState::NeedsAuthentication
        );
        assert_eq!(
            startup_disconnect_state(true, false),
            ServiceState::NeedsAuthentication
        );
        assert_eq!(
            initial_service_state(false, true),
            ServiceState::NotConfigured
        );
        assert_eq!(
            startup_disconnect_state(false, true),
            ServiceState::NotConfigured
        );
    }

    #[test]
    fn absent_emby_has_no_client_and_is_not_ready() {
        let runtime = EmbyRuntime::new(false);
        assert_eq!(runtime.state, ServiceState::NotConfigured);
        assert!(runtime.committed.is_none());
    }

    #[test]
    fn removal_invalidates_in_flight_completion() {
        let mut runtime = EmbyRuntime::new(true);
        let generation = runtime.generation();
        runtime.remove_setup();
        assert!(!runtime.accepts(generation));
        assert_eq!(runtime.state, ServiceState::NotConfigured);
    }

    /// Owns the gate contract of issue 1109: a completion applies only while
    /// its generation is the current one, and starting an attempt moves the
    /// generation on.
    #[test]
    fn a_completion_applies_only_while_its_generation_holds() {
        let mut gate: SetupGate<()> = SetupGate::new(true);
        let stale = gate.generation();
        let current = gate.begin_setup();
        assert!(!gate.complete(stale, ServiceState::Ready));
        assert!(gate.complete(current, ServiceState::Unavailable));
        assert_eq!(gate.state, ServiceState::Unavailable);
    }

    /// Owns the construction contract of the Snapcast runtime (change
    /// `add-snapcast-service`, design D3): without a saved setup it is Not
    /// configured; with one it is Connecting but its worker is not started
    /// and no server state is held.
    #[test]
    fn snapcast_runtime_construction() {
        let unconfigured = SnapcastRuntime::new(false);
        assert_eq!(unconfigured.gate.state, ServiceState::NotConfigured);
        assert!(unconfigured.sender.is_none());
        assert!(unconfigured.snap_state.is_none());
        assert!(unconfigured.pending.is_empty());

        let configured = SnapcastRuntime::new(true);
        assert_eq!(configured.gate.state, ServiceState::Connecting);
        assert!(configured.sender.is_none());
        assert!(configured.snap_state.is_none());
    }
}
