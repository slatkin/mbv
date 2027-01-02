use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::switch::RemoteExit;
use crate::app::inbox::LinkId;
use crate::app::{App, QueueView};
use mbv_emby::parse_mbv_direct_tcp_port;
use mbv_player::PlayerProxy;
use std::time::Duration;

impl App {
    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock is poisoned.
    pub(in crate::app) fn session_direct_endpoint(
        &self,
        sess: &mbv_emby::SessionInfo,
    ) -> Option<mbv_remote_player::DaemonEndpoint> {
        if !sess.client.eq_ignore_ascii_case("mbv") {
            return None;
        }
        if let Some(port) = parse_mbv_direct_tcp_port(&sess.supported_commands) {
            if let Ok(ip) = sess.host.parse::<std::net::Ipv4Addr>() {
                return Some(mbv_remote_player::DaemonEndpoint::Tcp(
                    std::net::SocketAddr::from((ip, port)),
                ));
            }
            tracing::warn!(name: "sessions.direct_endpoint.invalid_host", target: "sessions", device = %sess.device_name, port, host = %sess.host, "session advertised direct TCP port with invalid host");
        }
        let client = self.emby_client()?;
        let client = client.lock().unwrap();
        sess.device_name
            .eq_ignore_ascii_case(&client.device_name)
            .then_some(mbv_remote_player::DaemonEndpoint::Local)
    }

    /// Whether the session is this device's own Emby Session row: an mbv
    /// client whose device name is the local Emby client's.
    fn session_is_own_row(&self, sess: &mbv_emby::SessionInfo) -> bool {
        if !sess.client.eq_ignore_ascii_case("mbv") {
            return false;
        }
        let Some(client) = self.emby_client() else {
            return false;
        };
        sess.device_name
            .eq_ignore_ascii_case(&client.lock().unwrap().device_name)
    }

    /// Whether the session advertises a direct Player-owner endpoint other
    /// than the local Owner (design D6): the Sessions sidebar's per-row
    /// transfer projection. This device's own row is never a transfer
    /// target, whatever it advertises -- `session_direct_endpoint` prefers
    /// the advertised TCP endpoint over the Local device-name match, so the
    /// endpoint alone cannot tell the own row from a peer.
    #[must_use]
    pub fn session_has_direct_endpoint(&self, sess: &mbv_emby::SessionInfo) -> bool {
        !self.session_is_own_row(sess)
            && self
                .session_direct_endpoint(sess)
                .is_some_and(|endpoint| !endpoint.is_local())
    }

    /// Blocking `GET /Sessions` (unfiltered), factored out only so tests
    /// can override it via `SESSIONS_LOAD_OVERRIDE` -- mirrors
    /// `connect_daemon_route_endpoint`'s `cfg(any(test, feature = "test"))`
    /// seam. Callers:
    /// `try_auto_reconnect`'s `DirectSession` case (#236) and the F2
    /// "Library Routes" device picker (`enter_device_stage`, #256) --
    /// library-route *resolution* itself no longer calls this (#256).
    ///
    /// # Panics
    ///
    /// Panics when the Emby client lock or the test override lock is poisoned.
    pub(in crate::app) fn fetch_sessions_blocking(
        &self,
    ) -> Result<Vec<mbv_emby::SessionInfo>, mbv_emby::EmbyError> {
        #[cfg(any(test, feature = "test"))]
        if let Some(f) = *crate::app::test_seams::SESSIONS_LOAD_OVERRIDE
            .lock()
            .unwrap()
        {
            let Some(client) = self.emby_client() else {
                return Err(mbv_emby::EmbyError::from(
                    mbv_emby::EmbyFailure::unavailable("Emby is unavailable"),
                ));
            };
            return f(&client.lock().unwrap());
        }
        let Some(client) = self.emby_client() else {
            return Err(mbv_emby::EmbyError::from(
                mbv_emby::EmbyFailure::unavailable("Emby is unavailable"),
            ));
        };

        client.lock().unwrap().get_sessions_unfiltered()
    }

