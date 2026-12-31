use serde::{Deserialize, Serialize};

use crate::output::OutputState;
use crate::output_devices::OutputDevicesState;
use crate::player::{PlayerEvent, PlayerStatus};
use crate::{CtrlHello, PlaybackGeneration, PlaybackRequestId, QueueOpId, UnifiedQueueStateData};
use mbv_queue::{NamedQueueId, ServiceKind};

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub enum CtrlEvent {
    Hello(CtrlHello),
    Player(PlayerEvent),
    StatusOnly(PlayerStatus),
    #[serde(rename = "Disconnected")]
    Disconnected {
        reason: DisconnectReason,
    },
    /// A command the daemon received over the ctrl socket was not acted on;
    /// the payload is a human-readable, server-computed reason. Generic by
    /// design so future rejection reasons (not just audio-only mode) can
    /// reuse it — see #90.
    CommandRejected(String),
    PlaybackIntent(PlaybackIntentEvent),
    /// Observed pipe-startup progress for a direct daemon client. The daemon
    /// owns this status; it never represents downstream audibility.
    PipePlaybackStatus(PipePlaybackStatus),
    /// The daemon accepted a coordinated shutdown request after durably
    /// persisting its authoritative queue.
    ShutdownAccepted,
    /// The daemon rejected a coordinated shutdown request. The reason
    /// indicates why (e.g. TCP transport, persistence failure).
    ShutdownRejected {
        reason: String,
    },
    ServiceSetupApplied {
        kind: ServiceKind,
        revision: u64,
    },
    ServiceSetupRejected {
        kind: ServiceKind,
        revision: u64,
        reason: ServiceSetupRejection,
    },
    /// The Stay-alive owner reread the committed Snapclient setup. Requires
    /// the `snapclient-host` capability; additive — no protocol-version bump.
    #[serde(rename = "SnapclientSetupApplied")]
    SnapclientSetupApplied {
        revision: u64,
    },
    /// The Stay-alive owner refused or failed the Snapclient setup reread.
    #[serde(rename = "SnapclientSetupRejected")]
    SnapclientSetupRejected {
        revision: u64,
        reason: SnapclientSetupRejection,
    },

    // ── Filesystem share answers (require `filesystem-share`) ──────────
    /// The Owner shared every track of `CtrlCmd::ShareFilesystemTracks`, in
    /// request order. Each `FilesystemShare` carries the URL a peer fetches the
    /// track from, and its `Debug` form redacts the token, so no log line
    /// carries one (design D7, D8).
    #[serde(rename = "FilesystemTracksShared")]
    FilesystemTracksShared {
        op: u64,
        shares: Vec<mbv_queue::FilesystemShare>,
    },
    /// The Owner refused one track of the share request, so it kept no token of
    /// any track of it (design D8): the answer names the track and the rule it
    /// breaks. Sent instead of `FilesystemTracksShared`.
    #[serde(rename = "FilesystemShareRejected")]
    FilesystemShareRejected {
        op: u64,
        library: String,
        path: String,
        reason: FilesystemShareRejection,
    },

    /// The Owner accepted an Owner action (`CtrlCmd::RunOwnerAction`).
    #[serde(rename = "OwnerActionAccepted")]
    OwnerActionAccepted,
    /// The Owner refused an Owner action; the payload is a human-readable,
    /// Owner-computed reason.
    #[serde(rename = "OwnerActionRefused")]
    OwnerActionRefused {
        reason: String,
    },

    // ── Unified queue events (require `unified-queue` capability) ───────
    /// Full item-generic queue state.  Sent on initial connection and
    /// after every queue mutation.
    UnifiedQueueState(UnifiedQueueStateData),
    /// Result of one correlated owner queue operation.
    QueueOpResult {
        op: QueueOpId,
        outcome: QueueOpOutcome,
    },

    /// Redacted, provider-qualified Audiobookshelf progress. Sent only to
    /// peers advertising `abs-progress`. See `AudiobookshelfProgressEvent`
    /// for the field-level redaction contract this event upholds.
    AudiobookshelfProgress(AudiobookshelfProgressEvent),

    /// Redacted, provider-qualified Audiobookshelf book progress. Sent only to
    /// peers advertising `abs-book-progress`. Keyed by `library_item_id` only,
    /// so it can never be matched against an episode-shaped event.
    AudiobookshelfBookProgress(AudiobookshelfBookProgressEvent),

    /// The Owner's active playback output, sent on cold seed and on every
    /// change to peers advertising `playback-output` (cast-owner-output
    /// design D3). Slot, position, and pause state stay on
    /// `UnifiedQueueState` and `StatusOnly`.
    PlaybackOutput(OutputState),

    /// The Owner asks a Client whose window reported `pinned` to toggle it:
    /// hide it when shown, show it when hidden. Sent only to peers that
    /// advertised `pinned-window` and reported pinned. Additive — no
    /// protocol-version bump.
    #[serde(rename = "TogglePinnedWindow")]
    TogglePinnedWindow,

    /// The Owner asks a Client whose window reported `pinned-window` to pin
    /// (`pinned: true`) or unpin (`pinned: false`) its window: the same re-dock
    /// a header Pin or Unpin press makes. The Tray's Pin and Unpin send it
    /// (add-gui-pin-window D13). A request the window already satisfies does
    /// nothing. Sent only to peers that advertised `pinned-window`. Additive —
    /// no protocol-version bump.
    #[serde(rename = "SetPinnedWindow")]
    SetPinnedWindow {
        pinned: bool,
    },

    // ── Window video route events (require `window-video-route`) ────────
    /// The Owner asks the Client whose route offer it holds to host a new mpv
    /// core for `run`: `socket_path` is the IPC socket the core listens on and
    /// `options` the mpv options for the run. Sent only to that Client, and
    /// only when it advertised `window-video-route`. Additive — no
    /// protocol-version bump.
    #[serde(rename = "window_video_core_request")]
    WindowVideoCoreRequest {
        run: u64,
        socket_path: String,
        options: Vec<String>,
    },
    /// The Owner withdrew its core request for `run` before the Client answered
    /// it: no run will connect the core the window is making, so the window ends
    /// it instead of holding a core and a render thread with no owner. Sent only
    /// to the route holder, which is the Client the request went to (change
    /// `toggle-video-in-window`, review finding 4). Additive — no
    /// protocol-version bump.
    #[serde(rename = "window_video_core_stop")]
    WindowVideoCoreStop {
        run: u64,
    },

    // ── Single GUI window events (require `single-gui-window`) ──────────
    /// The Owner brought a GUI window forward for a launch's
    /// `CtrlCmd::FocusGuiWindow`, so the launch exits 0 and opens no window.
    /// Sent to the launch's `owner-action` connection. Additive — no
    /// protocol-version bump.
    #[serde(rename = "gui_window_focused")]
    GuiWindowFocused,
    /// No GUI window is attached to the Owner, so a launch's
    /// `CtrlCmd::FocusGuiWindow` has nothing to bring forward and the launch
    /// opens its own window. Sent to the launch's `owner-action` connection.
    /// Additive — no protocol-version bump.
    #[serde(rename = "no_gui_window")]
    NoGuiWindow,
    /// The Owner asks the attached GUI window to come forward: the window a
    /// second GUI window's hello asked to bring forward, or the one an
    /// `OwnerAction::Open` aims at. `activation_token` is the launch's
    /// XDG activation token, and `None` asks the compositor for attention
    /// instead. Sent only to a peer that advertised `single-gui-window`.
    /// Additive — no protocol-version bump.
    #[serde(rename = "focus_window")]
    FocusWindow {
        #[serde(default)]
        activation_token: Option<String>,
    },

    // ── Named queue events (require `named-queues`) ─────────────────────
    /// The local Owner's Named queues in queue order and the current queue.
    /// Sent when a Client attaches and after every create, rename, close,
    /// and swap (design D3 of `gui-named-queues`).
    #[serde(rename = "NamedQueueList")]
    NamedQueueList {
        queues: Vec<NamedQueueEntry>,
        /// The current queue: the one that holds the playhead.
        current: NamedQueueId,
    },
    /// One resting Named queue, sent only to the connections whose
    /// `CtrlCmd::NamedQueueShow` named it, on show and after each change of
    /// that queue (design D3 of `gui-named-queues`).
    #[serde(rename = "NamedQueueSnapshot")]
    NamedQueueSnapshot {
        queue: NamedQueueId,
        data: UnifiedQueueStateData,
    },

    // ── Output device events (require `output-devices`) ─────────────────
    /// The Owner's output-device state. Sent to each peer that advertised
    /// `output-devices`: once after the handshake, and again after each
    /// change (design D6). Additive — no protocol-version bump.
    #[serde(rename = "OutputDevices")]
    OutputDevices(OutputDevicesState),
}

