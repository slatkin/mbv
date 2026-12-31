//! `PlayerEvent` payload corpus: every `PlayerEvent` variant gets a
//! `Player.<variant>` row — including the variants `RemotePlayer`
//! synthesizes itself instead of relaying a ctrl line (plan review note N4:
//! `UnifiedQueueUpdated`, `QueueOpResult`, `RemoteDisconnected`,
//! `EmbyAuthorityTaken`, `DaemonShutdownAnnounced`).

use mbv_ctrl::player::PlayerEvent;
use mbv_ids::ItemId;
use mbv_queue::QueueSlotId;

use super::*;

/// One `PlayerEvent` variant. Every variant gets a `Player.<variant>`
/// fixture row. `Default` exists only so `EventShape::iter()` can
/// construct the payload variant; the expansion discards it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, strum::EnumIter)]
pub(crate) enum PlayerShape {
    #[default]
    Stopped,
    TrackChanged,
    PausedChanged,
    MutedChanged,
    OutputStarted,
    TrackCompleted,
    NextUpThreshold,
    NextUpPlay,
    QueueNextUp,
    UnifiedQueueUpdated,
    QueueOpResult,
    IntroStarted,
    IntroEnded,
    SkipIntroPlay,
    MpvQuit,
    CommandRejected,
    PlaybackIntent,
    PipePlaybackStatus,
    RemoteDisconnected,
    EmbyAuthorityTaken,
    DaemonShutdownAnnounced,
    QueueDesynced,
    AudiobookshelfProgress,
    AudiobookshelfBookProgress,
    PlaybackOutput,
    OutputDevices,
    NamedQueue,
    TogglePinnedWindow,
    SetPinnedWindow,
    WindowVideoCoreRequest,
    WindowVideoCoreStop,
    FocusWindow,
    GuiWindowAlreadyOpen,
    FilesystemTracksShared,
    FilesystemShareRejected,
}

