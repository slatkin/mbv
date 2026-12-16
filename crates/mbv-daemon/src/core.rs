use std::collections::HashMap;
use std::os::unix::net::UnixListener;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::ws::all_audio;
use crate::ctrl::{ClientRegistry, CtrlClientId, CtrlSender, serialize_ctrl_event};
use crate::{AudiobookshelfOwnerContext, SubsonicOwnerContext};
use mbv_audiobookshelf::{AudiobookshelfBookProgress, AudiobookshelfProgress};
use mbv_ctrl::player::PlayerEvent;
use mbv_ctrl::{
    AudiobookshelfBookProgressEvent, AudiobookshelfProgressEvent, CtrlCmd, CtrlEvent,
    PlaybackGeneration, PlaybackIntent, PlaybackIntentAction, PlaybackIntentEvent,
    PlaybackIntentOutcome, PlaybackRequestId,
};
use mbv_emby::EmbyClient;
use mbv_emby_model::EmbyItem;
use mbv_player::{HandoffOverrides, Player};
use mbv_queue::{ExecSlot, PlaybackQueue, QueueItem, QueueSlotId, StartSlotObservation};
use mbv_ws::WsEvent;

mod named_queues;
mod replace_start;
pub use named_queues::{NamedQueueStore, NamedQueueTarget, RestingNamedQueue};
pub(crate) use named_queues::{NamedQueuesSaved, named_queues_state};
mod transition_dispatch;

pub(super) use replace_start::PendingReplaceStart;
pub(super) use transition_dispatch::{
    dispatch_slot_jump, expire_and_redispatch, reset_slot_jumps, send_jump_or_cold_start,
    settle_and_redispatch, settle_remote_transition, take_promoted_origin,
};

pub(super) fn bind_ctrl_listener() -> Option<UnixListener> {
    let path = mbv_config::control_socket_path();
    let _ = std::fs::remove_file(&path);
    match UnixListener::bind(&path) {
        Ok(listener) => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
            }
            Some(listener)
        }
        Err(e) => {
            tracing::error!(name: "daemon.ctrl_socket_bind.failed", target: "daemon", error = %e, "ctrl socket bind failed; remote TUI unavailable");
            None
        }
    }
}

pub(super) enum QueuePersistenceRequest {
    Save(Box<mbv_config::StayAliveQueueState>),
    /// The whole Named-queue state (gui-named-queues design D6): every queue's
    /// name, source, lineage, start slot, and slots with their identities, and
    /// the current queue's identity.
    SaveNamedQueues(Box<mbv_config::NamedQueuesState>),
    Flush(mpsc::SyncSender<()>),
}

