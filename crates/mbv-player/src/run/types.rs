use super::{
    ActiveItemLifecycle, Arc, Duration, ExecutionSequence, Instant, IntroState, ItemId,
    ItemLifecycleState, MpvRunConfig, Mutex, NextUp, PlayerEvent, PlayerStatus, PreparedSource,
    QueueSlotId, RunLifecycle, SessionReporter, StartupPause, SubtitlePrefs, mpsc,
};
use crate::ServiceContexts;
use std::sync::atomic::AtomicBool;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) enum PlaybackOrigin {
    Standalone,
    Queue,
}

/// The track selection and mute state an outgoing run hands to the run that
/// replaces it on the other playback host (change `toggle-video-in-window`,
/// design D3).
///
/// The Owner captures it from the outgoing run's status, stops that run, and
/// submits the same slot on the new host with these overrides: `init_volume`
/// applies `muted`, and the new run's first file load applies the track ids in
/// place of `auto_select_tracks`. It is one-shot, so a later slot in the queue
/// still selects its tracks the normal way.
#[derive(Clone, Copy, Debug)]
pub struct HandoffOverrides {
    /// The outgoing run's audio track id; `None` when it played no audio, and
    /// never `Some(0)`.
    pub audio_id: Option<i64>,
    /// The outgoing run's subtitle track id; `Some(0)` is subtitles
    /// explicitly off.
    pub sub_id: Option<i64>,
    /// Whether the outgoing run was muted.
    pub muted: bool,
}

impl HandoffOverrides {
    /// Whether the hand-off names any track at all. A switch that could not
    /// read the outgoing run's selection carries none (the run had not reported
    /// yet and no earlier hand-off recorded one), and the run that replaces it
    /// then selects its tracks the normal way instead of keeping a selection
    /// nobody made.
    #[must_use]
    pub fn names_tracks(&self) -> bool {
        self.audio_id.is_some() || self.sub_id.is_some()
    }
}

/// Arguments shared by the `PlaybackRun` constructors: everything except the
/// queue itself (`Vec<ExecSlot>` vs `ExecutionSequence`) and the subtitle
/// URLs only `init_from_queue` takes. One struct so same-type neighbours
/// (`server_url`/`token`, the `Arc<Mutex<..>>` quartet) can't be swapped
/// silently at a call site.
pub(crate) struct RunInit {
    pub(crate) start_idx: usize,
    pub(crate) origin: PlaybackOrigin,
    pub(crate) reporter: SessionReporter,
    pub(crate) config: MpvRunConfig,
    pub(crate) startup_pause_for_pipe: bool,
    pub(crate) status: Arc<Mutex<PlayerStatus>>,
    pub(crate) event_tx: mpsc::Sender<PlayerEvent>,
    pub(crate) subtitle_prefs: Arc<Mutex<SubtitlePrefs>>,
    pub(crate) shutdown_report_timeout: Arc<Mutex<Option<Duration>>>,
    pub(crate) server_url: String,
    pub(crate) token: String,
    pub(crate) contexts: ServiceContexts,
    pub(crate) prepared_source: Option<PreparedSource>,
    /// The outgoing run's track selection and mute state, when this run
    /// replaces one on the other playback host (change
    /// `toggle-video-in-window`, design D3).
    pub(crate) handoff_overrides: Option<HandoffOverrides>,
    /// The Controller's observation flag for this run (review finding 1): the
    /// run sets it when it initializes its track selection, so the Owner can
    /// tell a run's own report from the submission's seed.
    pub(crate) run_observed: Arc<AtomicBool>,
}

/// An in-flight forced `JumpTo`: the target slot, the request
/// identity announced when it settles, and the resume ticks to seek to on the
/// target's restart. It is the `Pending` payload of `JumpArm` (the lifecycle
/// module names the waiting states).
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) struct ForcedJump {
    pub(crate) slot_id: QueueSlotId,
    pub(crate) transition: Option<crate::transition::Transition>,
    pub(crate) resume_ticks: Option<i64>,
    pub(crate) from_idle: bool,
}

