use serde::{Deserialize, Serialize};

use crate::player::PlayerStatus;
use mbv_queue::{
    NamedQueueId, QueueItem, QueueItemContentId, QueueLineage, QueueSlotId, QueueSource,
};

/// Bump ONLY when an old peer would misbehave, not when it would merely
/// fail to understand. Compatibility is exact-match, so every bump kills
/// all running daemons until the user runs `mbv -q`.
///
/// No bump -- advertise an optional capability instead:
///   - a new `CtrlCmd` variant (unknown commands are skipped, see `daemon_core`)
///   - a new `CtrlEvent` variant (unknown events are logged and ignored)
///   - a new `#[serde(default)]` field on an existing message
///
/// Bump -- an old peer parses the message and acts on it wrongly:
///   - renaming or removing a field or variant a live peer still sends or reads
///   - changing the meaning, units, or nullability of an existing field
///   - changing handshake order or framing
///
/// Removing vocabulary that no peer sends and none acts on is not a bump: it
/// changes nothing an old peer can observe, and a bump would refuse every
/// peer still on the previous number for no behavioural gain.
///
/// The committed record of the wire is `protocol/ctrl/v10/`: one golden
/// fixture per variant and case, plus the generated schemas. An additive
/// change updates that directory in place; a bump opens the next version
/// directory (see `protocol/ctrl/v10/README.md`).
///
/// Version 9 intentionally bumps for the removed legacy `auth_token` hello
/// field and the resulting credential-free packaged-daemon handshake. The
/// source previously declared v7 while the archived v8 contract described v8;
/// that pre-existing drift is reconciled here by shipping v9 and rejecting
/// every other version.
///
/// Version 10 bumps for the `EmbyItem` wire-shape change: `director`/`genre`
/// (required on v9 peers) were replaced by defaultable `genres`/`people`/
/// `external_urls`. A v9 peer drops every `UnifiedQueue`* command from a v10
/// client because the removed required fields fail deserialization — silently,
/// since undeserializable ctrl lines are skipped without a log.
///
/// Version 11 was reserved twice and withdrawn both times: once for the `run_identity` tuple→scalar
/// wire-shape change in `PlayerEvent::Stopped`/`TrackCompleted`, and once for removing the retired
/// Pin swap vocabulary (the `SwapPrepare` and `SwapQuit` events, the
/// `SwapPrepared` command, and the `pin-swap` and `pinned-surface`
/// capabilities). Both were withdrawn: the dropped `run_identity` slot was a
/// hardcoded 0 (dead data) and a bare scalar is still accepted on decode, and
/// no Owner ever emitted the Pin swap events, acted on `SwapPrepared`, or
/// required either capability, so no old peer could tell them gone. Protocol 10
/// stays current. The `swap-panel` Owner action stays on the wire, its name
/// unchanged, as the Tray's Pin and Unpin of the GUI window. Protocol bumps
/// require explicit user approval; they are never a ride-along with a
/// refactor.
pub const CTRL_PROTOCOL_VERSION: u32 = 10;
pub const CTRL_CAP_QUEUE_STATE: &str = "queue-state";
pub const CTRL_CAP_START_INDEX: &str = "play-items-start-idx";
pub const CTRL_CAP_STATUS_ONLY: &str = "status-only";
pub const CTRL_CAP_LIFECYCLE_SHUTDOWN: &str = "lifecycle-shutdown";
/// Daemon and client exchange item-generic unified queue state and operations.
/// The only queue shape; the legacy `CtrlState`/`PlayItems`/`AdoptQueue`/
/// `LoadFeed` split-item shapes were removed (ADR 0020).
pub const CTRL_CAP_UNIFIED_QUEUE: &str = "unified-queue";
/// Capable Local daemons authenticate ctrl clients with their mbv-owned
/// Control credential rather than an Emby Service credential.
pub const CTRL_CAP_CONTROL_AUTH: &str = "control-auth";
/// Peer can decode `QueueItem::Audiobookshelf` in unified queue commands,
/// snapshots, and broadcasts. Static protocol support only — does not imply
/// a daemon owner is eligible to bind or play the item. Additive — no
/// protocol-version bump.
pub const CTRL_CAP_ABS_QUEUE: &str = "abs-queue";
/// Peer can receive the redacted provider-qualified Audiobookshelf progress
/// event. Additive — no protocol-version bump.
pub const CTRL_CAP_ABS_PROGRESS: &str = "abs-progress";
/// Peer can decode the Audiobookshelf book shape in unified queue commands,
/// snapshots, and broadcasts. Static protocol support only — does not imply a
/// daemon owner is eligible to bind or play the item. Additive — no
/// protocol-version bump.
pub const CTRL_CAP_ABS_BOOK_QUEUE: &str = "abs-book-queue";
/// Peer can receive the redacted provider-qualified Audiobookshelf book
/// progress event. Additive — no protocol-version bump.
pub const CTRL_CAP_ABS_BOOK_PROGRESS: &str = "abs-book-progress";
/// Peer owner is configured audio-only and cannot play video. Additive — no
/// protocol-version bump.
pub const CTRL_CAP_AUDIO_ONLY: &str = "audio-only";
/// Peer supports owner-authoritative queue source updates.
/// Additive — no protocol-version bump. The wire string predates the retired
/// idle queue load and stays as negotiated; the constant names what it gates.
pub const CTRL_CAP_OWNER_QUEUE_SOURCE_UPDATE: &str = "owner-queue-load";
/// Client connection is restricted to owner Service-setup administration.
/// Additive — no protocol-version bump.
pub const CTRL_CAP_SERVICE_SETUP_ADMIN: &str = "service-setup-admin";
/// Client advertises a GUI window it can pin (a pinned panel it can hide or
/// show). It reports the pin and hidden state with `CtrlCmd::ReportPinnedWindow`, and the
/// Owner sends it `CtrlEvent::TogglePinnedWindow` only when it reported
/// pinned. The Owner sends it `CtrlEvent::SetPinnedWindow` to pin or unpin the
/// window (the Tray's Pin and Unpin). The TUI never advertises it. Additive —
/// no protocol-version bump.
pub const CTRL_CAP_PINNED_WINDOW: &str = "pinned-window";
/// The environment variable the Owner sets on a Client it started for a window
/// launch, carrying the one-shot swap token that admits an Open-launched Client.
pub const SWAP_TOKEN_ENV: &str = "MBV_SWAP_TOKEN";
/// Connection may run one Owner action (`CtrlCmd::RunOwnerAction`). Additive —
/// no protocol-version bump.
pub const CTRL_CAP_OWNER_ACTION: &str = "owner-action";
/// Peer supports the owner playback-output surface:
/// `CtrlCmd::SelectPlaybackOutput` and `CtrlEvent::PlaybackOutput`.
/// Additive — no protocol-version bump. The
/// Owner advertises it only when it can host a Cast output.
pub const CTRL_CAP_PLAYBACK_OUTPUT: &str = "playback-output";
/// Peer supports the Emby Session playback output: an
/// `OutputSelection::EmbySession` and an `OutputState::EmbySession`.
/// Additive — no protocol-version
/// bump. The Owner advertises it only when it can host an Emby Session
/// output, and sends that output state only to peers that negotiated it.
pub const CTRL_CAP_EMBY_SESSION_OUTPUT: &str = "emby-session-output";
/// Peer accepts `CtrlCmd::SwitchPlaybackOutput`: it changes the playback
/// output without handing the queue's playback off to the new output.
/// Additive — no protocol-version bump. The Owner advertises it only when it
/// can host a remote output (a Cast output or an Emby Session output).
pub const CTRL_CAP_OUTPUT_SWITCH: &str = "output-switch";
/// Peer supports `CtrlCmd::UnifiedQueueShuffle`, the one-time reorder of the
/// queue contents. Additive — no protocol-version bump.
pub const CTRL_CAP_QUEUE_SHUFFLE: &str = "queue-shuffle";
/// Peer supports `CtrlCmd::UnifiedQueueMoveSlots`, the one-command move of
/// one or more slot runs. Additive — no protocol-version bump.
pub const CTRL_CAP_QUEUE_MOVE_SLOTS: &str = "queue-move-slots";
/// Peer honors the optional `start_position_secs` field on
/// `CtrlCmd::UnifiedQueueReplace`: the start slot begins at the carried
/// position instead of its per-medium resume source. The field is additive
/// (a `#[serde(default)]` decode), so an old owner silently ignores it and
/// starts at the wrong position — that is why the Client sends the field
/// only to a peer that advertises this capability. Additive — no
/// protocol-version bump.
pub const CTRL_CAP_QUEUE_REPLACE_START_POSITION: &str = "queue-replace-start-position";
/// Peer supports correlated owner-answered queue operations.
/// Additive — no protocol-version bump.
pub const CTRL_CAP_ANSWERED_QUEUE_OPS: &str = "answered-queue-ops";
/// Peer can decode `QueueItem::Twitch` in unified queue commands, snapshots,
/// and broadcasts. Static protocol support only — does not imply a daemon
/// owner is eligible to bind or play the item. Additive — no protocol-version
/// bump.
pub const CTRL_CAP_TWITCH_QUEUE: &str = "twitch-queue";
/// Peer can decode `QueueItem::Subsonic` in unified queue commands, snapshots,
/// and broadcasts. A static transport capability: every binary of the
/// `add-subsonic-service` change advertises it, whether or not a Subsonic setup
/// is stored, so a fresh Owner can receive its first `ApplyServiceSetup`.
/// Static protocol support only — does not imply a daemon owner is eligible to
/// bind or play the item. Additive — no protocol-version bump.
pub const CTRL_CAP_SUBSONIC_QUEUE: &str = "subsonic-queue";
/// Peer can decode `QueueItem::Filesystem` in unified queue commands,
/// snapshots, and broadcasts. A static transport capability: every binary of
/// the `add-filesystem-service` change advertises it, whether or not the Owner
/// can serve a Filesystem track. Static protocol support only — does not imply
/// an owner is eligible to bind or play the item. Additive — no
/// protocol-version bump.
pub const CTRL_CAP_FILESYSTEM_QUEUE: &str = "filesystem-queue";
/// Peer serves the Filesystem tracks this machine holds: it takes
/// `CtrlCmd::ShareFilesystemTracks` and answers `CtrlEvent::FilesystemTracksShared`
/// or `CtrlEvent::FilesystemShareRejected`. Only the per-user Owner advertises
/// it, and only on its Unix socket, so no Client asks a packaged `mbvd` or
/// another machine's Owner to share a file it does not hold (design D8 of
/// `add-filesystem-service`). Additive — no protocol-version bump.
pub const CTRL_CAP_FILESYSTEM_SHARE: &str = "filesystem-share";
/// The Owner holds several Named queues and serves the `NamedQueue*` commands
/// and events; with it, every queue edit names its queue in `queue`. Only the
/// local Owner advertises it — a packaged `mbvd` keeps one queue (design D3 of
/// `gui-named-queues`). Additive — no protocol-version bump.
pub const CTRL_CAP_NAMED_QUEUES: &str = "named-queues";
/// Peer can decode the optional Emby person `id` and `primary_image_tag` in
/// unified queue item payloads and re-emit them unchanged. A payload without
/// the fields decodes both as empty. Additive — no protocol-version bump.
pub const CTRL_CAP_EMBY_PERSON_IMAGES: &str = "emby-person-images";
/// Peer hosts a Snapclient output and serves the Snapclient setup reread:
/// `CtrlCmd::ApplySnapclientSetup` and the `SnapclientSetupApplied` /
/// `SnapclientSetupRejected` answers. Only the Stay-alive owner advertises
/// it. Additive — no protocol-version bump.
pub const CTRL_CAP_SNAPCLIENT_HOST: &str = "snapclient-host";
/// Peer takes Queue credentials on `CtrlCmd::UnifiedQueueReplace` and
/// `CtrlCmd::UnifiedQueueAppend`. Additive — no protocol-version bump; only
/// packaged `mbvd` advertises it. The Client attaches credentials only to a
/// peer that advertised it (design D1 of `mbvd-queue-credentials`).
pub const CTRL_CAP_QUEUE_CREDENTIALS: &str = "queue-credentials";
/// Peer takes `CtrlCmd::WindowVideoRouteSwitch` and moves an active local video
/// run between the GUI window's host and the Owner's own mpv child, preserving
/// its position, pause, tracks, volume, and mute (design D1 of
/// `toggle-video-in-window`). Advertised only by the local Owner: packaged
/// `mbvd` has no window to hand a run to, and the route offer stays passive
/// without it. A Client without this capability falls back to offering or
/// withdrawing the route, which only affects the next run. Additive — no
/// protocol-version bump.
pub const CTRL_CAP_WINDOW_VIDEO_HANDOFF: &str = "window-video-handoff";
/// Peer hosts the window video route: a Client offers its GUI window to hold
/// the mpv core of a video playback run (`CtrlCmd::WindowVideoRouteOffer` and
/// `WindowVideoRouteWithdraw`, `CtrlEvent::WindowVideoCoreRequest`, and the
/// `WindowVideoCoreReady` / `WindowVideoCoreFailed` replies). Only the local
/// Owner and the GUI Client advertise it: packaged `mbvd` and the TUI never
/// do, so the Owner keeps spawning its own mpv child there. Additive — no
/// protocol-version bump.
pub const CTRL_CAP_WINDOW_VIDEO_ROUTE: &str = "window-video-route";
/// Peer keeps at most one GUI window: a GUI Client advertises it in its hello,
/// and so does the local Owner, while packaged `mbvd` never does. A hello
/// carrying it asks to bring the attached window forward instead of opening a
/// second one (`CtrlCmd::FocusGuiWindow`, `CtrlEvent::GuiWindowFocused` /
/// `NoGuiWindow` / `FocusWindow`, and `DisconnectReason::GuiWindowAlreadyOpen`).
/// Additive — no protocol-version bump.
pub const CTRL_CAP_SINGLE_GUI_WINDOW: &str = "single-gui-window";
/// Peer exchanges the output-device vocabulary:
/// `CtrlEvent::OutputDevices`, `CtrlCmd::ChooseOutputDevice`, and
/// `CtrlCmd::ApplyOutputPriority`. Only the local Owner advertises it, and the
/// GUI Client advertises it only on its link to that Owner: another machine's
/// Owner would otherwise send its own sinks, and the Client would show them as
/// this machine's. Additive — no protocol-version bump.
pub const CTRL_CAP_OUTPUT_DEVICES: &str = "output-devices";
/// Peer takes `CtrlCmd::FollowRemoteOwner`, the report of which Player owner
/// this machine's Owner should follow (design D5). The local Owner advertises
/// it only while it can follow one, and a Client reports only to a peer that
/// advertised it. Additive — no protocol-version bump.
pub const CTRL_CAP_REMOTE_FOLLOW: &str = "remote-follow";
/// The role capability of a connection that follows this Owner's playback: it
/// receives status and sends transport commands, and nothing else (design D9).
/// The Owner never counts a follower as a Client — a follower holds no Client
/// place, and the last Client's exit is still reported while one stays.
/// Additive — no protocol-version bump.
pub const CTRL_CAP_PLAYBACK_FOLLOWER: &str = "playback-follower";

