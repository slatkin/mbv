use serde::{Deserialize, Serialize};

use crate::output::OutputSelection;
use crate::owner_action::OwnerAction;
use crate::player::PlayerCommand;
use crate::{
    CtrlHello, PlaybackGeneration, PlaybackRequestId, ProgressUpdate, QueueCredential, QueueOpId,
    UnifiedQueueSlot,
};
use mbv_queue::QueueItem;
use mbv_queue::{NamedQueueId, QueueLineage, QueueSource, ServiceKind};

// ── CtrlCmd ──────────────────────────────────────────────────────────────

/// One run of a slot-run move: the slots that move, and the slot they land
/// before (`None` moves them to the tail). The Owner applies a run as one
/// edit, so its slots stay contiguous in their listed order.
#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct UnifiedQueueSlotRun {
    /// The slots that move, in the order they land.
    pub slot_ids: Vec<u64>,
    /// The slot the run lands before; `None` lands it at the tail.
    #[serde(default)]
    pub before: Option<u64>,
}

/// One Filesystem track a share request names: the added folder that holds it
/// and the track's path in that folder, as a Filesystem queue item carries them
/// (design D8 of `add-filesystem-service`). The request never carries a token:
/// the Owner mints those.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct FilesystemTrackRef {
    /// The added folder that holds the track: an absolute path, as saved.
    pub library: String,
    /// The track's path relative to `library`, `/`-separated.
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub enum CtrlCmd {
    Hello(CtrlHello),
    PlayerCmd(WireCommand),
    Stop,
    /// Correlated playback control. This is intentionally separate from
    /// `PlayerCmd` so guarded actions cannot silently fall back to the old,
    /// unacknowledged command path.
    PlaybackIntent(PlaybackIntent),
    /// Daemon lifecycle request: coordinated shutdown with durable queue
    /// persistence. Distinct from the player `Stop` command. Only accepted
    /// from local Unix ctrl connections.
    RequestShutdown,

    /// Reread a committed owner-local Service setup. The Local daemon accepts
    /// it for Audiobookshelf, Subsonic, and Filesystem. Packaged `mbvd` refuses
    /// it for every kind. Setup values never cross ctrl. Service credentials
    /// cross ctrl
    /// only as Queue credentials, on `UnifiedQueueReplace` and
    /// `UnifiedQueueAppend`.
    ApplyServiceSetup {
        kind: ServiceKind,
        revision: u64,
    },

    /// Reread the committed owner-local Snapclient setup. Only the Stay-alive
    /// owner accepts this command; setup values never cross ctrl. Requires
    /// the `snapclient-host` capability; additive — no protocol-version bump.
    #[serde(rename = "ApplySnapclientSetup")]
    ApplySnapclientSetup {
        revision: u64,
    },

    /// Run one Owner action. Only `owner-action` connections may send this;
    /// the Owner replies `OwnerActionAccepted` or `OwnerActionRefused`.
    #[serde(rename = "RunOwnerAction")]
    RunOwnerAction(OwnerAction),

    // ── Unified queue commands (require `unified-queue` capability) ─────
    /// Replace the entire queue with item-generic slots and optionally
    /// begin playback from `start_idx`.
    UnifiedQueueReplace {
        /// Legacy item-only representation retained so older peers can still
        /// decode a replacement. New peers use `slots` for stable identities.
        items: Vec<QueueItem>,
        /// Owner-assigned slot identities. Absent on legacy payloads.
        #[serde(default)]
        slots: Vec<UnifiedQueueSlot>,
        start_idx: Option<usize>,
        #[serde(default)]
        source: QueueSource,
        /// One-time start position for the start slot, in seconds. Meaningful
        /// only with `start_idx`. Sent only to an owner that advertises
        /// `CTRL_CAP_QUEUE_REPLACE_START_POSITION`; an owner without the
        /// capability ignores the field and would start at the wrong
        /// position, so the Client must not send it there.
        #[serde(default)]
        start_position_secs: Option<f64>,
        #[serde(default)]
        op: Option<QueueOpId>,
        /// The Named queue this edit addresses. `None` edits the current
        /// queue (design D3 of `gui-named-queues`).
        #[serde(default)]
        queue: Option<NamedQueueId>,
        /// The Queue credentials of the Service kinds that the added items
        /// need (design D1 of `mbvd-queue-credentials`). Additive — an old
        /// peer ignores the field. Sent only to an owner that advertises
        /// `CTRL_CAP_QUEUE_CREDENTIALS`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        credentials: Vec<QueueCredential>,
    },
    /// Update only the source of the owner queue if its lineage still matches.
    #[serde(rename = "UnifiedQueueSourceUpdate")]
    UnifiedQueueSourceUpdate {
        source: QueueSource,
        lineage: QueueLineage,
        #[serde(default)]
        op: Option<QueueOpId>,
        /// The Named queue this edit addresses. `None` edits the current
        /// queue (design D3 of `gui-named-queues`).
        #[serde(default)]
        queue: Option<NamedQueueId>,
    },
    /// Append item-generic values before a slot, or to the tail when absent.
    UnifiedQueueAppend {
        items: Vec<QueueItem>,
        #[serde(default)]
        before: Option<u64>,
        #[serde(default)]
        op: Option<QueueOpId>,
        /// The Named queue this edit addresses. `None` edits the current
        /// queue (design D3 of `gui-named-queues`).
        #[serde(default)]
        queue: Option<NamedQueueId>,
        /// The Queue credentials of the Service kinds that the added items
        /// need (design D1 of `mbvd-queue-credentials`). Additive — an old
        /// peer ignores the field. Sent only to an owner that advertises
        /// `CTRL_CAP_QUEUE_CREDENTIALS`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        credentials: Vec<QueueCredential>,
    },
    /// Remove the slot identified by `slot_id`.
    UnifiedQueueRemoveSlot {
        slot_id: u64,
        #[serde(default)]
        op: Option<QueueOpId>,
        /// The Named queue this edit addresses. `None` edits the current
        /// queue (design D3 of `gui-named-queues`).
        #[serde(default)]
        queue: Option<NamedQueueId>,
    },
    /// Remove every listed slot as one queue edit. The owner applies all of
    /// them before publishing a single queue snapshot, so a bulk removal is
    /// never observable as a sequence of shrinking queues. Unknown slot
    /// identities are skipped; an empty list is a no-op.
    UnifiedQueueRemoveSlots {
        slot_ids: Vec<u64>,
        #[serde(default)]
        op: Option<QueueOpId>,
        /// The Named queue this edit addresses. `None` edits the current
        /// queue (design D3 of `gui-named-queues`).
        #[serde(default)]
        queue: Option<NamedQueueId>,
    },
    /// Move the slot identified by `slot_id` to `to_index`.
    UnifiedQueueMoveSlot {
        slot_id: u64,
        to_index: usize,
        #[serde(default)]
        op: Option<QueueOpId>,
        /// The Named queue this edit addresses. `None` edits the current
        /// queue (design D3 of `gui-named-queues`).
        #[serde(default)]
        queue: Option<NamedQueueId>,
    },
    /// Move every run's slots as one queue edit: each run lands before the
    /// slot it names, or at the tail when it names none. The owner applies
    /// all of them before publishing a single queue snapshot, so a group
    /// move is never observable as a half-applied order. Requires the
    /// `queue-move-slots` capability; additive — no protocol-version bump.
    #[serde(rename = "UnifiedQueueMoveSlots")]
    UnifiedQueueMoveSlots {
        runs: Vec<UnifiedQueueSlotRun>,
        #[serde(default)]
        op: Option<QueueOpId>,
        /// The Named queue this edit addresses. `None` edits the current
        /// queue (design D3 of `gui-named-queues`).
        #[serde(default)]
        queue: Option<NamedQueueId>,
    },
    /// Reorder the queue contents at random as one queue edit, keeping the
    /// active slot first. Requires the `queue-shuffle` capability; additive —
    /// no protocol-version bump.
    UnifiedQueueShuffle {
        #[serde(default)]
        op: Option<QueueOpId>,
        /// The Named queue this edit addresses. `None` edits the current
        /// queue (design D3 of `gui-named-queues`).
        #[serde(default)]
        queue: Option<NamedQueueId>,
    },
    /// Begin playback of an existing slot identified by `slot_id`.
    UnifiedQueuePlaySlot {
        slot_id: u64,
        #[serde(default)]
        op: Option<QueueOpId>,
        /// The Named queue this edit addresses. `None` edits the current
        /// queue (design D3 of `gui-named-queues`).
        #[serde(default)]
        queue: Option<NamedQueueId>,
    },
    /// Clear all slots and stop playback.
    UnifiedQueueClear,
    /// Correlated form of queue clear for peers with `answered-queue-ops`.
    UnifiedQueueClearOp {
        op: QueueOpId,
        /// The Named queue this edit addresses. `None` edits the current
        /// queue (design D3 of `gui-named-queues`).
        #[serde(default)]
        queue: Option<NamedQueueId>,
    },
    /// Refresh the owner's queue enrichment.
    UnifiedQueueRefresh {
        op: QueueOpId,
    },
    /// Relay provider progress updates to the owner.
    UnifiedQueueApplyProgress {
        op: QueueOpId,
        updates: Vec<ProgressUpdate>,
    },
    /// Seeds queue state on a cold daemon (no queue yet) without starting
    /// playback.
    UnifiedAdoptQueue {
        items: Vec<QueueItem>,
        cursor: usize,
        source: QueueSource,
    },
    /// Select the Owner's playback output (cast-owner-output design D3).
    /// Requires the `playback-output` capability; additive — no
    /// protocol-version bump. An output the Owner cannot host is rejected
    /// with `CtrlEvent::CommandRejected`.
    SelectPlaybackOutput(OutputSelection),
    /// Change the Owner's playback output without handing playback off to it
    /// (design D4 of `switch-output-without-hand-off`). Requires the
    /// `output-switch` capability; additive — no protocol-version bump. The
    /// target names the same `OutputSelection` shape as
    /// `SelectPlaybackOutput`; the difference is that the new output does not
    /// start playing the queue's active slot.
    #[serde(rename = "SwitchPlaybackOutput")]
    SwitchPlaybackOutput(OutputSelection),

    /// Report whether this Client's window is pinned and, while pinned,
    /// whether its panel is hidden (`hidden` is false when unpinned). Requires
    /// the `pinned-window` capability; additive — no protocol-version bump. A
    /// fact report only: the Owner records it and changes no queue state. The
    /// Owner reads `hidden` for the Tray's Show/Hide label.
    #[serde(rename = "ReportPinnedWindow")]
    ReportPinnedWindow {
        pinned: bool,
        hidden: bool,
    },

    // ── Window video route commands (require `window-video-route`) ───────
    /// Offer this Client's window as the host of the mpv core for a video
    /// playback run. Requires the `window-video-route` capability; additive —
    /// no protocol-version bump. The latest offer replaces the holder, and only
    /// one GUI window can attach. A fact report only: the Owner records it and
    /// changes no queue state.
    #[serde(rename = "window_video_route_offer")]
    WindowVideoRouteOffer,
    /// Withdraw the window video route offer: the window can no longer host a
    /// run, so the Owner spawns its own mpv child again. The Owner also drops
    /// the offer when the holding Client's connection closes.
    #[serde(rename = "window_video_route_withdraw")]
    WindowVideoRouteWithdraw,
    /// Move the active local video run to this Client's window (`in_window`
    /// true) or back to the Owner's own mpv child (false), leaving the route to
    /// this Client either way. Requires the `window-video-handoff`
    /// capability; additive — no protocol-version bump. A route change and a
    /// live handoff in one message: an Owner without the capability keeps the
    /// offer passive and no run is interrupted. An ineligible sender is
    /// ignored, like the offer.
    #[serde(rename = "window_video_route_switch")]
    WindowVideoRouteSwitch {
        in_window: bool,
    },
    /// The route Client hosts the mpv core for `run` and has its IPC socket
    /// listening, so the Owner's run start connects to it.
    #[serde(rename = "window_video_core_ready")]
    WindowVideoCoreReady {
        run: u64,
    },
    /// The route Client could not host the core for `run`; `reason` is a
    /// human-readable, Client-computed text and the run fails with it.
    #[serde(rename = "window_video_core_failed")]
    WindowVideoCoreFailed {
        run: u64,
        reason: String,
    },

    // ── Single GUI window commands (require `single-gui-window`) ─────────
    /// A launch asks the Owner to bring the attached GUI window forward
    /// instead of opening a second one (design D17). Admitted on an
    /// `owner-action` connection, like `RunOwnerAction`: the launch is not a
    /// Client. `activation_token` is the launch's `XDG_ACTIVATION_TOKEN`, and
    /// `pin` is true for `mbv --pin`, so the Owner pins an unpinned window
    /// before it brings it forward. The Owner answers `GuiWindowFocused`, or
    /// `NoGuiWindow` when no GUI window is attached. Additive — no
    /// protocol-version bump.
    #[serde(rename = "focus_gui_window")]
    FocusGuiWindow {
        #[serde(default)]
        activation_token: Option<String>,
        pin: bool,
    },

    // ── Named queue commands (require `named-queues`) ───────────────────
    /// Create one Named queue, resting and empty. The Owner broadcasts
    /// `CtrlEvent::NamedQueueList` and answers `op` with the new queue's own
    /// snapshot as `QueueOpResult::Applied`, whose data names the queue
    /// (design D3, D6 of `gui-named-queues`).
    #[serde(rename = "NamedQueueCreate")]
    NamedQueueCreate {
        op: QueueOpId,
    },
    /// Rename one Named queue after trimming surrounding whitespace. The
    /// Owner answers `op` with the renamed queue's own snapshot as
    /// `QueueOpResult::Applied`.
    #[serde(rename = "NamedQueueRename")]
    NamedQueueRename {
        queue: NamedQueueId,
        name: String,
        op: QueueOpId,
    },
    /// Close one Named queue. The Owner refuses to close its last queue, and
    /// answers `op` with the current queue's snapshot as
    /// `QueueOpResult::Applied`.
    #[serde(rename = "NamedQueueClose")]
    NamedQueueClose {
        queue: NamedQueueId,
        op: QueueOpId,
    },
    /// Make one Named queue current and play it, from `slot` or from its
    /// start slot when no slot is given.
    #[serde(rename = "NamedQueuePlay")]
    NamedQueuePlay {
        queue: NamedQueueId,
        /// The slot to start; `None` starts the queue's start slot, or its
        /// first slot when it has none.
        #[serde(default)]
        slot: Option<u64>,
        op: QueueOpId,
    },
    /// Ask to see one Named queue: the Owner answers with that queue's
    /// `CtrlEvent::NamedQueueSnapshot` on show and after each change of it.
    #[serde(rename = "NamedQueueShow")]
    NamedQueueShow {
        queue: NamedQueueId,
    },

    // ── Output device commands (require `output-devices`) ───────────────
    /// Pick one output sink, or `None` for the system default. The Owner
    /// ignores a sink name that names no present sink (design D6). Requires
    /// the `output-devices` capability; additive — no protocol-version bump.
    #[serde(rename = "ChooseOutputDevice")]
    ChooseOutputDevice {
        #[serde(default)]
        sink_name: Option<String>,
    },
    /// Reread the saved Output priority and apply it. The command carries no
    /// ranking: the ranking is owner-local configuration (design D6).
    /// Requires the `output-devices` capability; additive — no
    /// protocol-version bump.
    #[serde(rename = "ApplyOutputPriority")]
    ApplyOutputPriority,

    // ── Remote-follow commands (require `remote-follow`) ────────────────
    /// Tell this machine's Owner which Player owner it should follow, or —
    /// with `endpoint` absent — that it should stop following and publish its
    /// own playback again (design D5). Requires the `remote-follow`
    /// capability; additive — no protocol-version bump. Only a local ctrl
    /// connection may send it: a remote peer's report would otherwise change
    /// what this machine's Owner follows. A follow report changes what the
    /// Owner publishes, not its queue (design D9).
    #[serde(rename = "FollowRemoteOwner")]
    FollowRemoteOwner {
        /// The daemon endpoint to follow; `None` follows nothing.
        #[serde(default)]
        endpoint: Option<String>,
    },

    // ── Filesystem share commands (require `filesystem-share`) ──────────
    /// Share Filesystem tracks this machine holds, so a peer that reaches
    /// `addr` can fetch them (design D8). The Owner answers
    /// `CtrlEvent::FilesystemTracksShared` with one share per track, in request
    /// order, or `CtrlEvent::FilesystemShareRejected` naming the first track it
    /// refuses. Requires the `filesystem-share` capability, which only the
    /// per-user Owner advertises and only on its Unix socket; additive — no
    /// protocol-version bump. A Client never sends it to another machine's
    /// Owner, which holds no file of this machine.
    #[serde(rename = "ShareFilesystemTracks")]
    ShareFilesystemTracks {
        /// Correlates the answer with this request.
        op: u64,
        /// The address of this machine that the peer reaches, as the Client
        /// read it off the link to that peer.
        addr: std::net::IpAddr,
        tracks: Vec<FilesystemTrackRef>,
    },
}