/// The Named-queue traffic a Client that negotiated `named-queues` receives,
/// forwarded by `RemotePlayer` as one `PlayerEvent` (gui-named-queues design
/// D3, D7): the Owner's queue list, or one resting queue's snapshot. The Client
/// core adopts both, so the ctrl read loop keeps neither.
#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub enum NamedQueueEvent {
    /// The local Owner's Named queues, in queue order, with the current queue.
    List {
        queues: Vec<NamedQueueEntry>,
        /// The current queue: the one that holds the playhead.
        current: NamedQueueId,
    },
    /// One resting Named queue the Client shows: its slots, source, lineage,
    /// and start slot, with no playhead and a default status. The snapshot
    /// names its queue, so it is never mistaken for the current queue's state.
    Snapshot {
        queue: NamedQueueId,
        data: Box<UnifiedQueueStateData>,
    },
}

/// One Named queue as the queue list reports it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct NamedQueueEntry {
    pub id: NamedQueueId,
    pub name: String,
    /// The number of slots the queue holds.
    pub len: usize,
}

/// Redacted, provider-qualified Audiobookshelf progress: identity,
/// acknowledged position/completion, and setup generation only. Excludes
/// API key, Authorization header, resolved source URL, and playback
/// `sessionId` — those never cross the ctrl wire.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct AudiobookshelfProgressEvent {
    pub library_item_id: String,
    pub episode_id: String,
    /// Acknowledged playback position in ticks.
    pub position_ticks: i64,
    /// Mirrors Audiobookshelf `is_finished` completion state.
    pub is_finished: bool,
    /// Setup generation the acknowledged progress was produced under;
    /// receivers discard progress from a stale generation.
    pub setup_generation: u64,
}

