//! Player-owner protocol vocabulary for Client-to-owner communication over ctrl.
//!
//! Commands, events, capability negotiation, and the unified queue snapshot travel
//! here. The canonical queue itself lives in `mbv-queue` and is held by the Player
//! owner; this crate defines the vocabulary and never drives playback.

mod attached_clients;
mod build_info;
mod commands;
mod events;
mod output;
mod output_devices;
mod owner_action;
mod protocol;
mod queue_credential;
mod snapclient_tray;
mod wire_identity;

#[doc(inline)]
pub use build_info::BuildInfo;
#[doc(inline)]
pub use wire_identity::wire_id;

#[doc(inline)]
pub use attached_clients::{
    AttachedClients, AttachedClientsCell, AttachedSnapshot, PinnedSurfaceState,
};
#[doc(inline)]
pub use commands::{
    CtrlCmd, Direction, FilesystemTrackRef, OwnerGate, OwnerGateRejection, PlaybackIntent,
    PlaybackIntentAction, TransportCommand, UnifiedQueueSlotRun, WireCommand,
};
#[doc(inline)]
pub use events::{
    AudiobookshelfBookProgressEvent, AudiobookshelfProgressEvent, CtrlEvent, DisconnectReason,
    FilesystemShareRejection, NamedQueueEntry, NamedQueueEvent, PipePlaybackPhase,
    PipePlaybackStatus, PlaybackIntentEvent, PlaybackIntentOutcome, PlaybackIntentRejection,
    QueueOpOutcome, ServiceSetupRejection, SnapclientSetupRejection,
};
#[doc(inline)]
pub use output::{OutputConnection, OutputSelection, OutputState, SessionNowPlaying};
#[doc(inline)]
pub use output_devices::{
    ChoiceSource, OutputChoice, OutputDevicesState, OutputSink, PairedAudioDevice, PipewireReach,
};
#[doc(inline)]
pub use owner_action::OwnerAction;
#[doc(inline)]
pub use protocol::{
    CTRL_CAP_ABS_BOOK_PROGRESS, CTRL_CAP_ABS_BOOK_QUEUE, CTRL_CAP_ABS_PROGRESS, CTRL_CAP_ABS_QUEUE,
    CTRL_CAP_ANSWERED_QUEUE_OPS, CTRL_CAP_AUDIO_ONLY, CTRL_CAP_CONTROL_AUTH,
    CTRL_CAP_EMBY_PERSON_IMAGES, CTRL_CAP_EMBY_SESSION_OUTPUT, CTRL_CAP_FILESYSTEM_QUEUE,
    CTRL_CAP_FILESYSTEM_SHARE, CTRL_CAP_LIFECYCLE_SHUTDOWN, CTRL_CAP_NAMED_QUEUES,
    CTRL_CAP_OUTPUT_DEVICES, CTRL_CAP_OUTPUT_SWITCH, CTRL_CAP_OWNER_ACTION,
    CTRL_CAP_OWNER_QUEUE_SOURCE_UPDATE, CTRL_CAP_PINNED_WINDOW, CTRL_CAP_PLAYBACK_FOLLOWER,
    CTRL_CAP_PLAYBACK_OUTPUT, CTRL_CAP_QUEUE_CREDENTIALS, CTRL_CAP_QUEUE_MOVE_SLOTS,
    CTRL_CAP_QUEUE_REPLACE_START_POSITION, CTRL_CAP_QUEUE_SHUFFLE, CTRL_CAP_QUEUE_STATE,
    CTRL_CAP_REMOTE_FOLLOW, CTRL_CAP_SERVICE_SETUP_ADMIN, CTRL_CAP_SINGLE_GUI_WINDOW,
    CTRL_CAP_SNAPCLIENT_HOST, CTRL_CAP_START_INDEX, CTRL_CAP_STATUS_ONLY, CTRL_CAP_SUBSONIC_QUEUE,
    CTRL_CAP_TWITCH_QUEUE, CTRL_CAP_UNIFIED_QUEUE, CTRL_CAP_WINDOW_VIDEO_HANDOFF,
    CTRL_CAP_WINDOW_VIDEO_ROUTE, CTRL_PROTOCOL_VERSION, PlaybackGeneration, PlaybackRequestId,
    ProgressUpdate, QueueOpId, SWAP_TOKEN_ENV, TransitionSummary, UnifiedQueueSlot,
    UnifiedQueueStateData, slot_id_to_u64,
};
#[doc(inline)]
pub use queue_credential::{QueueCredential, ServiceSecret};
#[doc(inline)]
pub use snapclient_tray::{SnapclientTrayCell, SnapclientTrayState};

mod error;
mod hello;
#[doc(inline)]
pub use error::CtrlError;
#[doc(inline)]
pub use hello::{CtrlCompatibility, CtrlHello, service_queue_capabilities};

/// Build identity of this binary, embedded by the build script: the git
/// short SHA plus `-dirty` when the tree was dirty at build time, or
/// `unknown` when git was unavailable (design D3).
pub const BUILD_ID: &str = env!("BUILD_ID");

pub mod player;