/// What a run end has to report: the outcome math for one slot,
/// built by a call site and handed to the single exit `end_run`.
#[derive(Debug)]
pub(crate) struct StopOutcome {
    pub(crate) slot_id: Option<QueueSlotId>,
    pub(crate) position_ticks: i64,
    pub(crate) played: bool,
    pub(crate) consume: bool,
    pub(crate) error: Option<String>,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "runtime flags represent independent playback state, not alternatives (design analysis, issue #804)"
)]
pub(crate) struct PlaybackRun {
    pub(crate) origin: PlaybackOrigin,
    pub(crate) run_identity: mbv_ctrl::PlaybackGeneration,
    pub(crate) config: MpvRunConfig,
    pub(crate) reporter: SessionReporter,
    /// Correlation span for the active slot (`slot`, `item`, `play_session`,
    /// design D5). Rebuilt on every slot change; the run loop enters it each
    /// tick, and the Emby session id is recorded when it is assigned.
    pub(crate) playback_span: tracing::Span,
    pub(crate) event_tx: mpsc::Sender<PlayerEvent>,
    pub(crate) status: Arc<Mutex<PlayerStatus>>,
    pub(crate) subtitle_prefs: Arc<Mutex<SubtitlePrefs>>,
    pub(crate) server_url: String,
    pub(crate) token: String,
    pub(crate) queue: ExecutionSequence,
    pub(crate) contexts: ServiceContexts,
    pub(crate) active_lifecycle: ActiveItemLifecycle,
    /// Run-lifecycle facts: the "has playback begun" boundary,
    /// which projection feeds mpv, and the forced-jump arm. See the
    /// `lifecycle` module.
    pub(crate) run_lifecycle: RunLifecycle,
    pub(crate) prepared_source: Option<PreparedSource>,
    /// The one-shot handoff overrides this run still has to apply to its first
    /// file load (change `toggle-video-in-window`, design D3): taken there, so
    /// it is `None` for every later slot.
    pub(crate) handoff_overrides: Option<HandoffOverrides>,
    /// This run's observation flag (review finding 1): set when the run
    /// initializes its track selection, so the Controller can tell the run's own
    /// report from the submission's seed.
    pub(crate) run_observed: Arc<AtomicBool>,
    pub(crate) ext_sub_urls: Vec<String>,
    // loop state
    pub(crate) current_idx: usize,
    /// Slot identity captured at the moment a stop/quit is first observed, so a
    /// `QueueMove`/`QueueRemove` applied before the deferred `Stopped` emit
    /// (shutdown / quit-timeout paths) cannot change which occurrence the event
    /// names (design D2). `None` once taken or when no stop is pending.
    pub(crate) stop_slot: Option<QueueSlotId>,
    /// Runtime captured with `stop_slot`, so deferred quit/shutdown decisions
    /// use the completed occurrence rather than a later status update.
    pub(crate) stop_runtime: Option<i64>,
    pub(crate) quit_at: Option<Instant>,
    pub(crate) last_seek_at: Option<Instant>,
    pub(crate) last_valid_pos: i64,
    pub(crate) tracks_initialized: bool,
    pub(crate) item_lifecycle: ItemLifecycleState,
    pub(crate) pending_initial_playlist_layout: bool,
    /// The `playlist-count` the run's own append is heading toward, set after
    /// every `loadfile append-play` of one append succeeded. mpv reports each
    /// load as its own count change on later run loop iterations, while the
    /// queue copy already holds the final length; those intermediate counts
    /// are the run's own surgery, not external drift (invariant 35). The first
    /// observed count at or past the target clears it.
    pub(crate) pending_append_count: Option<usize>,
    pub(crate) mark_played_id: Option<ItemId>,
    pub(crate) osd_title: String,
    pub(crate) last_mouse_osd: Option<Instant>,
    pub(crate) series_id: ItemId,
    pub(crate) season: i64,
    pub(crate) episode: i64,
    pub(crate) next_up: NextUp,
    pub(crate) queue_next_up: NextUp,
    pub(crate) next_up_jump: bool,
    pub(crate) stopped_near_end: bool,
    pub(crate) shutdown_report_timeout: Arc<Mutex<Option<Duration>>>,
    pub(crate) startup_pause: StartupPause,
    // intro
    pub(crate) intro_start: i64,
    pub(crate) intro_end: i64,
    pub(crate) intro_state: IntroState,
}