/// Reply a gated command's `OwnerGate` failure sends. Carried by
/// [`OwnerGate::OwnerOnly`]/[`OwnerGate::NonOwnerOnly`] so
/// `send_role_gate_rejection` (`daemon_control.rs`) can match on it
/// exhaustively with no wildcard arm.
#[derive(Debug)]
pub enum OwnerGateRejection {
    AdoptQueue,
    QueueSourceUpdate,
    /// The `NamedQueue*` commands: named queues are a local-Owner feature, so
    /// a packaged daemon refuses all of them with one reason.
    NamedQueues,
    /// The Snapclient host is a local-Owner feature, so a packaged daemon
    /// refuses `ApplySnapclientSetup`.
    SnapclientSetup,
    /// The window video route is a local-Owner feature: a packaged `mbvd` has
    /// no desktop window to host the mpv core, so it refuses the route
    /// commands.
    WindowVideoRoute,
    /// One GUI window is a local-Owner rule: a packaged `mbvd` has no desktop
    /// window to bring forward, so it refuses `FocusGuiWindow`.
    SingleGuiWindow,
    /// Output devices are a local-Owner feature: a packaged `mbvd` links no
    /// `PipeWire` and has no desktop sinks to choose from, so it refuses the
    /// output-device commands.
    OutputDevices,
}

