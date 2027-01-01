use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::switch::RemoteExit;
use crate::app::{App, RemoteSlotState};
use mbv_ctrl::{CtrlCmd, OutputSelection};
use mbv_remote_player::DaemonEndpoint;

impl App {
    /// Whether the local Owner currently plays (design D6's Hand off gate):
    /// its status while the home link is suspended behind a peer
    /// connection, else the current link's status — the same link when no
    /// connection is attached. `active` alone only marks a loaded item; the
    /// paused flag decides audible playback, as `now_playing_status` does.
    #[must_use]
    pub fn local_owner_plays(&self) -> bool {
        let status = match &self.suspended_local {
            Some(suspended) => suspended.player.status_snapshot(),
            None => self.player.status_snapshot(),
        };
        status.active && !status.paused
    }

    pub(in crate::app) fn is_local_daemon(&self) -> bool {
        matches!(self.player_endpoint, Some(DaemonEndpoint::Local))
    }

    pub(in crate::app) fn remote_slot_state(&self) -> RemoteSlotState {
        if self.has_remote_queue() {
            RemoteSlotState::DirectRemote
        } else {
            RemoteSlotState::LocalDaemon
        }
    }

    /// Whether the owner's Emby Session output advertises an audio-only
    /// playable media set (design D12). An absent or empty advertisement is
    /// unknown and therefore treated as able to play video.
    pub(in crate::app) fn session_owner_is_audio_only(&self) -> bool {
        matches!(
            &self.playback_output,
            Some(mbv_ctrl::OutputState::EmbySession {
                audio_only: true,
                ..
            })
        )
    }

    /// The item the owner's Emby Session output presents that the owner did
    /// not load (design D12). The Owner sends this from `OutputState` alone;
    /// the loaded item is presented from the queue.
    pub(in crate::app) fn emby_session_now_playing(&self) -> Option<&mbv_ctrl::SessionNowPlaying> {
        match &self.playback_output {
            Some(mbv_ctrl::OutputState::EmbySession { now_playing, .. }) => now_playing.as_ref(),
            Some(mbv_ctrl::OutputState::Cast { .. } | mbv_ctrl::OutputState::Local) | None => None,
        }
    }

    /// Direct remote control's session id, which the Sessions sidebar marks.
    /// The Stay-alive process does not count: it is not a remote session. An
    /// Emby Session output marks by device id
    /// (`sessions_panel_connected_device_id`).
    #[must_use]
    pub fn sessions_panel_connected_id(&self) -> Option<&str> {
        self.direct_remote_session_id.as_deref()
    }

    /// The device id of the owner's Emby Session output, which the Sessions
    /// sidebar uses to mark its row (design D12).
    #[must_use]
    pub fn sessions_panel_connected_device_id(&self) -> Option<&str> {
        match &self.playback_output {
            Some(mbv_ctrl::OutputState::EmbySession { device_id, .. }) => Some(device_id),
            Some(mbv_ctrl::OutputState::Cast { .. } | mbv_ctrl::OutputState::Local) | None => None,
        }
    }

    #[must_use]
    pub fn can_disconnect_remote(&self) -> bool {
        self.direct_remote_connected
    }

    /// Whether the F3 transfer target's peer link is the current attachment
    /// (queue-handoff-and-take design D1): the transfer then reads the peer
    /// queue and capabilities from the current link instead of opening one.
    pub(in crate::app) fn queue_transfer_peer_link_is_current(&self, sess_id: &str) -> bool {
        self.direct_remote_connected && self.direct_remote_session_id.as_deref() == Some(sess_id)
    }

    /// Whether a remote session or a remote output holds the playback: a direct
    /// remote session, a Cast receiver, or an Emby Session. The chooser's local
    /// row is attached only while this is false.
    #[must_use]
    pub fn remote_playback_attached(&self) -> bool {
        self.can_disconnect_remote() || self.output_is_cast() || self.output_is_emby_session()
    }

    /// Return the playback to this machine: disconnect a direct remote session,
    /// and hand a remote output back to Local. The Sessions sidebar's detach and
    /// the chooser's local row share it. The shared continue-playback gate
    /// (confirm-output-handoff) asks first when the selection would hand off
    /// an active slot — a remote output that holds one; No cancels and the
    /// remote output keeps playing. The owner tears the Cast receiver app or
    /// the Emby Session down (design D12, D13).
    pub fn detach_to_local(&mut self) {
        if self.output_hand_off_applies(!self.local_owner_output_is_remote()) {
            self.ask_continue_output_hand_off(None, mbv_emby::device_name());
            return;
        }
        self.detach_to_local_confirmed();
    }

