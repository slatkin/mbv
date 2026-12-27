use super::{App, detached_socket_rx};
use crate::app::state::bootstrap::{LocalDaemonBootstrap, bootstrap_legacy_queue};
use crate::app::state::queue_view::QueueView;
use crate::app::state::service_runtime::{
    AudiobookshelfRuntime, EmbyRuntime, OpdsRuntime, SubsonicRuntime,
};
use crate::app::{AppInit, bootstrap_unified_queue};
use mbv_ctrl::player::PlayerEvent;
use mbv_emby::EmbyClient;
use mbv_player::PlayerProxy;
use mbv_remote_player::DaemonEndpoint;
use std::sync::{Arc, Mutex, mpsc};

/// Start MPRIS against the daemon's `RemotePlayer` (#175, previously done in
/// `main.rs::run_remote_app` before the constructor ran). Moved here so App
/// owns the resulting handle and can `rebind` it later if
/// `switch_to_direct_remote` / `restore_local_mode` swap which target owns
/// playback. Each closure gets its own cheap `RemotePlayer` clone (shared
/// connection state), so MPRIS reads status and the disconnect signal
/// through behavior, never through shared-state handles.
///
/// The publishing rule (owner-mpris-fallback design D3) reads the attached
/// endpoint: a Client attached to the local Owner holds no name, because the
/// Owner holds `org.mpris.MediaPlayer2.mbv` for its lifetime. A Client that
/// controls a remote Player owner claims
/// `org.mpris.MediaPlayer2.mbv.instance<pid>` while the local Owner is not
/// playing. A freshly constructed Client has no suspended local link yet, so
/// its local status counts as not `Playing`; every later change of attachment
/// rebinds the rule (`rebind_mpris_to_current_player`).
///
/// Test builds leave `mpris` unset (`build()` initializes it to None):
/// `mpris::start` serves a D-Bus connection from a thread with no shutdown
/// path -- leaked into every test process that constructs a remote App, where
/// process teardown races it (issue #757). Tests leave `mpris` unset.
#[cfg(not(any(test, feature = "test")))]
fn start_mpris(
    remote: &mbv_remote_player::RemotePlayer,
    endpoint: &DaemonEndpoint,
) -> mbv_desktop::mpris::MprisHandle {
    let status_remote = remote.clone();
    let send_remote = remote.clone();
    let disconnect_remote = remote.clone();
    let endpoint_is_local = endpoint.is_local();
    mbv_desktop::mpris::start(
        move || status_remote.status_snapshot(),
        move |transport| send_remote.send_transport(transport),
        Some(move || disconnect_remote.is_disconnected()),
        move || mbv_desktop::mpris::client_publishes(endpoint_is_local, None),
        mbv_config::image_disk_cache_path,
    )
}

/// The daemon-side queue snapshot an attaching session seeds its queue
/// link, local-daemon bootstrap, and queue tabs from.
struct RemoteSnapshot {
    unified_state: Option<mbv_ctrl::UnifiedQueueStateData>,
}

impl RemoteSnapshot {
    fn take(remote: &mbv_remote_player::RemotePlayer) -> Self {
        Self {
            unified_state: remote.unified_queue_state(),
        }
    }

    /// The legacy/unified bootstrap a local-daemon attach replays through
    /// `App::build`.
    fn local_bootstrap(&self) -> LocalDaemonBootstrap {
        self.unified_state
            .as_ref()
            .map_or_else(bootstrap_legacy_queue, bootstrap_unified_queue)
    }

    /// The queue tabs the session mounts: one unified tab for a local
    /// daemon, separate local/remote tabs for a network daemon.
    fn tabs(
        self,
        is_local: bool,
        local_daemon_bootstrap: Option<&LocalDaemonBootstrap>,
    ) -> (QueueView, Option<QueueView>) {
        if is_local {
            // Local daemon: one unified queue, exactly like plain local
            // playback — no separate remote_view, no link pill.
            (
                local_daemon_bootstrap.as_ref().unwrap().local_view.clone(),
                None,
            )
        } else {
            // Remote/network daemon: keep a separate remote queue so the
            // user can browse locally while the daemon plays elsewhere.
            (
                QueueView::default(),
                Some(
                    self.unified_state
                        .map_or_else(QueueView::default, |state| QueueView::from_snapshot(&state)),
                ),
            )
        }
    }
}