pub(super) enum DaemonEvent {
    Player(PlayerEvent),
    Transport(mbv_ctrl::TransportCommand),
    Ws {
        generation: mbv_core::service_runtime::SetupGeneration,
        event: WsEvent,
    },
    /// Acknowledged Audiobookshelf progress from the daemon player's
    /// progress sender, routed here so the event loop can update the Bound
    /// queue and broadcast redacted progress to capable clients.
    AudiobookshelfProgress(mbv_player::AudiobookshelfProgressUpdate),
    /// Book-shaped counterpart to `AudiobookshelfProgress`, keyed by
    /// `library_item_id` only.
    AudiobookshelfBookProgress(mbv_player::AudiobookshelfBookProgressUpdate),
    /// Carries one bulk Audiobookshelf progress refresh for a queue's episode
    /// and book slots back to the daemon event loop. Both maps hold only the
    /// entries for items the queue holds.
    AudiobookshelfProgressRefreshed {
        generation: mbv_core::service_runtime::SetupGeneration,
        progress: HashMap<(String, String), AudiobookshelfProgress>,
        book_progress: HashMap<String, AudiobookshelfBookProgress>,
    },
    /// Carries freshly fetched Emby progress for a queue adopted from a
    /// persisted snapshot back to the daemon event loop.
    QueueEnriched(Vec<(QueueSlotId, EmbyItem)>),
    QueuePersistenceFailed(String),
    /// A ctrl handler changed the Named-queue state (gui-named-queues design
    /// D6). The event loop snapshots the live state at handling time — never
    /// a payload taken earlier, which a change handled ahead of the request
    /// could outrun — and writes it through the persistence worker, so the
    /// write never happens on the ctrl path.
    NamedQueuesDirty,
    /// The persistence worker failed to write a Named-queue snapshot. The
    /// event loop unsets its capture, so the next dirty event retries the
    /// write.
    NamedQueuesPersistFailed(String),
    /// Carries the requesting client's own event sender alongside the
    /// command, so a rejection (see #90) can be replied to that one client
    /// instead of broadcast to every connected TUI.
    Ctrl(CtrlCmd, CtrlClientId, CtrlSender),
    /// A Service explicitly rejected the Queue credential a lookup, playback,
    /// or report used (design D5a of `mbvd-queue-credentials`). Only the
    /// packaged owner acts on it: it reports the kind and drops that runtime.
    ServiceCredentialRejected(mbv_queue::ServiceKind),
    PlaybackResolved {
        start_idx: usize,
        start_ticks: i64,
        source: mbv_queue::QueueSource,
        client_id: CtrlClientId,
        request_id: PlaybackRequestId,
        generation: PlaybackGeneration,
        fetched: Result<Vec<EmbyItem>, crate::DaemonLibError>,
    },
    CtrlDisconnected(CtrlClientId),
    /// The window launch waiter thread reports the window process's exit
    /// status, keyed by the one-shot open token (tray-pin-swap design D3).
    OpenChildExited {
        token: String,
        success: bool,
    },
    /// The ctrl admission path consumed the pending open token: the launched
    /// window attached (tray-pin-swap design D4). The loop tells the launch
    /// machine, which returns to `Idle`.
    OpenAdmitted {
        token: String,
    },
    LastClientGone,
    /// One Cast-output event from the Cast connector or worker (cast-owner-
    /// output design D2/D8): connect and reconnect outcomes, and status-poll
    /// results from the Cast timers on the daemon tick.
    Cast(crate::cast::CastOwnerEvent),
    /// One Emby Session worker outcome (emby-session-owner-output design D4):
    /// poll results and, in later rows, load and transport outcomes.
    EmbySession(crate::emby_session::EmbySessionEvent),
    Shutdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlaybackIntentPhase {
    Accepted,
    Resolving,
    PlayerOpening,
    OutputBuffering,
    Applied,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct CurrentPlaybackIntent {
    pub(super) connection_id: CtrlClientId,
    pub(super) request_id: PlaybackRequestId,
    pub(super) generation: PlaybackGeneration,
    pub(super) action: PlaybackIntentAction,
    pub(super) phase: PlaybackIntentPhase,
    pub(super) accepted_at: Instant,
    pub(super) pipe_output: bool,
    pub(super) buffering_deadline: Option<Instant>,
}

/// Daemon-owned lifecycle state for the guarded direct-playback protocol.
/// Keeping this separate from the player status prevents queued commands and
/// early active flags from being mistaken for confirmed playback state.
#[derive(Default)]
pub(super) struct PlaybackIntentState {
    pub(super) current: Option<CurrentPlaybackIntent>,
}

impl PlaybackIntentState {
    pub(super) fn is_current(
        &self,
        connection_id: CtrlClientId,
        request_id: PlaybackRequestId,
        generation: PlaybackGeneration,
    ) -> bool {
        self.current.as_ref().is_some_and(|current| {
            current.connection_id == connection_id
                && current.request_id == request_id
                && current.generation == generation
        })
    }

    pub(super) fn accept(
        &mut self,
        connection_id: CtrlClientId,
        intent: PlaybackIntent,
        pipe_output: bool,
    ) -> Vec<PlaybackIntentEvent> {
        // A relative step (Next/Previous) has no resolve/open/buffer
        // lifecycle, so it must never latch as `current` — the only code
        // that settles `current` to Applied handles Play/SetPaused/Stop, so
        // a latched Next would sit Accepted forever and swallow every later
        // press from the connection. Dedup/ordering for relative steps is
        // owned by the owner's transition state (in-flight/queued).
        if matches!(
            intent.action,
            PlaybackIntentAction::Next | PlaybackIntentAction::Previous
        ) {
            return vec![PlaybackIntentEvent {
                request_id: intent.request_id,
                generation: intent.generation,
                outcome: PlaybackIntentOutcome::Accepted,
            }];
        }
        if let Some(current) = &self.current {
            let unresolved = current.phase != PlaybackIntentPhase::Applied;
            if unresolved && current.connection_id == connection_id {
                let equivalent = current.action == intent.action;
                if equivalent {
                    return vec![PlaybackIntentEvent {
                        request_id: intent.request_id,
                        generation: intent.generation,
                        outcome: PlaybackIntentOutcome::Coalesced {
                            canonical_request_id: current.request_id,
                        },
                    }];
                }
                if matches!(intent.action, PlaybackIntentAction::Stop)
                    || matches!(
                        (&current.action, &intent.action),
                        (
                            PlaybackIntentAction::Play { .. },
                            PlaybackIntentAction::Play { .. }
                        )
                    )
                {
                    let superseded = PlaybackIntentEvent {
                        request_id: current.request_id,
                        generation: current.generation,
                        outcome: PlaybackIntentOutcome::Superseded,
                    };
                    self.current = None;
                    let accepted = self.accept(connection_id, intent, pipe_output);
                    let mut events = vec![superseded];
                    events.extend(accepted);
                    return events;
                }
            }
        }
        let event = PlaybackIntentEvent {
            request_id: intent.request_id,
            generation: intent.generation,
            outcome: PlaybackIntentOutcome::Accepted,
        };
        self.current = Some(CurrentPlaybackIntent {
            connection_id,
            request_id: intent.request_id,
            generation: intent.generation,
            action: intent.action,
            phase: PlaybackIntentPhase::Accepted,
            accepted_at: Instant::now(),
            pipe_output,
            buffering_deadline: None,
        });
        vec![event]
    }

    pub(super) fn mark_resolving(&mut self, request_id: PlaybackRequestId) {
        if let Some(current) = &mut self.current
            && current.request_id == request_id
        {
            current.phase = PlaybackIntentPhase::Resolving;
        }
    }

    pub(super) fn mark_starting(&mut self, request_id: PlaybackRequestId) {
        if let Some(current) = &mut self.current
            && current.request_id == request_id
        {
            current.phase = PlaybackIntentPhase::PlayerOpening;
        }
    }

    pub(super) fn pipe_status(&self) -> Option<mbv_ctrl::PipePlaybackStatus> {
        use mbv_ctrl::PipePlaybackPhase;
        let current = self.current.as_ref()?;
        if !current.pipe_output {
            return None;
        }
        let (phase, estimated_remaining_ms) = match current.phase {
            PlaybackIntentPhase::Resolving => (PipePlaybackPhase::Resolving, None),
            PlaybackIntentPhase::PlayerOpening => (PipePlaybackPhase::PlayerOpening, None),
            PlaybackIntentPhase::OutputBuffering => (
                PipePlaybackPhase::OutputBuffering,
                current.buffering_deadline.map(|deadline| {
                    deadline
                        .saturating_duration_since(Instant::now())
                        .as_millis()
                        .try_into()
                        .unwrap_or(u64::MAX)
                }),
            ),
            PlaybackIntentPhase::Accepted | PlaybackIntentPhase::Applied => return None,
        };
        Some(mbv_ctrl::PipePlaybackStatus {
            request_id: current.request_id,
            generation: current.generation,
            phase,
            estimated_remaining_ms,
        })
    }

    pub(super) fn output_started_if_current(
        &mut self,
        delay: Option<Duration>,
    ) -> Option<(CtrlClientId, mbv_ctrl::PipePlaybackStatus)> {
        let current = self.current.as_mut()?;
        if !current.pipe_output || !matches!(current.action, PlaybackIntentAction::Play { .. }) {
            return None;
        }
        let (phase, estimated_remaining_ms) = if let Some(delay) = delay {
            current.phase = PlaybackIntentPhase::OutputBuffering;
            current.buffering_deadline = Some(Instant::now() + delay);
            (
                mbv_ctrl::PipePlaybackPhase::OutputBuffering,
                Some(delay.as_millis().try_into().unwrap_or(u64::MAX)),
            )
        } else {
            current.phase = PlaybackIntentPhase::Applied;
            (mbv_ctrl::PipePlaybackPhase::OutputStarted, None)
        };
        Some((
            current.connection_id,
            mbv_ctrl::PipePlaybackStatus {
                request_id: current.request_id,
                generation: current.generation,
                phase,
                estimated_remaining_ms,
            },
        ))
    }

    pub(super) fn settle_buffering_if_due(
        &mut self,
    ) -> Option<(CtrlClientId, PlaybackIntentEvent)> {
        let current = self.current.as_mut()?;
        if current.phase != PlaybackIntentPhase::OutputBuffering
            || current
                .buffering_deadline
                .is_none_or(|deadline| deadline > Instant::now())
        {
            return None;
        }
        current.phase = PlaybackIntentPhase::Applied;
        current.buffering_deadline = None;
        Some((
            current.connection_id,
            PlaybackIntentEvent {
                request_id: current.request_id,
                generation: current.generation,
                outcome: PlaybackIntentOutcome::Applied,
            },
        ))
    }

    pub(super) fn applied_if_current(
        &mut self,
        connection_id: CtrlClientId,
        request_id: PlaybackRequestId,
        generation: PlaybackGeneration,
    ) -> Option<PlaybackIntentEvent> {
        let current = self.current.as_mut()?;
        if current.connection_id != connection_id
            || current.request_id != request_id
            || current.generation != generation
        {
            return None;
        }
        current.phase = PlaybackIntentPhase::Applied;
        Some(PlaybackIntentEvent {
            request_id,
            generation,
            outcome: PlaybackIntentOutcome::Applied,
        })
    }

    pub(super) fn rejected_if_current(
        &mut self,
        connection_id: CtrlClientId,
        request_id: PlaybackRequestId,
        generation: PlaybackGeneration,
        reason: mbv_ctrl::PlaybackIntentRejection,
    ) -> Option<PlaybackIntentEvent> {
        let current = self.current.as_ref()?;
        if current.connection_id != connection_id
            || current.request_id != request_id
            || current.generation != generation
        {
            return None;
        }
        self.current = None;
        Some(PlaybackIntentEvent {
            request_id,
            generation,
            outcome: PlaybackIntentOutcome::Rejected { reason },
        })
    }

    pub(super) fn invalidate_connection(&mut self, connection_id: CtrlClientId) {
        if self
            .current
            .as_ref()
            .is_some_and(|current| current.connection_id == connection_id)
        {
            self.current = None;
        }
    }
}

use mbv_player::PlayerOwnerState;
use rand::SeedableRng;

/// The daemon's Player owner: the reusable [`PlayerOwnerState`] core plus the
/// daemon-only guarded direct-playback lifecycle coordinator. The daemon event
/// loop owns exactly one of these.
pub(super) struct DaemonPlayerOwner {
    pub(super) core: PlayerOwnerState,
    /// Guarded direct-playback lifecycle coordinator. Retained functionally
    /// as-is (task 3.2 folds its single `current` into the core `transitions`);
    /// kept here so the event loop owns one struct. Meaningless in Bare mode,
    /// so it stays daemon-side.
    pub(super) intents: PlaybackIntentState,
    /// Origin client of the transition currently in `core.transitions
    /// .queued_latest` (there is only ever one). Routes the `Superseded` event
    /// when it is displaced. task 3.5 folds transition/intent identity tracking
    /// together.
    pub(super) queued_transition_origin: Option<(PlaybackRequestId, CtrlClientId)>,
    /// The Owner's single active playback output (cast-owner-output design
    /// D1, emby-session-owner-output design D1): local playback, one Cast
    /// receiver, or one Emby Session. Starts and resets to Local.
    pub(super) output: crate::output::PlaybackOutput,
    /// The Cast selection waiting for its worker to connect (task 3.2).
    pub(super) pending_cast_connect: Option<crate::cast::PendingCastConnect>,
    /// The Emby Session selection waiting for its worker's device lookup
    /// (emby-session-owner-output task 3.2).
    pub(super) pending_emby_session_select:
        Option<crate::emby_session::connect::PendingEmbySessionSelect>,
    /// The Cast source resolve in flight for the output's next load (task
    /// 4.2). Its outcome re-enters through `CastOwnerEvent::Resolved` and is
    /// matched against it by slot and transition generation.
    pub(super) pending_cast_resolve: Option<crate::cast::PendingCastResolve>,
    /// The Owner's shuffle randomness (queue-content-shuffle design D1): the
    /// Shuffle draws its permutation from the Owner's own rng, so a test seeds
    /// this field and drives the dispatch path deterministically.
    pub(super) rng: rand::rngs::SmallRng,
    /// The Named queues that rest while another queue is current
    /// (gui-named-queues design D1). The current queue's slots, source,
    /// lineage, and run stay in `core`; this store holds the other queues.
    pub(super) named_queues: NamedQueueStore,
    /// The Service credentials the packaged owner takes from its queue
    /// (design D3 of `mbvd-queue-credentials`): at most one for each Service
    /// kind, in memory only. Always empty on `DaemonRole::Local`, which reads
    /// Service credentials from its own storage.
    pub(super) queue_credentials: crate::QueueCredentials,
    /// The Service runtime installs and drops a queue edit leaves for the event
    /// loop (design D3 step 5). The loop owns the runtimes, so the edit records
    /// the kinds it changed instead of touching them.
    pub(super) service_runtimes: crate::ServiceRuntimes,
    /// The start of the queue a replacement just installed, waiting for the
    /// Service runtimes its credentials staged (design D3 step 5 of
    /// `mbvd-queue-credentials`). The ctrl handler records it, and the event
    /// loop runs it once those runtimes are installed, so the first play after
    /// a credential arrives uses that credential.
    pub(super) pending_replace_start: Option<PendingReplaceStart>,
    /// The hand-off the live run was submitted with and has not applied yet
    /// (change `toggle-video-in-window`, review finding 1): a switch before the
    /// run initializes its tracks carries this record's overrides, pause, and
    /// position instead of the submission's seeded status.
    pub(super) pending_window_handoff: Option<crate::output::handoff::PendingWindowHandoff>,
}

impl Default for DaemonPlayerOwner {
    fn default() -> Self {
        Self {
            core: PlayerOwnerState::default(),
            intents: PlaybackIntentState::default(),
            queued_transition_origin: None,
            output: crate::output::PlaybackOutput::default(),
            pending_cast_connect: None,
            pending_emby_session_select: None,
            pending_cast_resolve: None,
            rng: rand::rngs::SmallRng::from_rng(&mut rand::rng()),
            named_queues: NamedQueueStore::first_start(),
            queue_credentials: crate::QueueCredentials::default(),
            service_runtimes: crate::ServiceRuntimes::default(),
            pending_replace_start: None,
            pending_window_handoff: None,
        }
    }
}

/// The daemon's owner-side playback authority: everything the paths that
/// read or mutate the Bound queue, playback transitions, or the ctrl client
/// registry (`dispatch_slot_jump`, `play_resolved_items`, the packaged
/// service reconciles) take whole instead of repeating the same fields as a
/// positional argument list. Many of the fields share types (`&mut` into
/// owner state), so two of them could silently swap positionally. Built per
/// call: handlers and the event loop hold disjoint borrows into `owner`, so
/// a longer-lived context cannot coexist with them.
pub(super) struct DaemonOwnerContext<'a> {
    pub(super) player: &'a Player,
    pub(super) client: &'a Arc<Mutex<EmbyClient>>,
    pub(super) owner: &'a mut DaemonPlayerOwner,
    pub(super) shared_queue: &'a SharedQueueState,
    pub(super) ctrl_clients: &'a ClientRegistry,
    /// The loop's merged-event sender, so a Cast dispatch can spawn its
    /// source resolve whose outcome re-enters as `DaemonEvent::Cast`
    /// (cast-owner-output design D4).
    pub(super) merged_tx: &'a mpsc::Sender<DaemonEvent>,
    /// The Audiobookshelf owner runtime, when connected: a Cast resolve for
    /// an episode needs its setup to open the playback session (design D6).
    pub(super) audiobookshelf: Option<&'a AudiobookshelfOwnerContext>,
    /// The Subsonic owner runtime, when connected: a Cast resolve for a track
    /// needs its setup and its carried auth to build the stream URL
    /// (add-subsonic-service design D11).
    pub(super) subsonic: Option<&'a SubsonicOwnerContext>,
}

/// Route one slot-jump transition through the owner's one-in-flight dispatch
/// gate (design D4): dispatch it now, or hold it behind the in-flight one and
/// report `Superseded` for whatever queued transition it displaced.
#[derive(Clone, Copy)]
pub(super) enum JumpOrigin {
    Ctrl(CtrlClientId),
    Transport,
}

/// Snapshot of the daemon's canonical queue used to seed newly-connecting
/// ctrl-socket clients.  The queue itself is the single source of truth;
/// `UnifiedQueueState` is derived from it at the broadcast boundary.
#[derive(Clone, Debug)]
pub(crate) struct SharedQueueState {
    pub(super) queue: Arc<Mutex<PlaybackQueue>>,
    pub(super) source: Arc<Mutex<mbv_queue::QueueSource>>,
    pub(super) lineage: Arc<Mutex<mbv_queue::QueueLineage>>,
    pub(super) observed_active_slot: Arc<Mutex<Option<QueueSlotId>>>,
    /// Mirror of the owner's active playback output, read by the ctrl accept
    /// path to seed newly-connecting Clients that negotiated
    /// `playback-output` (cast-owner-output design D3). The owner stays the
    /// authority. `cast/connect.rs` `broadcast_output_change` is the single
    /// write site: any new output transition must update it there.
    pub(super) playback_output: Arc<Mutex<mbv_ctrl::OutputState>>,
    /// The current queue's start slot (gui-named-queues design D4): the slot a
    /// Play of the queue starts, stored with no position. It sits beside the
    /// observed active slot because the run observations are what move it.
    /// [`SharedQueueState::note_start_slot`] is its single write site.
    pub(super) start_slot: Arc<Mutex<Option<QueueSlotId>>>,
    /// The Named-queue list as last published, read by the ctrl accept path to
    /// seed a newly-connecting Client that negotiated `named-queues`
    /// (gui-named-queues design D3: the list is sent on attach). The accept
    /// thread cannot reach the Owner's store, so the owner thread deposits the
    /// list here at startup and at every list change
    /// ([`SharedQueueState::note_named_queue_list`]). `None` on a packaged
    /// Owner, which holds one queue and publishes no list.
    pub(super) named_queue_list: Arc<Mutex<Option<NamedQueueListSeed>>>,
}

/// The Named-queue list a newly-attaching Client is seeded with
/// (gui-named-queues design D3, "sent on attach"): the queues in queue order
/// and the current queue.
#[derive(Clone, Debug)]
pub(crate) struct NamedQueueListSeed {
    pub(crate) queues: Vec<mbv_ctrl::NamedQueueEntry>,
    pub(crate) current: mbv_queue::NamedQueueId,
}

impl NamedQueueListSeed {
    /// The list the store and the current queue's length make (design D3):
    /// every Named queue in creation order, which is identity order because
    /// identities are minted in it, with the current queue named.
    #[must_use]
    pub(crate) fn new(store: &NamedQueueStore, current_len: usize) -> Self {
        let mut queues = vec![mbv_ctrl::NamedQueueEntry {
            id: store.current,
            name: store.current_name.clone(),
            len: current_len,
        }];
        for resting in &store.resting {
            queues.push(mbv_ctrl::NamedQueueEntry {
                id: resting.id,
                name: resting.name.clone(),
                len: resting.queue.len(),
            });
        }
        queues.sort_by_key(|entry| entry.id);
        Self {
            queues,
            current: store.current,
        }
    }