impl PlayerShape {
    /// The fixture-stem name: the Rust variant name. Exhaustive: a new
    /// `PlayerEvent` variant fails this build until its arm and fixture row
    /// exist. (`QueueNextUp`'s wire tag stays `PlaylistNextUp`; fixtures name
    /// Rust variants, design D4.)
    pub(crate) fn name(self) -> &'static str {
        match self {
            PlayerShape::Stopped => "Stopped",
            PlayerShape::TrackChanged => "TrackChanged",
            PlayerShape::PausedChanged => "PausedChanged",
            PlayerShape::MutedChanged => "MutedChanged",
            PlayerShape::OutputStarted => "OutputStarted",
            PlayerShape::TrackCompleted => "TrackCompleted",
            PlayerShape::NextUpThreshold => "NextUpThreshold",
            PlayerShape::NextUpPlay => "NextUpPlay",
            PlayerShape::QueueNextUp => "QueueNextUp",
            PlayerShape::UnifiedQueueUpdated => "UnifiedQueueUpdated",
            PlayerShape::QueueOpResult => "QueueOpResult",
            PlayerShape::IntroStarted => "IntroStarted",
            PlayerShape::IntroEnded => "IntroEnded",
            PlayerShape::SkipIntroPlay => "SkipIntroPlay",
            PlayerShape::MpvQuit => "MpvQuit",
            PlayerShape::CommandRejected => "CommandRejected",
            PlayerShape::PlaybackIntent => "PlaybackIntent",
            PlayerShape::PipePlaybackStatus => "PipePlaybackStatus",
            PlayerShape::RemoteDisconnected => "RemoteDisconnected",
            PlayerShape::EmbyAuthorityTaken => "EmbyAuthorityTaken",
            PlayerShape::DaemonShutdownAnnounced => "DaemonShutdownAnnounced",
            PlayerShape::QueueDesynced => "QueueDesynced",
            PlayerShape::AudiobookshelfProgress => "AudiobookshelfProgress",
            PlayerShape::AudiobookshelfBookProgress => "AudiobookshelfBookProgress",
            PlayerShape::PlaybackOutput => "PlaybackOutput",
            PlayerShape::OutputDevices => "OutputDevices",
            PlayerShape::NamedQueue => "NamedQueue",
            PlayerShape::TogglePinnedWindow => "TogglePinnedWindow",
            PlayerShape::SetPinnedWindow => "SetPinnedWindow",
            PlayerShape::WindowVideoCoreRequest => "WindowVideoCoreRequest",
            PlayerShape::WindowVideoCoreStop => "WindowVideoCoreStop",
            PlayerShape::FocusWindow => "FocusWindow",
            PlayerShape::GuiWindowAlreadyOpen => "GuiWindowAlreadyOpen",
            PlayerShape::FilesystemTracksShared => "FilesystemTracksShared",
            PlayerShape::FilesystemShareRejected => "FilesystemShareRejected",
        }
    }

    /// The canonical `PlayerEvent` for one variant, with fixed literals.
    pub(crate) fn build(self) -> PlayerEvent {
        match self {
            PlayerShape::Stopped => PlayerEvent::Stopped {
                slot_id: Some(QueueSlotId::from_raw(1)),
                run_identity: GENERATION,
                position_ticks: POSITION_TICKS,
                played: false,
                consume: false,
                error: None,
            },
            PlayerShape::TrackChanged => PlayerEvent::TrackChanged {
                slot_id: QueueSlotId::from_raw(2),
                transition: None,
            },
            PlayerShape::PausedChanged => PlayerEvent::PausedChanged(true),
            PlayerShape::MutedChanged => PlayerEvent::MutedChanged(true),
            PlayerShape::OutputStarted => PlayerEvent::OutputStarted,
            PlayerShape::TrackCompleted => PlayerEvent::TrackCompleted {
                slot_id: QueueSlotId::from_raw(1),
                run_identity: GENERATION,
                position_ticks: POSITION_TICKS,
                played: true,
                consume: false,
            },
            PlayerShape::NextUpThreshold => PlayerEvent::NextUpThreshold {
                series_id: ItemId::new(EMBY_SERIES_ID),
                season: 1,
                episode: 2,
            },
            PlayerShape::NextUpPlay => PlayerEvent::NextUpPlay,
            PlayerShape::QueueNextUp => PlayerEvent::QueueNextUp { next_idx: 2 },
            PlayerShape::UnifiedQueueUpdated => {
                PlayerEvent::UnifiedQueueUpdated(Box::new(unified_queue_state()))
            }
            PlayerShape::QueueOpResult => PlayerEvent::QueueOpResult {
                op: QueueOpId(41),
                outcome: QueueOpOutcome::Rejected(QUEUE_OP_REJECTED_MESSAGE.to_owned()),
            },
            PlayerShape::IntroStarted => PlayerEvent::IntroStarted {
                intro_end_ticks: INTRO_END_TICKS,
            },
            PlayerShape::IntroEnded => PlayerEvent::IntroEnded,
            PlayerShape::SkipIntroPlay => PlayerEvent::SkipIntroPlay,
            PlayerShape::MpvQuit => PlayerEvent::MpvQuit,
            PlayerShape::CommandRejected => {
                PlayerEvent::CommandRejected(COMMAND_REJECTED_MESSAGE.to_owned())
            }
            PlayerShape::PlaybackIntent => PlayerEvent::PlaybackIntent(PlaybackIntentEvent {
                request_id: REQUEST_ID,
                generation: GENERATION,
                outcome: PlaybackIntentOutcome::Accepted,
            }),
            PlayerShape::PipePlaybackStatus => PlayerEvent::PipePlaybackStatus(pipe_status()),
            PlayerShape::RemoteDisconnected => {
                PlayerEvent::RemoteDisconnected(REMOTE_DISCONNECTED_MESSAGE.to_owned())
            }
            PlayerShape::EmbyAuthorityTaken => {
                PlayerEvent::EmbyAuthorityTaken(EMBY_AUTHORITY_TAKEN_MESSAGE.to_owned())
            }
            PlayerShape::DaemonShutdownAnnounced => PlayerEvent::DaemonShutdownAnnounced,
            PlayerShape::QueueDesynced => {
                PlayerEvent::QueueDesynced(QUEUE_DESYNCED_DETAIL.to_owned())
            }
            PlayerShape::AudiobookshelfProgress => {
                PlayerEvent::AudiobookshelfProgress(abs_progress_event())
            }
            PlayerShape::AudiobookshelfBookProgress => {
                PlayerEvent::AudiobookshelfBookProgress(abs_book_progress_event())
            }
            PlayerShape::PlaybackOutput => PlayerEvent::PlaybackOutput(OutputState::Local),
            PlayerShape::OutputDevices => PlayerEvent::OutputDevices(output_devices_state()),
            PlayerShape::TogglePinnedWindow => PlayerEvent::TogglePinnedWindow,
            PlayerShape::SetPinnedWindow => PlayerEvent::SetPinnedWindow { pinned: true },
            PlayerShape::WindowVideoCoreRequest => PlayerEvent::WindowVideoCoreRequest {
                run: WINDOW_VIDEO_RUN,
                socket_path: WINDOW_VIDEO_SOCKET_PATH.to_owned(),
                options: vec!["--no-config".to_owned(), "--vo=gpu".to_owned()],
            },
            PlayerShape::WindowVideoCoreStop => PlayerEvent::WindowVideoCoreStop {
                run: WINDOW_VIDEO_RUN,
            },
            PlayerShape::FocusWindow => PlayerEvent::FocusWindow {
                activation_token: Some(ACTIVATION_TOKEN.to_owned()),
            },
            PlayerShape::GuiWindowAlreadyOpen => PlayerEvent::GuiWindowAlreadyOpen,
            PlayerShape::FilesystemTracksShared => PlayerEvent::FilesystemTracksShared {
                op: REQUEST_ID,
                shares: vec![filesystem_share()],
            },
            PlayerShape::FilesystemShareRejected => PlayerEvent::FilesystemShareRejected {
                op: REQUEST_ID,
                library: FILESYSTEM_LIBRARY.to_owned(),
                path: FILESYSTEM_PATH.to_owned(),
                reason: mbv_ctrl::FilesystemShareRejection::LibraryNotAdded,
            },
            PlayerShape::NamedQueue => PlayerEvent::NamedQueue(mbv_ctrl::NamedQueueEvent::List {
                queues: named_queue_entries(),
                current: named_queue_id(),
            }),
        }
    }
}

