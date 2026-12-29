//! Player-owner runtime shared by `mbvd` and the TUI in-process.
//!
//! The daemon event loop, ctrl server, owner queue handling, queue persistence, and
//! Service reconciliation live here. Playback runs in `mbv-player` and desktop surfaces
//! in `mbv-desktop`. `mbvd` itself is a headless server daemon with no tray, pinned
//! panel, or Client functionality. MPRIS lives in the Local process and only in the Owner
//! process: it holds `org.mpris.MediaPlayer2.mbv` for its own playback for its lifetime, and
//! `org.mpris.MediaPlayer2.mbv.remote` for the Player owner it follows (design D2). No Client
//! publishes MPRIS: a Client names the owner it follows with the `FollowRemoteOwner` command.
//! The tray lives in the Local process too.

pub(crate) mod ctrl;
#[doc(inline)]
pub use ctrl::CtrlTransport;
pub(crate) use ctrl::{
    AuthorityHolder, ClientRegistry, CtrlClientId, CtrlClients, CtrlSender, QueueTransport,
    send_to, serialize_ctrl_event, take_authority_for_emby_remote,
};
#[cfg(test)]
pub(crate) use ctrl::{CtrlOutbound, FilesystemQueueTransport, SubsonicQueueTransport};
pub mod window_video;

mod connection_limit;
mod context;
mod error;
mod local_outputs;
mod owner_settings;
#[doc(inline)]
pub use context::{
    AudiobookshelfOwnerContext, DaemonRole, DaemonStartupContext, EmbyOwnerContext,
    SubsonicOwnerContext,
};
#[doc(inline)]
pub use error::{DaemonLibError, LocalStartupError};
mod filesystem_share;
#[doc(inline)]
pub use filesystem_share::{
    ShareError, ShareRefusal, ShareRefusalReason, ShareRegistry, ShareTrack,
};
#[cfg(test)]
pub(crate) use owner_settings::OwnerSettings;
pub(crate) use owner_settings::OwnerSettingsReader;
mod core;
mod runtime_hooks;
#[doc(inline)]
pub use crate::runtime_hooks::{
    DaemonArtworkHandle, DaemonPlayerHandle, DaemonRuntimeHooks, LaunchFlavor, LocalOutputHooks,
    OutputDeviceHost,
};
#[cfg(test)]
pub(crate) use core::PlaybackIntentState;
pub(crate) use core::{
    DaemonEvent, DaemonOwnerContext, DaemonPlayerOwner, QueuePersistenceRequest, SharedQueueState,
    audio_only_rejection, broadcast, dispatch_slot_jump, expire_and_redispatch, named_queues_state,
    reset_slot_jumps, settle_and_redispatch, submit_queue_slots_for_replace,
};
mod cast;
#[doc(inline)]
pub use cast::{
    CastConnectOutcome, CastConnectRequest, CastConnector, CastOwnerEvent, local_cast_connector,
};
mod cast_resolve;
mod emby_session;
mod output;
#[doc(inline)]
pub use cast_resolve::{
    AbsCastContext, CastProgressTarget, CastResolveContext, CastSource, FilesystemCastShare,
    SubsonicCastContext, Uncastable, prepare_cast_source, spawn_cast_resolve,
};
mod owner_lock;
#[doc(inline)]
pub use owner_lock::{
    LockGuard, OwnerLockError, Resolution, SignalOwnerError, lock_pid_file, locked_owner_pid,
    pid_file, resolve, signal_owner, socket_path, try_lock, write_pid,
};
mod core_ctrl_spawn;
#[doc(inline)]
pub use core_ctrl_spawn::decode_ctrl_cmd;
pub(crate) use core_ctrl_spawn::{AcceptedCtrl, DaemonHelloCaps, spawn_ctrl_client};
mod step;
pub(crate) use step::next_up_slot;
mod run_shutdown;
pub(crate) use run_shutdown::setup_shutdown_signal;
#[doc(inline)]
pub use run_shutdown::{DaemonShutdown, block_shutdown_signal};
mod run;
pub(crate) use run::{
    ConsumePolicy, apply_queue_enriched, apply_stopped_observation,
    apply_track_completed_observation, record_completed_slot,
};
#[cfg(test)]
pub(crate) use run::{
    StartupQueues, daemon_player, forward_merged_event_sources, restored_state_at, run_daemon_loop,
};
#[doc(inline)]
pub use run::{run_embedded, run_local_with_options, run_with_options};
mod event_loop;
pub(crate) use event_loop::{DaemonLoop, LoopFlow, OpenLaunchState, PendingOpenToken, TrayState};
mod audiobookshelf;
pub(crate) use audiobookshelf::{
    apply_audiobookshelf_book_progress, apply_audiobookshelf_progress,
    apply_audiobookshelf_progress_refresh, install_daemon_audiobookshelf_context,
};
mod subsonic;
pub(crate) use subsonic::install_daemon_subsonic_context;
mod control;
mod output_devices_control;
pub(crate) mod snapclient;
pub(crate) use control::{
    CtrlContext, finish_queue_command, handle_ctrl_for_role, owner_admin_transport_allowed,
    play_resolved_items, start_queue_enrichment,
};
mod control_queue;
#[cfg(test)]
pub(crate) use control_queue::{
    DaemonAdmission, OwnerServices, daemon_admits, unified_queue_state_for_peer,
};
pub(crate) use control_queue::{
    broadcast_queue_state, persist_stay_alive_owner_queue, project_queue_state,
    stay_alive_owner_queue_snapshot,
};
mod queue_credentials;
pub(crate) use queue_credentials::{
    CredentialEdit, QueueCredentials, ServiceRuntimes, candidate_credentials,
    prune_credentials_to_queue, rejected_credential_report, send_credential_rejection,
};
mod ws;
pub(crate) use ws::handle_ws;
mod reconciliation;
#[doc(inline)]
pub use reconciliation::{
    ABS_REPLACEMENT_FINALIZE_HARD_BOUND, EMBY_REPLACEMENT_FINALIZE_HARD_BOUND,
};
pub(crate) use reconciliation::{
    AudiobookshelfRuntimeValues, SubsonicRuntimeValues, drop_audiobookshelf_runtime,
    drop_subsonic_runtime, install_audiobookshelf_runtime, install_subsonic_runtime,
    reconcile_filesystem_share, reconcile_packaged_audiobookshelf, reconcile_packaged_emby,
    reconcile_packaged_subsonic,
};

#[cfg(test)]
mod tests;
