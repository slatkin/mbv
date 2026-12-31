use super::*;

// External crate imports needed across test files
use mbv_config::{Config, StayAliveQueueState};
use mbv_core::service_runtime::SetupGeneration;
use mbv_ctrl::DisconnectReason;
use mbv_ctrl::player::{PlayerCommand, PlayerEvent, PlayerStatus, SubtitlePrefs};
use mbv_ctrl::{
    CtrlCmd, CtrlEvent, CtrlHello, PlaybackIntent, PlaybackIntentAction, PlaybackIntentOutcome,
    WireCommand,
};
use mbv_emby::EmbyClient;
use mbv_emby_model::EmbyItem;
use mbv_net::mock_http::MockHttp;
use mbv_net::stream::SocketStream;
use mbv_player::{
    AudiobookshelfBookProgressUpdate, AudiobookshelfProgressUpdate, PlaybackEnd, Player,
    PlayerOwnerState,
};
use mbv_queue::QueueSource;
use mbv_queue::{
    AudiobookshelfBookQueueItem, AudiobookshelfQueueItem, FeedEntry, PlaybackQueue, QueueItem,
};
use mbv_ws::WsEvent;
use rstest::rstest;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

// Daemon module items used across test files (from the old shared `use super::*;` scope)
use crate::{
    AudiobookshelfOwnerContext, AuthorityHolder, CtrlClients, CtrlContext, CtrlTransport,
    DaemonEvent, DaemonLoop, DaemonPlayerOwner, LoopFlow, PlaybackIntentState, SharedQueueState,
    StartupQueues, apply_audiobookshelf_book_progress, apply_audiobookshelf_progress,
    apply_audiobookshelf_progress_refresh, apply_queue_enriched, apply_stopped_observation,
    apply_track_completed_observation, audio_only_rejection, broadcast, handle_ctrl_for_role,
    handle_ws, restored_state_at, take_authority_for_emby_remote,
};

mod basic;
// Re-export helper functions from basic so all test modules can use them
pub(super) use basic::{
    abs_credential, admission, cold_player, connect_client, emby_qi, empty_queue, filesystem_qi,
    holder_connected, item, recv_event, revision_mint, shared_filesystem_qi, shared_queue_state,
    subsonic_credential, subsonic_qi, test_clients, twitch_qi, video_feed_qi,
};

mod abs_queue;
mod audio_only;
mod ctrl_auth;
mod feed;
mod gui_window;
mod playback_intent;
mod service_independent;
mod subsonic_queue;
// Re-export helper from abs_queue
pub use abs_queue::abs_qi;

mod abs_queue_progress;
// Re-export helper from abs_queue_progress
pub use abs_queue_progress::book_qi;
mod queue_ops;
// Re-export helper from queue_ops
pub use queue_ops::owner_with;

mod cast_feed_events;
mod cast_filesystem;
mod cast_handoff;
mod cast_output;
mod cast_playback;
mod cast_progress;
mod cast_resolve;
mod cast_status;
mod embedded;
mod emby_session_end;
mod emby_session_handoff;
mod emby_session_load;
mod emby_session_output;
mod emby_session_status;
mod emby_session_support;
mod emby_session_transport;
mod filesystem_admission;
mod filesystem_queue;
mod filesystem_share_command;
mod r#loop;
mod named_queues;
mod output_devices;
mod output_devices_control;
mod queue_credentials;
mod remote_follow;
mod snapclient_setup;
mod stop_release;
mod window_video_route;