/// The Remote Services whose startup runs at launch: the ones that hold both a
/// saved setup and the credential that authenticates it.
#[derive(Clone, Copy)]
struct StartupPlan {
    audiobookshelf: bool,
    subsonic: bool,
    opds: bool,
}

/// The service runtimes and launch-startup facts a remote or attaching session
/// starts from: the Emby runtime is ready when a concrete client exists, idle
/// otherwise; the Audiobookshelf, Subsonic, and OPDS startup requests are armed
/// after `build`, once the runtimes' generations exist.
struct RemoteServices {
    emby_runtime: EmbyRuntime,
    audiobookshelf_runtime: AudiobookshelfRuntime,
    subsonic_runtime: SubsonicRuntime,
    opds_runtime: OpdsRuntime,
    startup: StartupPlan,
}

fn remote_services(
    app_config: &crate::app::config::Config,
    client_arc: Option<&Arc<Mutex<EmbyClient>>>,
) -> RemoteServices {
    let emby_configured = app_config.emby_setup.is_some();
    let emby_credential_present =
        mbv_config::load_service_secret(mbv_queue::ServiceKind::Emby).is_some();
    let audiobookshelf_configured = app_config.audiobookshelf_setup.is_some();
    let audiobookshelf_credential_present =
        mbv_config::load_service_secret(mbv_queue::ServiceKind::Audiobookshelf).is_some();
    let subsonic_configured = app_config.subsonic_setup.is_some();
    let subsonic_credential_present =
        mbv_config::load_service_secret(mbv_queue::ServiceKind::Subsonic).is_some();
    let opds_configured = app_config.opds_setup.is_some();
    let opds_credential_present = mbv_config::load_opds_secret().is_some();
    let emby_runtime = client_arc.map_or_else(
        || EmbyRuntime::with_credential(emby_configured, emby_credential_present),
        |client| EmbyRuntime::ready(std::sync::Arc::clone(client)),
    );
    let audiobookshelf_runtime = AudiobookshelfRuntime::with_credential(
        audiobookshelf_configured,
        audiobookshelf_credential_present,
    );
    let subsonic_runtime =
        SubsonicRuntime::with_credential(subsonic_configured, subsonic_credential_present);
    let opds_runtime = OpdsRuntime::with_credential(opds_configured, opds_credential_present);
    RemoteServices {
        emby_runtime,
        audiobookshelf_runtime,
        subsonic_runtime,
        opds_runtime,
        startup: StartupPlan {
            audiobookshelf: audiobookshelf_configured && audiobookshelf_credential_present,
            subsonic: subsonic_configured && subsonic_credential_present,
            opds: opds_configured && opds_credential_present,
        },
    }
}

fn initialize_service_startup(
    app: &mut App,
    startup: StartupPlan,
    emby_configured_without_client: bool,
    should_open_services: bool,
) {
    let config = app.config.lock().unwrap().clone();
    app.setup.emby_startup_request = emby_configured_without_client.then_some(
        crate::app::state::service_setup::StartupRequest {
            config: config.clone(),
            generation: app.emby_runtime.generation(),
        },
    );
    app.setup.audiobookshelf_startup_request =
        startup
            .audiobookshelf
            .then_some(crate::app::state::service_setup::StartupRequest {
                config: config.clone(),
                generation: app.audiobookshelf_runtime.generation(),
            });
    app.setup.subsonic_startup_request =
        startup
            .subsonic
            .then_some(crate::app::state::service_setup::StartupRequest {
                config: config.clone(),
                generation: app.subsonic_runtime.generation(),
            });
    app.setup.opds_startup_request =
        startup
            .opds
            .then_some(crate::app::state::service_setup::StartupRequest {
                config,
                generation: app.opds_runtime.generation(),
            });
    if should_open_services {
        app.open_services_settings();
    }
}

