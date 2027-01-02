//! The mbv Client core.
//!
//! One core answers for both mbv Clients: the terminal Client (`mbv`) and the
//! GUI Client (`mbv-gui`). It holds the Client-side Owner link, the Service
//! setup and queue authority, playback dispatch, and the keyboard routing that
//! both Clients share. It names no terminal or window toolkit, so neither
//! Client's dependencies reach the other's.
//!
//! The Clients are separate crates: `mbv-tui` and `mbv-gui` each depend on
//! this crate and on neither the other. The root manifest is a virtual
//! workspace with no package (`2-split-tui-gui-clients` design D1).

mod app;
/// The one required-field check the Settings forms share (change
/// `per-source-settings-pages`, design D11): the fields' rules, the refusal a
/// submit answers with, and the check the Emby, Audiobookshelf, Snapcast, and
/// Feed forms run first. Public because the GUI's Feed form runs it too.
pub mod forms;

pub use self::app::{
    App, AppCommand, AppEventSender, AttachedTargetKind, AudioOutputAvailability, CardImageDrain,
    ClientLifecycle, Command, DeadlineReport, EventOrigin, EventReport, FooterPill, HomeContent,
    HomeEventDrain, NavigationIntent, NowPlayingMediaKind, OverlayFocus, PanelIntent, PlayOrigin,
    PlaybackIntent, PlaybackTargetChoice, PlayerEventDrain, QueueCardArtwork, QueueEndOffsets,
    QueueFooterProjection, QueuePlaybackProjection, QueueSummaryProjection, QueueSurfaceProjection,
    RemoteControlTarget, RouterNow, RouterOutcome, RouterOverlayState, RouterPlaybackState,
    RouterSnapshot, ShellCommand, SnapcastMoveTarget, StartupWorkerDrain, StatusBarProjection,
    StreamControlCommand, TrackChip, TrackChips, TrackChoice, VisualIntent, WindowFocusRequest,
    WindowVideoCoreRequest,
};

/// The rest of the core's own names a Client uses: the events both Clients
/// drain, the paging and signal facts, and the helpers the root modules call.
pub use self::app::{
    BrowseEvent, IDLE_VOLUME_MAX, LibEvent, LocalPlaybackTarget, ModelContentEvent, MusicEvent,
    OpdsReaderBook, OpdsReadingPosition, PAGE_SIZE, QUIT_REQUESTED, SeriesEvent, SidebarId,
    StaleInsert, install_signal_handlers, open_url, start_quit_watchdog,
};

pub use self::app::config::{Config, load_config};
pub use self::app::owner_link::{
    ACTIVATION_TOKEN_ENV, OwnerStartOptions, OwnerState, attach_owner,
    exclusive_owner_refusal_text, find_owner, owner_program, refusal_text, start_owner,
};

/// The capabilities a Client builds at attach time and `attach_owner` takes
/// in place of a Client kind (design D6a of `decouple-client-core`). A
/// Client outside the core names them here.
pub use self::app::state::client_capabilities::{ClientCapabilities, ClientCapability};

/// The parked `App` a Client wrapper moves out of position while it holds the
/// live one in its own core (design D4a of `decouple-client-core`). A stub
/// construction with no live Owner, Service, or player event, so the wrapper
/// drops it as soon as the real `App` comes back.
pub use self::app::handoff_app;

pub use self::app::LibraryFetchEvent;

/// The shared Music flow's group album fetch (add-subsonic-service row 3.3):
/// the paged listing the core fetches, and the landing rule a Client's store
/// applies to the rows that arrive or to the list it already holds.
pub use self::app::music::fetch::{
    GroupAlbumsLanding, fetch_all_pages, music_group_albums_landing,
};

/// Why a Music listing fetch failed (add-subsonic-service design D2): the
/// Service's own error under the one result the group album fetch reports.
pub use self::app::music::MusicFetchError;
pub use self::app::music::filesystem::this_machine as filesystem_this_machine;
/// The rename-name validity check the disk seam, the core, and the GUI Client
/// share (change `filesystem-item-rename-delete`): one rule, so a refused name
/// behaves the same on every surface.
pub use mbv_filesystem::rename_name_invalid;