/// Owner-role gate for a ctrl command: whether acceptance depends on the
/// daemon being the Stay-alive owner (`DaemonRole::Local`).
#[derive(Debug)]
pub enum OwnerGate {
    /// Accepted only from the owner.
    OwnerOnly(OwnerGateRejection),
    /// Accepted only from a non-owner (e.g. a Client adopting a cold
    /// daemon's queue).
    NonOwnerOnly(OwnerGateRejection),
    /// No role gate.
    Any,
}

impl CtrlCmd {
    /// Owner-role gate for commands whose acceptance depends on whether the
    /// daemon is the Stay-alive owner (`DaemonRole::Local`).
    #[must_use]
    pub fn requires_owner(&self) -> OwnerGate {
        match self {
            CtrlCmd::UnifiedQueueSourceUpdate { .. } => {
                OwnerGate::OwnerOnly(OwnerGateRejection::QueueSourceUpdate)
            }
            CtrlCmd::UnifiedAdoptQueue { .. } => {
                OwnerGate::NonOwnerOnly(OwnerGateRejection::AdoptQueue)
            }
            CtrlCmd::NamedQueueCreate { .. }
            | CtrlCmd::NamedQueueRename { .. }
            | CtrlCmd::NamedQueueClose { .. }
            | CtrlCmd::NamedQueuePlay { .. }
            | CtrlCmd::NamedQueueShow { .. } => {
                OwnerGate::OwnerOnly(OwnerGateRejection::NamedQueues)
            }
            CtrlCmd::ApplySnapclientSetup { .. } => {
                OwnerGate::OwnerOnly(OwnerGateRejection::SnapclientSetup)
            }
            CtrlCmd::WindowVideoRouteOffer
            | CtrlCmd::WindowVideoRouteWithdraw
            | CtrlCmd::WindowVideoRouteSwitch { .. }
            | CtrlCmd::WindowVideoCoreReady { .. }
            | CtrlCmd::WindowVideoCoreFailed { .. } => {
                OwnerGate::OwnerOnly(OwnerGateRejection::WindowVideoRoute)
            }
            CtrlCmd::FocusGuiWindow { .. } => {
                OwnerGate::OwnerOnly(OwnerGateRejection::SingleGuiWindow)
            }
            CtrlCmd::ChooseOutputDevice { .. } | CtrlCmd::ApplyOutputPriority => {
                OwnerGate::OwnerOnly(OwnerGateRejection::OutputDevices)
            }
            CtrlCmd::Hello(_)
            | CtrlCmd::PlayerCmd(_)
            | CtrlCmd::Stop
            | CtrlCmd::PlaybackIntent(_)
            | CtrlCmd::RequestShutdown
            | CtrlCmd::ApplyServiceSetup { .. }
            | CtrlCmd::RunOwnerAction(_)
            | CtrlCmd::UnifiedQueueReplace { .. }
            | CtrlCmd::UnifiedQueueAppend { .. }
            | CtrlCmd::UnifiedQueueRemoveSlot { .. }
            | CtrlCmd::UnifiedQueueRemoveSlots { .. }
            | CtrlCmd::UnifiedQueueMoveSlot { .. }
            | CtrlCmd::UnifiedQueueMoveSlots { .. }
            | CtrlCmd::UnifiedQueueShuffle { .. }
            | CtrlCmd::UnifiedQueuePlaySlot { .. }
            | CtrlCmd::UnifiedQueueClear
            | CtrlCmd::UnifiedQueueClearOp { .. }
            | CtrlCmd::UnifiedQueueRefresh { .. }
            | CtrlCmd::UnifiedQueueApplyProgress { .. }
            | CtrlCmd::SelectPlaybackOutput(_)
            | CtrlCmd::SwitchPlaybackOutput(_)
            | CtrlCmd::ReportPinnedWindow { .. }
            // A follow report is neither an owner-only nor a non-owner action:
            // the connection's locality decides, not the daemon role.
            | CtrlCmd::FollowRemoteOwner { .. }
            // A share request is answered by the Owner that holds the file, and
            // only on its own Unix socket: the transport decides, not the role,
            // so the event loop refuses it elsewhere (design D8).
            | CtrlCmd::ShareFilesystemTracks { .. } => OwnerGate::Any,
        }
    }