    /// The `NamedQueueList` event this seed carries (design D3).
    #[must_use]
    pub(crate) fn event(&self) -> mbv_ctrl::CtrlEvent {
        mbv_ctrl::CtrlEvent::NamedQueueList {
            queues: self.queues.clone(),
            current: self.current,
        }
    }
}

impl SharedQueueState {
    pub(crate) fn publish_observed(&self, owner: &mbv_player::PlayerOwnerState) {
        *self.observed_active_slot.lock().unwrap() = owner.observed_active_slot();
    }

    /// The current queue's start slot as last observed (gui-named-queues design
    /// D4). `None` when the queue has none, so a Play starts its first slot.
    pub(crate) fn start_slot(&self) -> Option<QueueSlotId> {
        *self.start_slot.lock().unwrap()
    }

    /// The one write site for the current queue's start slot (gui-named-queues
    /// design D4): every run or queue-edit observation that moves it comes
    /// through here, and `mbv_queue::start_slot_after` owns the rule. `queue`
    /// is the queue as it stands after `observation`.
    pub(crate) fn note_start_slot(&self, queue: &PlaybackQueue, observation: StartSlotObservation) {
        let mut start_slot = self.start_slot.lock().unwrap();
        *start_slot = mbv_queue::start_slot_after(queue, *start_slot, observation);
    }