pub type PlaybackRequestId = u64;
pub type PlaybackGeneration = u64;

/// Identity correlating one Client queue operation with its owner's answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
pub struct QueueOpId(pub u64);

/// Provider-qualified queue content progress relayed to the Player owner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct ProgressUpdate {
    pub content_id: QueueItemContentId,
    pub position_ticks: i64,
    pub finished: bool,
}

// ── Unified queue wire types ──────────────────────────────────────────────

/// One slot in the unified queue representation.  The `slot_id` is the
/// stable runtime identity of the occurrence (not the item's content ID).
#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct UnifiedQueueSlot {
    pub slot_id: u64,
    pub item: QueueItem,
}

/// Summary of a pending playback transition carried in the owner snapshot.
/// Kept independent of internal queue types — the target slot is a raw u64,
/// matching `UnifiedQueueSlot::slot_id`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct TransitionSummary {
    pub request_id: PlaybackRequestId,
    pub generation: PlaybackGeneration,
    pub target_slot: u64,
}

/// Full queue state exchanged between unified-queue-capable peers.
#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
pub struct UnifiedQueueStateData {
    pub status: PlayerStatus,
    pub slots: Vec<UnifiedQueueSlot>,
    /// `None` when nothing is playing.
    pub active_slot: Option<u64>,
    /// Owner-local diagnostic value; clients never compare this across processes.
    pub revision: u64,
    #[serde(default)]
    pub source: QueueSource,
    /// Owner-minted identity for the current whole-queue replacement lineage.
    #[serde(default)]
    pub lineage: QueueLineage,
    /// Transition dispatched to the Playback run and awaiting observation.
    /// `None` when no transition is in flight.
    #[serde(default)]
    pub in_flight_transition: Option<TransitionSummary>,
    /// Newest queued transition held back behind the in-flight one. `None`
    /// when nothing is queued.
    #[serde(default)]
    pub queued_latest_transition: Option<TransitionSummary>,
    /// The Named queue this snapshot describes. `None` on a peer without
    /// `named-queues`, which sees only the current queue (design D3 of
    /// `gui-named-queues`).
    #[serde(default)]
    pub queue: Option<NamedQueueId>,
    /// The queue's start slot: the slot a play of the queue starts, or `None`
    /// when the queue has none. `None` on a peer without `named-queues`.
    #[serde(default)]
    pub start_slot: Option<u64>,
}

/// Build an `UnifiedQueueSlot` from a `QueueSlotId`.  Callers in
/// `mbv-core` can use this at the daemon boundary; the `From` trait is
/// not exposed to keep the wire type independent of internal queue types.
#[must_use]
pub fn slot_id_to_u64(id: QueueSlotId) -> u64 {
    id.raw()
}