    /// The detach's body, shared by the immediate path (nothing active on the
    /// remote output, or no remote output) and the confirmed continue-playback
    /// answer: disconnect a direct remote session and hand a remote output
    /// back to Local. The detach decision reads the same fact the gate read
    /// (`local_owner_output`, the local Owner's connection record) — never the
    /// drained `playback_output` mirror, which while thin-client describes the
    /// peer and before the drain lags the record one tick.
    pub(in crate::app) fn detach_to_local_confirmed(&mut self) {
        let owner_output = self.local_owner_output();
        let cast_output = matches!(&owner_output, Some(mbv_ctrl::OutputState::Cast { .. }));
        let session_output = matches!(
            &owner_output,
            Some(mbv_ctrl::OutputState::EmbySession { .. })
        );
        let remote_output = cast_output || session_output;
        if remote_output {
            // The hand-back targets the local Owner's remote output: sever to
            // the local Owner first while thin-client, so the selection lands
            // on the owner that holds the slot (a no-op when this Client
            // already holds it). The sever stops no playback; the Owner tears
            // the Cast receiver or the Emby Session down (design D12, D13).
            self.sever_connections_without_output_change();
            self.select_playback_output(mbv_ctrl::OutputSelection::Local);
            let message = if cast_output {
                "Detached from cast target"
            } else {
                "Detached from Emby Session"
            };
            self.flash(message.to_string(), ToastSeverity::Success);
        } else {
            self.disconnect_remote();
        }
    }

    pub(in crate::app) fn disconnect_remote(&mut self) {
        if self.direct_remote_connected {
            // The user explicitly left this Client's held remote target, so
            // teardown may clear the saved auto-reconnect record (a Client
            // that never touched the connection must not) — see
            // `left_remote_this_run`.
            self.left_remote_this_run = true;
            // A disconnect cancels the pending transfer without a report
            // (queue-handoff-and-take design D2): both owners keep what they
            // play, and the source keeps playing.
            self.cancel_pending_queue_transfer();
            self.restore_local_mode("Disconnected from direct remote session", RemoteExit::Left);
        } else {
            self.flash("No session selected".to_string(), ToastSeverity::Neutral);
        }
    }

    /// Send a playback-output selection to the Player owner (design D13).
    /// The owner is the only authority over the output: it performs the
    /// hand-off, tears the previous output down, and broadcasts the
    /// resulting `CtrlEvent::PlaybackOutput` that every Client mirrors into
    /// `playback_output`. Best-effort like every other fire-and-forget
    /// player send.
    pub(in crate::app) fn select_playback_output(&mut self, selection: OutputSelection) {
        let _ = self
            .player
            .send_ctrl_cmd(CtrlCmd::SelectPlaybackOutput(selection));
    }

    /// Send an output switch to the Player owner (switch-output-without-hand-off
    /// design D7): the Owner stops the old output, makes `selection` the
    /// output, and starts nothing, so the playing slot stays where it was.
    /// Only an Owner that advertised `output-switch` takes this command
    /// (`local_owner_supports_output_switch`); an older Owner never decodes
    /// it. Best-effort like every other fire-and-forget player send.
    pub(in crate::app) fn switch_playback_output(&mut self, selection: OutputSelection) {
        let _ = self
            .player
            .send_ctrl_cmd(CtrlCmd::SwitchPlaybackOutput(selection));
    }

    /// Whether the current player connection's owner reports a remote output
    /// (a Cast receiver or an Emby Session), read synchronously from the
    /// connection's retained state — not the drained `playback_output` mirror,
    /// which stays `None` until the shell drains the cold-seed event. Launch
    /// auto-reconnect connects a session (and severs) before any drain ever
    /// happens, so the hand-back decision reads the connection's own record,
    /// which the handshake fills at the cold seed (cast-owner-output 8.2 fix).
    fn player_output_is_remote(&self) -> bool {
        matches!(
            self.player.remote().playback_output_state(),
            Some(mbv_ctrl::OutputState::Cast { .. } | mbv_ctrl::OutputState::EmbySession { .. })
        )
    }

    /// Hand the Local daemon owner's remote output back to Local (design D13):
    /// `Stop` first so no slot is active at the hand-off (D10 step 1), then
    /// `SelectPlaybackOutput(Local)` — a Cast receiver stops, an Emby Session
    /// stops, and local playback does not start. The decision reads the
    /// current owner connection's retained output state
    /// (`player_output_is_remote`), so the send happens only when that owner is
    /// the Local daemon: a remote owner's own output is not ours to stop.
    /// Best-effort like every other fire-and-forget player send.
    pub(in crate::app) fn hand_remote_output_back_to_local(&mut self) {
        if self.is_local_daemon() && self.player_output_is_remote() {
            tracing::info!(name: "sessions.output_handback", target: "sessions", "stopping the remote output and returning the Local owner's output to Local");
            let _ = self.player.send_ctrl_cmd(CtrlCmd::Stop);
            let _ = self
                .player
                .send_ctrl_cmd(CtrlCmd::SelectPlaybackOutput(OutputSelection::Local));
        }
    }

    /// The same severing without the Cast-output hand-back, used when the
    /// new target is itself a Cast receiver: the owner performs the
    /// Cast-to-Cast hand-off, and a prior `Stop` here would clear the active
    /// slot the new receiver must continue (spec scenario "A different cast
    /// target is selected while one is attached"). Every session-switch
    /// caller shares it: severing a connection stops no playback — the prior
    /// target's owner keeps playing whatever it plays, and a hand-off is
    /// always the owner's own output selection, asked for separately.
    pub(in crate::app) fn sever_connections_without_output_change(&mut self) {
        if self.active_route.is_some() {
            self.restore_local_mode(
                "Local playback restored before connecting",
                RemoteExit::Left,
            );
        }
        if self.can_disconnect_remote() {
            self.disconnect_remote();
        }
    }
}