    /// The Named-queue list as last published (gui-named-queues design D3), or
    /// `None` before the Owner has published one.
    pub(crate) fn named_queue_list(&self) -> Option<NamedQueueListSeed> {
        self.named_queue_list.lock().unwrap().clone()
    }

    /// The one write site for the Named-queue list a newly-attaching Client is
    /// seeded with (gui-named-queues design D3): the Owner deposits the list it
    /// is about to broadcast, so the accept thread's seed is never older than
    /// the last broadcast.
    pub(crate) fn note_named_queue_list(&self, seed: NamedQueueListSeed) {
        *self.named_queue_list.lock().unwrap() = Some(seed);
    }
}

/// Which GUI window the window launch machine starts (tray-pin-swap design
/// D5, as amended: the TUI Pin swap is removed). The launch machine starts
/// only GUI windows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LaunchFlavor {
    /// Start a GUI Client window, with no effect on any attached Client.
    Open,
    /// Start a GUI Client window born pinned (`mbv --pin`), with no effect on any
    /// attached Client (add-gui-pin-window design D13).
    Pinned,
}

/// Resolves the command that starts the GUI window (design D5). `Err` carries
/// the user-facing reason: the daemon notifies with it and the launch stays
/// idle.
pub(crate) type OpenCommandHook =
    Box<dyn Fn(LaunchFlavor) -> Result<std::process::Command, String> + Send>;