    /// Whether the owner must persist its queue after handling this command.
    /// Exhaustive so a new queue-editing command cannot silently skip
    /// persistence. A Named queue command is treated as persisting before its
    /// handler exists, so a later handler cannot land without it.
    #[must_use]
    pub fn mutates_owner_queue(&self) -> bool {
        match self {
            CtrlCmd::UnifiedQueueSourceUpdate { .. }
            | CtrlCmd::UnifiedQueueReplace { .. }
            | CtrlCmd::UnifiedQueueAppend { .. }
            | CtrlCmd::UnifiedQueueRemoveSlot { .. }
            | CtrlCmd::UnifiedQueueRemoveSlots { .. }
            | CtrlCmd::UnifiedQueueMoveSlot { .. }
            | CtrlCmd::UnifiedQueueMoveSlots { .. }
            | CtrlCmd::UnifiedQueueShuffle { .. }
            | CtrlCmd::UnifiedQueueClear
            | CtrlCmd::UnifiedQueueClearOp { .. }
            | CtrlCmd::UnifiedQueueRefresh { .. }
            | CtrlCmd::UnifiedQueueApplyProgress { .. }
            | CtrlCmd::NamedQueueCreate { .. }
            | CtrlCmd::NamedQueueRename { .. }
            | CtrlCmd::NamedQueueClose { .. }
            | CtrlCmd::NamedQueuePlay { .. } => true,
            CtrlCmd::Hello(_)
            | CtrlCmd::PlayerCmd(_)
            | CtrlCmd::Stop
            | CtrlCmd::PlaybackIntent(_)
            | CtrlCmd::RequestShutdown
            | CtrlCmd::ApplyServiceSetup { .. }
            | CtrlCmd::ApplySnapclientSetup { .. }
            | CtrlCmd::RunOwnerAction(_)
            | CtrlCmd::UnifiedQueuePlaySlot { .. }
            | CtrlCmd::UnifiedAdoptQueue { .. }
            // Showing a queue changes no state; it only subscribes the
            // connection to that queue's snapshots.
            | CtrlCmd::NamedQueueShow { .. }
            // The output is not part of the persisted queue (design D3).
            | CtrlCmd::SelectPlaybackOutput(_)
            | CtrlCmd::SwitchPlaybackOutput(_)
            // A pin report is a client fact, not queue state (design D12).
            | CtrlCmd::ReportPinnedWindow { .. }
            // The window video route is not part of the persisted queue.
            | CtrlCmd::WindowVideoRouteOffer
            | CtrlCmd::WindowVideoRouteWithdraw
            | CtrlCmd::WindowVideoRouteSwitch { .. }
            | CtrlCmd::WindowVideoCoreReady { .. }
            | CtrlCmd::WindowVideoCoreFailed { .. }
            // Bringing a window forward edits no queue state.
            | CtrlCmd::FocusGuiWindow { .. }
            // Choosing a sink and rereading the Output priority write the
            // owner's output, not its queue (design D2).
            | CtrlCmd::ChooseOutputDevice { .. }
            | CtrlCmd::ApplyOutputPriority
            // Following another Player owner changes what this Owner
            // publishes, not its queue (design D5).
            | CtrlCmd::FollowRemoteOwner { .. }
            // Sharing mints owner-local tokens and serves files; the queue is
            // untouched (design D8).
            | CtrlCmd::ShareFilesystemTracks { .. } => false,
        }
    }

