use crate::app::App;
use crate::app::state::bootstrap::{bootstrap_legacy_queue, bootstrap_unified_queue};
use crate::app::state::link_events::LinkEvents;
use mbv_player::PlayerProxy;
use mbv_remote_player::{DaemonEndpoint, RemotePlayer};

impl App {
    pub(in crate::app) fn reset_local_daemon_queue_view(&mut self) {
        let shown_before = self.playing_queue_link();
        self.remote_view = None;
        self.remote_queue_undo_stack.clear();
        self.reanchor_queue_cursor_after_link_change(shown_before);
    }

    /// Ensure-daemon-then-attach, run from inside an already-running app
    /// (task 7.3): mirrors `main.rs`'s `Resolution::Fresh`/`Resolution::Attach`
    /// startup branches, but as an in-process reconnect rather than a fresh
    /// process, since the whole daemon *process* may be gone, not just this
    /// client's socket. Only called for a Client whose current Player owner
    /// is the local daemon, so `player_endpoint` is always the managed local
    /// daemon after this succeeds.
    ///
    /// The owner reloads its own persisted queue; this Client never seeds it
    /// from its per-user snapshot.
    pub(in crate::app) fn restart_local_daemon(
        &mut self,
    ) -> Result<(), mbv_remote_player::RemotePlayerError> {
        let socket_path = mbv_daemon::socket_path();
        let lock_path = mbv_config::owner_lock_path();
        match mbv_daemon::resolve(&socket_path, &lock_path) {
            Ok(mbv_daemon::Resolution::Attach) => {
                // A daemon is already up -- another client raced ahead and
                // restarted it first. The flock arbitrates this; nothing
                // more to do here (design.md decision 6).
            }
            Ok(mbv_daemon::Resolution::Fresh(guard)) => {
                // This process was only a liveness probe: release the lock
                // immediately (the spawned daemon reacquires it for real)
                // before attaching as a client.
                drop(guard);
                self.start_local_daemon()?;
            }
            Ok(mbv_daemon::Resolution::Refuse) => {
                return Err(std::io::Error::other(
                    "another process holds the playback lock without a reachable daemon socket",
                )
                .into());
            }
            Err(error) => {
                return Err(std::io::Error::new(
                    error.kind(),
                    format!("single-instance check failed: {error}"),
                )
                .into());
            }
        }

        let (remote, remote_rx) = RemotePlayer::connect_endpoint(
            &DaemonEndpoint::Local,
            &crate::app::owner_link::hello_claims(self.client_capabilities, &DaemonEndpoint::Local),
        )
        .map(|(remote, rx)| (remote, LinkEvents::new(rx)))
        .map_err(|error| {
            std::io::Error::other(format!("failed to attach to local daemon: {error}"))
        })?;
        self.note_local_owner_connection();

        let remote_unified_state = remote.unified_queue_state();
        let bootstrap = remote_unified_state
            .as_ref()
            .map_or_else(bootstrap_legacy_queue, bootstrap_unified_queue);

        // Tear down the old (already-dead) connection before overwriting it,
        // mirroring `restore_local_mode`'s remote-to-remote swap (#233).
        self.player.disconnect_remote();
        // The incoming owner's output is unknown until its cold-seed
        // `PlaybackOutput` event arrives (cast-owner-output design D13 reset
        // rule); the replaced owner's state must not leak into it.
        self.playback_output = None;
        let always_play_next = self.config.lock().unwrap().always_play_next;
        self.player = PlayerProxy::from_remote(remote, always_play_next);
        self.player_rx = self.waking_player_rx(remote_rx);
        self.suspended_local = None;

        self.local_view = bootstrap.local_view;
        self.reset_local_daemon_queue_view();
        self.player_endpoint = Some(DaemonEndpoint::Local);
        self.advance_queue_epoch();
        self.sync_subtitle_prefs_to_player();
        self.next_up_item = None;
        self.dismiss_daemon_lost();

        Ok(())
    }
}