impl App {
    /// `endpoint` is the daemon endpoint the remote player is connected to.
    /// The endpoint's `is_local()` distinguishes local-daemon attach
    /// (`DaemonEndpoint::Local`) from a genuinely remote daemon:
    /// - `Local`: behaves like a plain local session — one unified queue,
    ///   normal queue-state persistence — the only difference is that the
    ///   daemon owns mpv instead of an in-process `Player`.
    /// - `Tcp`/`Unix`: a separate `remote_view` is kept so the user
    ///   can browse locally while a daemon elsewhere plays something else.
    ///   The shown queue follows the connection (ADR 0034): the peer link
    ///   while it is attached, the Local link otherwise.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn new_remote_with_config(
        client: EmbyClient,
        remote: mbv_remote_player::RemotePlayer,
        player_rx: mpsc::Receiver<PlayerEvent>,
        endpoint: &DaemonEndpoint,
        config: crate::app::config::Config,
    ) -> Self {
        Self::new_remote_optional_with_config(
            Some(client),
            remote,
            player_rx,
            endpoint,
            config,
            mbv_images::ImageDecode::Pixels,
            crate::app::state::client_capabilities::ClientCapabilities::empty(),
        )
    }

    /// The remote App a Client attaches with. `image_decode` is the Client's
    /// image setting (design D14): the TUI keeps pixels, the GUI keeps source.
    /// `capabilities` are recorded before launch auto-reconnect so a restored
    /// peer connection selects the peer queue entry instead of leaving
    /// `shown_entry` unset for the local Owner's first `NamedQueueList` to
    /// claim.
    #[must_use]
    pub(in crate::app) fn new_remote_optional_with_config(
        client: Option<EmbyClient>,
        remote: mbv_remote_player::RemotePlayer,
        player_rx: mpsc::Receiver<PlayerEvent>,
        endpoint: &DaemonEndpoint,
        app_config: crate::app::config::Config,
        image_decode: mbv_images::ImageDecode,
        capabilities: crate::app::state::client_capabilities::ClientCapabilities,
    ) -> Self {
        let (_, ws_rx) = mpsc::channel::<mbv_ws::WsEvent>();
        let (_, transport_rx) = mpsc::channel::<mbv_ctrl::TransportCommand>();
        let (card_image_tx, card_image_rx) =
            mpsc::channel::<(String, mbv_images::ImageFetchOutcome)>();
        let channels = crate::app::state::runtime_channels::RuntimeChannels::new();
        let ui_config = crate::app::config::load_ui_config().unwrap_or_default();
        let hidden_libraries = app_config.hidden_libraries.clone();
        let library_routes = app_config.library_routes.clone();
        let music_levels = app_config.music_levels.clone();
        let always_play_next = app_config.always_play_next;
        let emby_configured_without_client = client.is_none() && app_config.emby_setup.is_some();
        let should_open_services =
            crate::app::dispatch::session::service_startup::should_open_services(&app_config);
        let system_notifications = app_config.system_notifications;
        let snapcast_configured = app_config.snapcast_setup.is_some();
        // Both side effects below touch real system state, so test builds
        // must never run them (issue #757): the eviction thread scans and
        // prunes the user's real image-cache dir, and `mpris::start` serves a
        // D-Bus connection on the real session bus from a thread that has no
        // shutdown path -- leaked into every test process that constructs a
        // remote App, where process teardown races it.
        #[cfg(not(any(test, feature = "test")))]
        mbv_config::evict_old_image_cache();
        // EmbyClient retains this snapshot only for constructing Emby API
        // requests. App general state owns the independent application copy;
        // it is never synchronized back into this concrete API boundary.
        let client_arc = client.map(|client| Arc::new(Mutex::new(client)));
        let services = remote_services(&app_config, client_arc.as_ref());
        let config = Arc::new(Mutex::new(app_config));
        let snapshot = RemoteSnapshot::take(&remote);
        let local_daemon_bootstrap = endpoint.is_local().then(|| snapshot.local_bootstrap());
        #[cfg(not(any(test, feature = "test")))]
        let mpris_handle = Some(start_mpris(&remote, endpoint));
        #[cfg(any(test, feature = "test"))]
        let mpris_handle = None;
        let player = PlayerProxy::from_remote(remote, always_play_next);
        let startup = services.startup;
        let (local_view, remote_view) =
            snapshot.tabs(endpoint.is_local(), local_daemon_bootstrap.as_ref());
        let mut app = Self::build(AppInit {
            config,
            emby_runtime: services.emby_runtime,
            audiobookshelf_runtime: services.audiobookshelf_runtime,
            subsonic_runtime: services.subsonic_runtime,
            opds_runtime: services.opds_runtime,
            snapcast_runtime: crate::app::state::service_runtime::SnapcastRuntime::new(
                snapcast_configured,
            ),
            player,
            player_rx,
            ws_rx,
            transport_rx,
            ws_send_tx: None,
            audiobookshelf_socket_rx: detached_socket_rx(),
            audiobookshelf_socket_tx: None,
            audiobookshelf_socket_generation: None,
            local_view,
            remote_view,
            system_notifications,
            image_protocol: ui_config.image_protocol.clone(),
            image_protocol_enabled: ui_config.image_protocol.is_some(),
            hidden_libraries,
            library_routes,
            music_levels,
            use_nerd_fonts: ui_config.use_nerd_fonts,
            indicator_style: ui_config.indicator_style.parse().unwrap_or_default(),
            image_cache_size: ui_config.image_cache_size,
            image_decode,
            visualizer_glyph: ui_config.visualizer_glyph,
            card_image_tx,
            card_image_rx,
            channels,
            idle_feed: None,
        });
        app.mpris = mpris_handle;
        app.player_endpoint = Some(endpoint.clone());
        app.set_client_capabilities(capabilities);
        app.sync_subtitle_prefs_to_player();
        debug_assert!(app.player_endpoint.is_some(), "player-endpoint invariant");
        if endpoint.is_local() {
            app.try_auto_reconnect_at_launch(emby_configured_without_client);
        }
        initialize_service_startup(
            &mut app,
            startup,
            emby_configured_without_client,
            should_open_services,
        );
        app
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn construct(config: crate::app::config::Config) -> App {
        let (remote, player_rx) = mbv_remote_player::RemotePlayer::stub(Vec::new(), 0);
        App::new_remote_optional_with_config(
            None,
            remote,
            player_rx,
            &DaemonEndpoint::Tcp("127.0.0.1:0".parse().unwrap()),
            config,
            mbv_images::ImageDecode::Pixels,
            crate::app::state::client_capabilities::ClientCapabilities::empty(),
        )
    }

    // toast-notification-semantics "Stay-alive does not suppress notifications":
    // the setting is followed through unchanged whatever stay-alive is.
    #[test]
    fn system_notifications_follow_config_when_stay_alive_is_on() {
        let _guard = crate::app::config::TestStateDirGuard::new();
        let config = crate::app::config::Config {
            stay_alive: true,
            system_notifications: true,
            ..Default::default()
        };
        let app = construct(config);

        assert!(app.system_notifications);
    }

    #[test]
    fn daemon_lifecycle_local_daemon_is_independent_of_emby_setup_requests_startup_when_configured_without_client()
     {
        let _guard = crate::app::config::TestStateDirGuard::new();
        let config = crate::app::config::Config {
            emby_setup: Some(mbv_config::EmbySetup::new("https://emby.example", "user")),
            ..Default::default()
        };
        let app = construct(config);

        assert!(app.setup.emby_startup_request.is_some());
    }
}