/// Desktop-notification hook for launch failures (design D5).
pub(crate) type NotifyHook = Box<dyn Fn(&str) + Send>;

#[derive(Clone, Debug)]
pub struct DaemonPlayerHandle {
    pub status: Arc<Mutex<mbv_ctrl::player::PlayerStatus>>,
    pub transport_tx: mpsc::Sender<mbv_ctrl::TransportCommand>,
    /// Which local Clients are attached — shared with the ctrl registry,
    /// which refreshes it on connect and disconnect (design D1). The Tray
    /// reads it to label its Pin swap item.
    pub attached_clients: Arc<mbv_ctrl::AttachedClientsCell>,
    /// The saved play-here setting — written by the daemon when a setup is
    /// applied or the Tray's own toggle lands. The Tray reads it to label
    /// its Connect and Disconnect Snapclient item.
    pub snapclient_tray: Arc<mbv_ctrl::SnapclientTrayCell>,
}

type OnPlayerReady = Box<dyn FnOnce(DaemonPlayerHandle)>;
pub(crate) type OnTrayReady = Box<dyn FnMut(mpsc::SyncSender<()>) -> Option<Box<dyn Send>>>;

pub struct DaemonRuntimeHooks {
    pub on_player_ready: OnPlayerReady,
    pub on_tray_ready: OnTrayReady,
    pub open_command: OpenCommandHook,
    pub notify: NotifyHook,
}