    /// Builds `UnifiedQueueReplace`, deriving the legacy `items` payload from
    /// `slots` so callers don't each re-project the same list.
    #[must_use]
    pub fn unified_queue_replace(
        slots: Vec<UnifiedQueueSlot>,
        start_idx: Option<usize>,
        source: QueueSource,
    ) -> Self {
        CtrlCmd::UnifiedQueueReplace {
            items: slots.iter().map(|slot| slot.item.clone()).collect(),
            slots,
            start_idx,
            source,
            start_position_secs: None,
            op: None,
            queue: None,
            credentials: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct PlaybackIntent {
    pub request_id: PlaybackRequestId,
    pub generation: PlaybackGeneration,
    pub action: PlaybackIntentAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Direction {
    Next,
    Previous,
}

/// A transport action resolved by the Player owner before reaching the run.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub enum TransportCommand {
    Step(Direction),
    Player(crate::player::PlayerCommand),
    /// Stop playback and clear the owner's slot-jump state. Not a
    /// `PlayerCommand`: the run stop must also work while no run exists.
    Stop,
    /// Run one Owner action (e.g. the Tray's Pin swap item). The Owner
    /// resolves it in-process; the result is not reported back.
    #[serde(rename = "OwnerAction")]
    OwnerAction(OwnerAction),
    /// Toggle the pinned panel: hide it when it is shown, show it when it
    /// is hidden. The Owner process runs the request (the Tray's icon
    /// click); the result is not reported back.
    #[serde(rename = "TogglePanel")]
    TogglePanel,
    /// Start or stop this machine's Snapclient (the Tray's Connect and
    /// Disconnect items). The Owner flips the saved play-here setting, saves
    /// it, and reconciles the Snapclient supervisor; the result is not
    /// reported back.
    #[serde(rename = "ToggleSnapclient")]
    ToggleSnapclient,
}

impl From<&PlaybackIntentAction> for Option<Direction> {
    fn from(action: &PlaybackIntentAction) -> Self {
        match action {
            PlaybackIntentAction::Next => Some(Direction::Next),
            PlaybackIntentAction::Previous => Some(Direction::Previous),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum PlaybackIntentAction {
    Play {
        item_ids: Vec<String>,
        start_idx: usize,
        start_ticks: i64,
        source: QueueSource,
    },
    Stop,
    SetPaused {
        paused: bool,
    },
    Next,
    Previous,
}

/// Wire-stable representation of a `PlayerCommand`, serialized across the
/// daemon/TUI process seam. Kept as a distinct type (rather than serializing
/// `PlayerCommand` directly) so that renaming or restructuring in-process
/// player commands cannot silently change the wire protocol: every variant
/// here has an explicit, pinned `serde(rename)` tag, and the conversions
/// to/from `PlayerCommand` are exhaustive matches with no wildcard arm, so
/// adding a new `PlayerCommand` variant is a compile error until this type
/// (and its conversions) are updated too.
#[derive(Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub enum WireCommand {
    #[serde(rename = "TogglePause")]
    TogglePause,
    #[serde(rename = "JumpTo")]
    JumpTo(usize),
    #[serde(rename = "SetVolume")]
    SetVolume(i64),
    #[serde(rename = "Seek")]
    Seek(f64),
    #[serde(rename = "SeekAbsolute")]
    SeekAbsolute(f64),
    #[serde(rename = "SetAudio")]
    SetAudio(i64),
    #[serde(rename = "SetSub")]
    SetSub(i64),
    #[serde(rename = "SetSubtitlePrefs")]
    SetSubtitlePrefs {
        mode: String,
        subtitle_lang: String,
        audio_lang: String,
    },
    #[serde(rename = "SetMute")]
    SetMute(bool),
    #[serde(rename = "NextUpShow")]
    NextUpShow {
        item_id: String,
        show_title: String,
        ep_title: String,
        artist: String,
    },
    #[serde(rename = "NextUpDismiss")]
    NextUpDismiss,
    #[serde(rename = "SkipIntroDismiss")]
    SkipIntroDismiss,
}

impl WireCommand {
    /// Encode a `PlayerCommand` for the ctrl wire. Local-only commands have
    /// no wire form and are refused: slot-addressed queue mutation crosses
    /// exclusively as `CtrlCmd::UnifiedQueue*`, `SubmitQueue` is resolved
    /// before send, and `QueueAppend`/`LoadNew` have no legacy wire form. The
    /// unencodable command is returned to the caller, which reports the
    /// refusal — encoding must never terminate the process.
    pub fn try_from_player_command(cmd: PlayerCommand) -> Result<Self, PlayerCommand> {
        match cmd {
            PlayerCommand::TogglePause => Ok(WireCommand::TogglePause),
            PlayerCommand::SetVolume(v) => Ok(WireCommand::SetVolume(v)),
            PlayerCommand::Seek(s) => Ok(WireCommand::Seek(s)),
            PlayerCommand::SeekAbsolute(s) => Ok(WireCommand::SeekAbsolute(s)),
            PlayerCommand::SetAudio(i) => Ok(WireCommand::SetAudio(i)),
            PlayerCommand::SetSub(i) => Ok(WireCommand::SetSub(i)),
            PlayerCommand::SetSubtitlePrefs {
                mode,
                subtitle_lang,
                audio_lang,
            } => Ok(WireCommand::SetSubtitlePrefs {
                mode,
                subtitle_lang,
                audio_lang,
            }),
            PlayerCommand::SetMute(m) => Ok(WireCommand::SetMute(m)),
            PlayerCommand::NextUpShow {
                item_id,
                show_title,
                ep_title,
                artist,
            } => Ok(WireCommand::NextUpShow {
                item_id,
                show_title,
                ep_title,
                artist,
            }),
            PlayerCommand::NextUpDismiss => Ok(WireCommand::NextUpDismiss),
            PlayerCommand::SkipIntroDismiss => Ok(WireCommand::SkipIntroDismiss),
            PlayerCommand::QueueAppend { .. }
            | PlayerCommand::QueueRemove(_)
            | PlayerCommand::QueueMove(..)
            | PlayerCommand::QueueReorder(_)
            | PlayerCommand::JumpTo { .. }
            | PlayerCommand::LoadNew { .. }
            | PlayerCommand::SubmitQueue { .. } => Err(cmd),
        }
    }
}

impl From<WireCommand> for PlayerCommand {
    fn from(cmd: WireCommand) -> Self {
        match cmd {
            WireCommand::TogglePause => PlayerCommand::TogglePause,
            WireCommand::JumpTo(_) => unreachable!(
                "inbound WireCommand::JumpTo is rejected via CommandRejected in daemon_control before conversion (design D6)"
            ),
            WireCommand::SetVolume(v) => PlayerCommand::SetVolume(v),
            WireCommand::Seek(s) => PlayerCommand::Seek(s),
            WireCommand::SeekAbsolute(s) => PlayerCommand::SeekAbsolute(s),
            WireCommand::SetAudio(i) => PlayerCommand::SetAudio(i),
            WireCommand::SetSub(i) => PlayerCommand::SetSub(i),
            WireCommand::SetSubtitlePrefs {
                mode,
                subtitle_lang,
                audio_lang,
            } => PlayerCommand::SetSubtitlePrefs {
                mode,
                subtitle_lang,
                audio_lang,
            },
            WireCommand::SetMute(m) => PlayerCommand::SetMute(m),
            WireCommand::NextUpShow {
                item_id,
                show_title,
                ep_title,
                artist,
            } => PlayerCommand::NextUpShow {
                item_id,
                show_title,
                ep_title,
                artist,
            },
            WireCommand::NextUpDismiss => PlayerCommand::NextUpDismiss,
            WireCommand::SkipIntroDismiss => PlayerCommand::SkipIntroDismiss,
        }
    }
}