pub use self::app::dispatch::library::group::{GroupMember, GroupVerb};
/// The Music target a Client's play or enqueue addresses (add-subsonic-service
/// row 3.5, design D12): albums by id, or a resolved track sequence with its
/// start slot, always inside the `MusicLibraryRef` the intent takes.
pub use self::app::music::intents::MusicTarget;

/// The core modules a Client reaches by their own path. The crate root
/// re-exports them so that a Client names one crate for the whole core, and the
/// move changes only paths (design D4c).
pub use self::app::{config, dispatch, input, open_token, owner_link};
pub use self::app::{queue_playback_projection, state};

#[doc(hidden)]
pub use self::app::LinkId;
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
pub use self::app::state::link_events::LinkEventSender;
/// The connect, session-load, and URL-open overrides a dependent Client's
/// tests install (design D4e): the core reads them, and a Client's test target
/// enables the `test` feature to name them.
#[cfg(any(test, feature = "test"))]
pub use self::app::test_seams;
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
pub use self::app::test_seams::{
    DAEMON_ROUTE_CONNECT_OVERRIDE, DAEMON_ROUTE_CONNECT_TEST_LOCK, DIRECT_CONNECT_OVERRIDE,
    DIRECT_CONNECT_TEST_LOCK, OPEN_URL_OVERRIDE, OPEN_URL_TEST_LOCK, SESSIONS_LOAD_OVERRIDE,
};
/// The core's own fixtures and test-trait prelude (`2-split-tui-gui-clients`
/// design D4e): a Client's tests name `mbv_client_core::tests` exactly as the
/// one-crate tests named `crate::app::tests`. The `test` feature alone makes it
/// reachable, so a shipped build has no such path.
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
pub use self::app::tests;
/// The whole-`App` fixtures two Clients' tests share (`2-split-tui-gui-clients`
/// design D4b rule 5): the stub Owner constructions, the queue shapes a menu or
/// transport test reads, and the Named-queue fixtures whose queue list and op
/// answers both Clients' tests drive.
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
pub use self::app::{
    SeededAbsBook, app_with_adopted_named_queues, app_with_connected_peer,
    card_cache_key_for_id_for_test, close_initial_services, current, emby_unified_state,
    inject_local_events, install_test_emby, key_chord_for_test, live_owner_channel, make_app_stub,
    make_audio_items, make_audio_only_remote_app_stub_with_cmd_rx, make_items,
    make_local_daemon_app_stub, make_local_daemon_app_stub_with_cmd_rx,
    make_local_daemon_app_stub_with_cmd_rx_and_compat, make_remote_app_stub,
    make_remote_app_stub_at_index, make_remote_app_stub_with_cmd_rx, named_queue_list, op_answer,
    push_movies_library_for_test, queue_card_cache_key_for_test, queue_target_for_test,
    remote_stub_config, resting, resting_snapshot, seed_queue_row_menu_rows_for_test,
    seed_queue_shuffle_owner_for_test, test_source,
};
/// The stub fixtures the TUI Client's and the GUI's tests share: the Emby
/// movie library a Service-seam leak would mutate, the card cache keys the
/// shell seeds a cached image under, and the entries the GUI queue row menu
/// opens with.
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
pub use self::app::{
    set_cast_receivers_for_test, set_subtitle_tracks_for_test, stub_app_for_gui_client,
    stub_app_with_cached_emby_client, stub_app_with_cast_target,
    stub_app_with_completed_emby_startup, stub_app_with_completed_emby_startup_and_contents,
    stub_app_with_local_daemon_events, stub_app_with_pending_settings_save,
    stub_app_with_playing_items, stub_app_with_playing_queue, stub_app_with_prefix_and_toast,
    stub_app_with_queue, stub_app_with_queue_and_cmd_rx, stub_app_with_rebound_quit,
    stub_app_with_running_emby_setup_form, stub_app_with_track_choices,
    stub_app_with_unsaved_queue, transport_client_capabilities,
};