/// The remote-output hooks only the Local process can supply. They ride on
/// the Local run entry point, not on [`DaemonRuntimeHooks`], so the packaged
/// entry's signature cannot name a Cast connector or an Emby Session output:
/// a packaged owner has no way to express a remote output, and local
/// playback stays its only output by construction.
pub struct LocalOutputHooks {
    /// Cast connector for the runtime (cast-owner-output design D2): the
    /// Local daemon is the only Cast-output host and always supplies one.
    /// A receiver that cannot be reached is learned at selection time.
    pub cast_connector: crate::cast::CastConnector,
    /// Whether this runtime can host an Emby Session output
    /// (emby-session-owner-output design D2): the Local daemon sets it.
    /// It gates the `emby-session-output` capability in the Hello and the
    /// Emby Session arms of the output selection.
    pub emby_session_output: bool,
}

impl std::fmt::Debug for LocalOutputHooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The connector is a boxed callback with no Debug form; presence is
        // always `Some` on the Local entry (design D2).
        f.debug_struct("LocalOutputHooks")
            .field("cast_connector", &"<callback>")
            .field("emby_session_output", &self.emby_session_output)
            .finish()
    }
}

impl std::fmt::Debug for DaemonRuntimeHooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // One-shot callbacks have no Debug form; presence is structural.
        f.debug_struct("DaemonRuntimeHooks")
            .field("on_player_ready", &"<callback>")
            .field("on_tray_ready", &"<callback>")
            .field("open_command", &"<callback>")
            .field("notify", &"<callback>")
            .finish()
    }
}