    ///
    /// # Panics
    ///
    /// Panics when the direct-connect test override lock is poisoned.
    pub(in crate::app) fn connect_direct_endpoint(
        &self,
        endpoint: &mbv_remote_player::DaemonEndpoint,
    ) -> Result<(mbv_remote_player::RemotePlayer, LinkId), mbv_remote_player::RemotePlayerError>
    {
        #[cfg(any(test, feature = "test"))]
        if let Some(connect) = *crate::app::test_seams::DIRECT_CONNECT_OVERRIDE
            .lock()
            .unwrap()
        {
            return connect(endpoint).map(|remote| (remote, LinkId::fresh()));
        }

        let link = LinkId::fresh();
        mbv_remote_player::RemotePlayer::connect_endpoint_with_sink(
            endpoint,
            &crate::app::owner_link::hello_claims(self.client_capabilities, endpoint),
            self.inbox.owner_sink(link),
        )
        .map(|remote| (remote, link))
    }

    /// Lazy, on-demand connect to a daemon route endpoint (issue #222's
    /// lifecycle primitive). Unlike `connect_direct_endpoint` (Sessions-panel
    /// "Direct Remote" upgrade, keyed off a discovered `SessionInfo`), this
    /// targets a statically configured `DaemonEndpoint` with no session
    /// discovery involved -- the shape #223's per-library routing needs.
    ///
    /// Under multi-connection (v4), connecting does NOT evict other ctrl
    /// clients. Authority is determined by command flow, not connection
    /// lifecycle (ADR 0014 supersedes ADR 0003).
    ///
    fn connect_daemon_route_endpoint(
        &self,
        endpoint: &mbv_remote_player::DaemonEndpoint,
    ) -> Result<(mbv_remote_player::RemotePlayer, LinkId), mbv_remote_player::RemotePlayerError>
    {
        #[cfg(any(test, feature = "test"))]
        if let Some(connect) = *crate::app::test_seams::DAEMON_ROUTE_CONNECT_OVERRIDE
            .lock()
            .unwrap()
        {
            return Ok((connect(endpoint), LinkId::fresh()));
        }
        #[cfg(any(test, feature = "test"))]
        if endpoint.is_local() {
            return Err(std::io::Error::other(
                "local daemon connect disabled in tests without DAEMON_ROUTE_CONNECT_OVERRIDE",
            )
            .into());
        }

        tracing::info!(name: "daemon_route.connect.started", target: "daemon_route", endpoint = %endpoint, "connecting to daemon route; existing clients are retained");
        let link = LinkId::fresh();
        mbv_remote_player::RemotePlayer::connect_endpoint_with_sink(
            endpoint,
            &crate::app::owner_link::hello_claims(self.client_capabilities, endpoint),
            self.inbox.owner_sink(link),
        )
        .map(|remote| (remote, link))
    }

    /// Attempts a lazy connect to `endpoint` for the route named
    /// `route_label` (e.g. a library name from #239's `library_routes`, or a
    /// generic label for the wildcard "route everything" case). On success,
    /// returns `Ok` with the connected `RemotePlayer` and its event receiver
    /// for the caller to swap in (mirroring `switch_to_direct_remote`'s
    /// shape). On failure, per #222: falls back to (stays on) local
    /// playback and schedules no retry -- but this primitive does NOT flash
    /// the warning itself. It logs the raw connect error internally
    /// (`target: "daemon_route"`), then returns `Err(message)` where
    /// `message` is the fully-formatted, ready-to-display status-bar
    /// warning text. Flashing is left to the caller deliberately: #223's
    /// per-library swap function needs to choose *how* to fall back --
    /// `flash(message, ToastSeverity::Warning)` directly when it was already local, or
    /// threading `message` through a `restore_local_mode`-style teardown
    /// when swapping away from a previously active *different* route -- and
    /// having this primitive flash unconditionally would risk a second,
    /// conflicting flash on top of that teardown path's own flash. The
    /// caller is expected to try again only on its own next natural trigger
    /// (e.g. the next play/enqueue into this route), never from a
    pub(in crate::app) fn try_daemon_route_connect(
        &mut self,
        endpoint: &mbv_remote_player::DaemonEndpoint,
        route_label: &str,
    ) -> Result<(mbv_remote_player::RemotePlayer, LinkId), mbv_remote_player::RemotePlayerError>
    {
        tracing::info!(name: "daemon_route.connect.started", target: "daemon_route", route = %route_label, endpoint = %endpoint, "daemon route connection started");
        let connected = self
            .connect_daemon_route_endpoint(endpoint)
            .inspect(|_| {
                tracing::info!(name: "daemon_route.connect.succeeded", target: "daemon_route", route = %route_label, endpoint = %endpoint, "daemon route connection succeeded");
            })
            .inspect_err(|error| {
                tracing::warn!(name: "daemon_route.connect.failed", target: "daemon_route", route = %route_label, endpoint = %endpoint, error = %error, "daemon route connection failed");
            });
        if connected.is_ok() && endpoint.is_local() {
            self.note_local_owner_connection();
        }
        connected
    }