/// Exhaustive variant match over `PlayerEvent` with NO wildcard arm: a new
/// variant fails this build until its arm and fixture row exist.
pub(crate) fn shape_of(event: &PlayerEvent) -> PlayerShape {
    match event {
        PlayerEvent::Stopped { .. } => PlayerShape::Stopped,
        PlayerEvent::TrackChanged { .. } => PlayerShape::TrackChanged,
        PlayerEvent::PausedChanged(_) => PlayerShape::PausedChanged,
        PlayerEvent::MutedChanged(_) => PlayerShape::MutedChanged,
        PlayerEvent::OutputStarted => PlayerShape::OutputStarted,
        PlayerEvent::TrackCompleted { .. } => PlayerShape::TrackCompleted,
        PlayerEvent::NextUpThreshold { .. } => PlayerShape::NextUpThreshold,
        PlayerEvent::NextUpPlay => PlayerShape::NextUpPlay,
        PlayerEvent::QueueNextUp { .. } => PlayerShape::QueueNextUp,
        PlayerEvent::UnifiedQueueUpdated(_) => PlayerShape::UnifiedQueueUpdated,
        PlayerEvent::QueueOpResult { .. } => PlayerShape::QueueOpResult,
        PlayerEvent::IntroStarted { .. } => PlayerShape::IntroStarted,
        PlayerEvent::IntroEnded => PlayerShape::IntroEnded,
        PlayerEvent::SkipIntroPlay => PlayerShape::SkipIntroPlay,
        PlayerEvent::MpvQuit => PlayerShape::MpvQuit,
        PlayerEvent::CommandRejected(_) => PlayerShape::CommandRejected,
        PlayerEvent::PlaybackIntent(_) => PlayerShape::PlaybackIntent,
        PlayerEvent::PipePlaybackStatus(_) => PlayerShape::PipePlaybackStatus,
        PlayerEvent::RemoteDisconnected(_) => PlayerShape::RemoteDisconnected,
        PlayerEvent::EmbyAuthorityTaken(_) => PlayerShape::EmbyAuthorityTaken,
        PlayerEvent::DaemonShutdownAnnounced => PlayerShape::DaemonShutdownAnnounced,
        PlayerEvent::QueueDesynced(_) => PlayerShape::QueueDesynced,
        PlayerEvent::AudiobookshelfProgress(_) => PlayerShape::AudiobookshelfProgress,
        PlayerEvent::AudiobookshelfBookProgress(_) => PlayerShape::AudiobookshelfBookProgress,
        PlayerEvent::PlaybackOutput(_) => PlayerShape::PlaybackOutput,
        PlayerEvent::OutputDevices(_) => PlayerShape::OutputDevices,
        PlayerEvent::NamedQueue(_) => PlayerShape::NamedQueue,
        PlayerEvent::TogglePinnedWindow => PlayerShape::TogglePinnedWindow,
        PlayerEvent::SetPinnedWindow { .. } => PlayerShape::SetPinnedWindow,
        PlayerEvent::WindowVideoCoreRequest { .. } => PlayerShape::WindowVideoCoreRequest,
        PlayerEvent::WindowVideoCoreStop { .. } => PlayerShape::WindowVideoCoreStop,
        PlayerEvent::FocusWindow { .. } => PlayerShape::FocusWindow,
        PlayerEvent::GuiWindowAlreadyOpen => PlayerShape::GuiWindowAlreadyOpen,
        PlayerEvent::FilesystemTracksShared { .. } => PlayerShape::FilesystemTracksShared,
        PlayerEvent::FilesystemShareRejected { .. } => PlayerShape::FilesystemShareRejected,
    }
}