/// Submit a whole canonical queue to the Player for the queue-replace paths.
/// Whether the Controller reuses the live run or cold-starts a new one is its
/// decision (`submit_queue_slots` spawns one when no reusable run exists). The
/// one shared form of the submission `handle_queue_replace`, owner
/// reconciliation, and the cold-start slot jump all use. `initial_volume` is
/// the perceptual volume a freshly spawned run starts at: every path but the
/// playback-host hand-off starts at `100` and applies mute parity separately
/// via `SetMute`, while `handoff_overrides` carries the outgoing run's track
/// selection, mute, and volume across such a hand-off (change
/// `toggle-video-in-window`, design D3) and forces the cold start the new host
/// needs.
pub(crate) fn submit_queue_slots_for_replace(
    player: &Player,
    slots: Vec<ExecSlot>,
    start_idx: usize,
    start_position_secs: Option<f64>,
    handoff_overrides: Option<HandoffOverrides>,
    initial_volume: u8,
    client: &Arc<Mutex<EmbyClient>>,
) -> bool {
    let all_audio = all_audio(slots.iter().map(|slot| &slot.item));
    let client = Arc::new(client.lock().unwrap().clone());
    let headless = player.headless_for(&client, all_audio);
    player.submit_queue_slots_with_handoff(
        slots,
        start_idx,
        start_position_secs,
        Some(client),
        headless,
        initial_volume,
        handoff_overrides,
    )
}