    /// Reattach to the same daemon endpoint after an unannounced drop when
    /// `auto_reconnect` is enabled. Runs before the local-restore fallback so
    /// a restarted daemon lands the TUI straight back on its canonical queue
    /// instead of dropping to local playback for the rest of the session.
    ///
    /// Returns `true` when the player has been swapped to a live reattach and
    /// the caller must skip `restore_local_mode`. Local daemons are excluded:
    /// those already have the modal reconnect paths.
    pub(in crate::app) fn try_reattach_remote_daemon(&mut self) -> bool {
        self.try_reattach_remote_daemon_with_sleep(std::thread::sleep)
    }

    /// Retry loop with an injectable sleep clock so tests can observe the
    /// backoff sequence without paying wall-clock time. The loop, attempt
    /// count, and backoff constants are identical to the shipped path — only
    /// the clock differs.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub(in crate::app) fn try_reattach_remote_daemon_with_sleep(
        &mut self,
        sleep: impl Fn(Duration),
    ) -> bool {
        let Some(endpoint) = self.player_endpoint.clone() else {
            return false;
        };
        if matches!(endpoint, mbv_remote_player::DaemonEndpoint::Local) {
            return false;
        }
        if !self.config.lock().unwrap().auto_reconnect {
            return false;
        }
        tracing::info!(name: "auto_reconnect.reattach.started", target: "auto_reconnect", endpoint = %endpoint, "reattaching to daemon");
        // The daemon may still be coming back up, so retry a few times with
        // backoff before falling through to the local-restore path. Bounded
        // and short so an unreachable daemon cannot wedge the UI.
        let mut backoff = Duration::from_millis(300);
        for attempt in 0..3 {
            match self.connect_daemon_route_endpoint(&endpoint) {
                Ok((remote, link)) => {
                    self.attach_reattached_daemon(remote, link, &endpoint, attempt);
                    return true;
                }
                Err(e) => {
                    tracing::warn!(name: "auto_reconnect.reattach.failed", target: "auto_reconnect", attempt, endpoint = %endpoint, error = %e, "reattach attempt failed");
                    sleep(backoff);
                    backoff *= 2;
                }
            }
        }
        false
    }

    fn attach_reattached_daemon(
        &mut self,
        remote: mbv_remote_player::RemotePlayer,
        link: LinkId,
        endpoint: &mbv_remote_player::DaemonEndpoint,
        attempt: usize,
    ) {
        let initial_unified_state = remote.unified_queue_state();
        let always_play_next = self.config.lock().unwrap().always_play_next;
        // #233: tear down the dead connection before replacing it so its
        // reader thread observes the shutdown and exits instead of leaking.
        self.player.disconnect_remote();
        // The incoming owner's output is unknown until its cold-seed
        // `PlaybackOutput` event arrives (cast-owner-output design D13 reset
        // rule); the replaced owner's state must not leak into it.
        self.playback_output = None;
        self.player = PlayerProxy::from_remote(remote, always_play_next);
        self.player_link = link;
        self.player_endpoint = Some(endpoint.clone());
        // The reattached owner is the one this Client follows: the local Owner
        // publishes it from here on (design D6). The same endpoint again is no
        // change, so an Owner that kept its link keeps it.
        self.report_followed_owner(Some(endpoint.to_string()));
        let tab = initial_unified_state
            .as_ref()
            .map_or_else(QueueView::default, QueueView::from_snapshot);
        let shown_before = self.playing_queue_link();
        self.remote_view = Some(tab);
        self.direct_remote_connected = true;
        self.advance_queue_epoch();
        self.next_up_item = None;
        self.reanchor_queue_cursor_after_link_change(shown_before);
        self.sync_subtitle_prefs_to_player();
        self.flash(
            format!("Reconnected to daemon (attempt {})", attempt + 1),
            ToastSeverity::Success,
        );
    }

    /// Restores the remote connection active when mbv last exited (issue
    /// #236 -- #222's original "auto-reconnect" intent). Called once per
    /// launch: synchronously from `App::new_remote`'s local-daemon-attach
    /// path (construct.rs) when the Emby client is already available at
    /// construction, or from `apply_emby_completion`
    /// (`app_emby_service_completion.rs`) once the async Emby startup used by
    /// async Emby startup completes. A no-op unless `auto_reconnect` is
    /// enabled and `load_last_remote_connection` has a record. One shot, no
    /// retry: a failed connect, a route no longer present in
    /// `library_routes`, or a device not found in the current session list
    /// all fall back to (stay on) local playback, exactly like #222's
    /// per-play lazy-connect fallback rule -- never a hard failure at
    /// startup.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub(in crate::app) fn try_auto_reconnect(&mut self) {
        self.try_auto_reconnect_at_launch(false);
    }

    /// Launch variant of [`Self::try_auto_reconnect`]: when Emby starts
    /// asynchronously (`emby_starting_async` is true and no client is ready
    /// yet), a saved `DirectSession` record is deferred until Emby startup
    /// completes instead of failing with "Emby is unavailable".
    pub(in crate::app) fn try_auto_reconnect_at_launch(&mut self, emby_starting_async: bool) {
        if !self.config.lock().unwrap().auto_reconnect {
            tracing::info!(name: "auto_reconnect.reconnect.disabled", target: "auto_reconnect", "auto-reconnect disabled; staying local");
            return;
        }
        tracing::info!(name: "auto_reconnect.state_load.started", target: "auto_reconnect", "loading auto-reconnect state");
        let Some(last) = Self::load_last_remote_connection() else {
            return;
        };
        match last {
            mbv_config::LastRemoteConnection::LibraryRoute { library } => {
                self.reconnect_library_route(&library);
            }
            mbv_config::LastRemoteConnection::DirectSession { device_name } => {
                if emby_starting_async && self.emby_client().is_none() {
                    tracing::info!(name: "auto_reconnect.direct_session.deferred", target: "auto_reconnect", device = %device_name, "deferring direct-session reconnect until Emby startup completes");
                    self.pending_emby_auto_reconnect = true;
                    return;
                }
                self.reconnect_direct_session(&device_name);
            }
        }
    }

    /// Loads the persisted last remote connection, logging why the load
    /// found nothing when it does not.
    fn load_last_remote_connection() -> Option<mbv_config::LastRemoteConnection> {
        match mbv_config::load_last_remote_connection() {
            Ok(Some(last)) => Some(last),
            Ok(None) => {
                tracing::info!(name: "auto_reconnect.state.missing", target: "auto_reconnect", "auto-reconnect state missing; staying local");
                None
            }
            Err(e) => {
                tracing::warn!(name: "auto_reconnect.state_load.failed", target: "auto_reconnect", error = %e, "auto-reconnect state load failed; staying local");
                None
            }
        }
    }

    /// Restores the persisted library route, falling back to local playback
    /// when it no longer resolves or its daemon is unreachable.
    fn reconnect_library_route(&mut self, library: &str) {
        tracing::info!(name: "auto_reconnect.state.loaded", target: "auto_reconnect", connection_type = "library_route", library = %library, "auto-reconnect state loaded");
        let Some((name, endpoint)) = self.resolve_route_for_library(library) else {
            tracing::info!(name: "auto_reconnect.library_route.unresolved", target: "auto_reconnect", library = %library, "persisted library route no longer resolves; staying local");
            return;
        };
        if endpoint.is_local() && (self.suspended_local.is_some() || self.is_local_daemon()) {
            self.restore_local_mode("Local playback restored", RemoteExit::Left);
            return;
        }
        match self.try_daemon_route_connect(&endpoint, &name) {
            Ok((remote, link)) => {
                self.switch_to_library_route(&name, remote, link, &endpoint);
            }
            Err(_) => self.flash(
                format!("\u{26a0} {name} route unreachable, using local playback (mbv.log)"),
                ToastSeverity::Warning,
            ),
        }
    }

    /// Restores the persisted direct session, staying local when the device is
    /// gone or the session list cannot be fetched.
    fn reconnect_direct_session(&mut self, device_name: &str) {
        tracing::info!(name: "auto_reconnect.state.loaded", target: "auto_reconnect", connection_type = "direct_session", device = %device_name, "auto-reconnect state loaded");
        let Some(sess) = self.find_direct_session_by_device(device_name) else {
            return;
        };
        self.connect_to_session(&sess);
        self.log_direct_session_outcome(device_name);
    }

    /// Resolves the saved device to a Session that offers a direct endpoint.
    /// A device that is gone flashes the not-found warning; a Session that
    /// offers no direct endpoint stays local silently, because the owner holds
    /// that output and a new Client presents it without selecting it (design
    /// D12).
    fn find_direct_session_by_device(
        &mut self,
        device_name: &str,
    ) -> Option<mbv_emby::SessionInfo> {
        let Some(sess) = self.find_session_by_device(device_name) else {
            tracing::info!(name: "auto_reconnect.direct_session.not_found", target: "auto_reconnect", device = %device_name, "device not found in current sessions; staying local");
            self.flash(
                format!("\u{26a0} {device_name} not found, using local playback"),
                ToastSeverity::Warning,
            );
            return None;
        };
        tracing::info!(name: "auto_reconnect.direct_session.resolved", target: "auto_reconnect", device = %device_name, session = %sess.id, "direct session resolved");
        if self.session_direct_endpoint(&sess).is_none() {
            tracing::info!(name: "auto_reconnect.direct_session.no_direct_endpoint", target: "auto_reconnect", device = %device_name, "session offers no direct endpoint; staying local");
            return None;
        }
        Some(sess)
    }

    /// Finds the session whose device name matches `device_name`, or `None`
    /// after flashing the fetch failure.
    fn find_session_by_device(&mut self, device_name: &str) -> Option<mbv_emby::SessionInfo> {
        let sessions = match self.fetch_sessions_blocking() {
            Ok(sessions) => sessions,
            Err(e) => {
                tracing::warn!(name: "auto_reconnect.sessions_load.failed", target: "auto_reconnect", error = %e, "failed to list sessions");
                self.flash(
                    format!(
                        "\u{26a0} Auto-reconnect couldn't list sessions ({e}), using local playback"
                    ),
                    ToastSeverity::Warning,
                );
                return None;
            }
        };
        sessions
            .into_iter()
            .find(|s| s.device_name.eq_ignore_ascii_case(device_name))
    }

    /// Records how the direct-session connect attempt turned out.
    fn log_direct_session_outcome(&self, device_name: &str) {
        if self.direct_remote_connected {
            tracing::info!(name: "auto_reconnect.direct_session.connected", target: "auto_reconnect", device = %device_name, outcome = "direct_daemon_upgrade", "direct session connected");
        } else {
            tracing::warn!(name: "auto_reconnect.direct_session.connect_failed", target: "auto_reconnect", device = %device_name, "direct session connection failed; staying local");
        }
    }
}