/// Book-shaped counterpart to `AudiobookshelfProgressEvent`: identity,
/// acknowledged position/completion, and setup generation only, keyed by
/// `library_item_id` with no `episode_id`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct AudiobookshelfBookProgressEvent {
    pub library_item_id: String,
    /// Acknowledged playback position in ticks.
    pub position_ticks: i64,
    /// Mirrors Audiobookshelf `is_finished` completion state.
    pub is_finished: bool,
    /// Setup generation the acknowledged progress was produced under;
    /// receivers discard progress from a stale generation.
    pub setup_generation: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub enum QueueOpOutcome {
    Applied(Box<UnifiedQueueStateData>),
    Rejected(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum ServiceSetupRejection {
    UnsupportedService,
    RevisionMismatch,
    StorageUnavailable,
    TransitionRejected,
}

/// Why the owner refused or failed a Snapclient setup reread. Every wire tag
/// is pinned with `serde(rename)` so a Rust-side rename cannot move the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum SnapclientSetupRejection {
    /// The carried revision is not the committed setup's revision.
    #[serde(rename = "RevisionMismatch")]
    RevisionMismatch,
    /// The `snapclient` program is not installed on the owner host.
    #[serde(rename = "ProgramMissing")]
    ProgramMissing,
    /// The owner does not host a Snapclient output.
    #[serde(rename = "Unsupported")]
    Unsupported,
    /// The committed Snapcast setup cannot be read: the config file exists
    /// but its read or parse failed, so the reread cannot run and the hosted
    /// Snapclient keeps its current setting.
    #[serde(rename = "StorageUnavailable")]
    StorageUnavailable,
}

/// Why the Owner refused a Filesystem track of a share request (design D8).
/// Every wire tag is pinned with `serde(rename)` so a Rust-side rename cannot
/// move the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum FilesystemShareRejection {
    /// The Filesystem Service is disabled on the Owner.
    #[serde(rename = "ServiceDisabled")]
    ServiceDisabled,
    /// The track's library is not one of the Owner's current folders.
    #[serde(rename = "LibraryNotAdded")]
    LibraryNotAdded,
    /// The track's path resolves outside its library folder, or to no file.
    #[serde(rename = "OutsideLibrary")]
    OutsideLibrary,
    /// The track is not a regular file that the Owner reads as audio.
    #[serde(rename = "NotAudioFile")]
    NotAudioFile,
    /// The track cannot be opened for reading.
    #[serde(rename = "Unreadable")]
    Unreadable,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PipePlaybackStatus {
    pub request_id: PlaybackRequestId,
    pub generation: PlaybackGeneration,
    pub phase: PipePlaybackPhase,
    /// Approximate time until the configured local estimate expires. Only
    /// present for `OutputBuffering`; it is not an observed downstream value.
    pub estimated_remaining_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum PipePlaybackPhase {
    Resolving,
    PlayerOpening,
    /// mbv observed mpv's `PlaybackRestart` event for this generation.
    OutputStarted,
    OutputBuffering,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PlaybackIntentEvent {
    pub request_id: PlaybackRequestId,
    pub generation: PlaybackGeneration,
    pub outcome: PlaybackIntentOutcome,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum PlaybackIntentOutcome {
    Accepted,
    Applied,
    Coalesced {
        canonical_request_id: PlaybackRequestId,
    },
    Superseded,
    Rejected {
        reason: PlaybackIntentRejection,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum PlaybackIntentRejection {
    EmptyTarget,
    InvalidTarget,
    ResolutionFailed,
    AudioOnly,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum DisconnectReason {
    #[serde(rename = "TakenOverByEmbyRemote")]
    TakenOverByEmbyRemote,
    /// The daemon is shutting down deliberately (`mbv -q`, tray Quit).
    /// Unlike `TakenOverByEmbyRemote`, this reason means the connection is
    /// about to close, and it is not an Emby-authority notification.
    #[serde(rename = "DaemonShutdown")]
    DaemonShutdown,
    #[serde(rename = "ExclusiveOwner")]
    ExclusiveOwner { pid: u32 },
    #[serde(rename = "OwnerShuttingDown")]
    OwnerShuttingDown,
    /// A GUI window is already attached to the Owner, so it refuses this
    /// second GUI window (design D16). The Owner brings the attached window
    /// forward, and this window closes with no error and no notification.
    #[serde(rename = "GuiWindowAlreadyOpen")]
    GuiWindowAlreadyOpen,
}