pub(super) fn broadcast(clients: &ClientRegistry, event: &CtrlEvent) {
    let Some(json) = serialize_ctrl_event(event) else {
        return;
    };
    clients.lock().unwrap().broadcast_to_all(&json);
}

/// Fans out redacted Audiobookshelf progress to peers that negotiated
/// `abs-progress`. Called from the daemon event loop after the acknowledged
/// update has been applied to the canonical Bound queue.
pub(super) fn broadcast_audiobookshelf_progress(
    clients: &ClientRegistry,
    event: AudiobookshelfProgressEvent,
) {
    let Some(json) = serialize_ctrl_event(&CtrlEvent::AudiobookshelfProgress(event)) else {
        return;
    };
    clients.lock().unwrap().broadcast_progress_gated(&json);
}

/// Fans out redacted Audiobookshelf book progress to peers that negotiated
/// `abs-book-progress`.
pub(super) fn broadcast_audiobookshelf_book_progress(
    clients: &ClientRegistry,
    event: AudiobookshelfBookProgressEvent,
) {
    let Some(json) = serialize_ctrl_event(&CtrlEvent::AudiobookshelfBookProgress(event)) else {
        return;
    };
    clients.lock().unwrap().broadcast_book_progress_gated(&json);
}

/// A reason a ctrl-socket command is not acted on, computed server-side.
/// Currently the only case is audio-only mode rejecting a non-audio play
/// request; kept as a small pure function so it's testable without a live
/// `Player`/`EmbyClient`. Returns the bare reason (not a `CtrlEvent`) so the
/// same string can be reused for both the server-side log line and the wire
/// event the caller sends — one message, not two that can drift apart.
pub(super) fn audio_only_rejection<'a>(
    audio_only: bool,
    fetched: impl IntoIterator<Item = &'a QueueItem>,
) -> Option<String> {
    (audio_only && !all_audio(fetched))
        .then(|| "Daemon is running in audio-only mode; can't play video items".to_string())
}
