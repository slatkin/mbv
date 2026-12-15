//! The window video route commands a Client sends a local Player owner beyond
//! the transport and queue vocabulary (design D6, D7 of `add-gui-inline-video`).
//! The Owner holds at most one route offer, so the offer and its withdraw are
//! the whole Client-side lifetime; the two replies answer one
//! `PlayerEvent::WindowVideoCoreRequest`. None of them mutates the queue, and
//! the capability that gates the traffic is the Client's to claim in its Hello
//! and the Owner's to advertise — this crate sends nothing on its own.
//!
//! An Owner that advertises `window-video-handoff` also takes the live route
//! switch, which moves an active run between the two hosts in one message
//! (design D1 of `toggle-video-in-window`).

use mbv_ctrl::CtrlCmd;

use crate::RemotePlayer;

impl RemotePlayer {
    /// Offer this Client's window as the host of the mpv core for a video
    /// playback run (design D6, D7 of `add-gui-inline-video`). The latest offer
    /// replaces the holder, and a Client that offers holds the route until it
    /// withdraws or disconnects. `false` when the ctrl channel is closed.
    #[must_use]
    pub fn send_window_video_route_offer(&self) -> bool {
        self.send_ctrl_cmd(CtrlCmd::WindowVideoRouteOffer)
    }

    /// Withdraw the window video route offer: the window can no longer host a
    /// run, so the Owner spawns its own mpv child again (design D6, D7).
    /// `false` when the ctrl channel is closed.
    #[must_use]
    pub fn send_window_video_route_withdraw(&self) -> bool {
        self.send_ctrl_cmd(CtrlCmd::WindowVideoRouteWithdraw)
    }

    /// Move the active local video run into this Client's window (`in_window`
    /// true) or back to the Owner's own mpv child (false), leaving the route to
    /// this Client either way (design D1 of `toggle-video-in-window`). The
    /// Owner hands the run over only when it is local, active, not audio-only,
    /// and on the other host; anything else updates the route alone. Send it
    /// only to an Owner that advertised
    /// `CTRL_CAP_WINDOW_VIDEO_HANDOFF` — one without it ignores the command and
    /// the change takes effect on the next run. `false` when the ctrl channel
    /// is closed.
    #[must_use]
    pub fn send_window_video_route_switch(&self, in_window: bool) -> bool {
        self.send_ctrl_cmd(CtrlCmd::WindowVideoRouteSwitch { in_window })
    }

    /// Answer `PlayerEvent::WindowVideoCoreRequest` for `run` with success: the
    /// window holds the run's mpv core and its IPC socket listens, so the
    /// Owner's run start connects to it (design D6, D7). `false` when the ctrl
    /// channel is closed.
    #[must_use]
    pub fn send_window_video_core_ready(&self, run: u64) -> bool {
        self.send_ctrl_cmd(CtrlCmd::WindowVideoCoreReady { run })
    }

    /// Answer `PlayerEvent::WindowVideoCoreRequest` for `run` with a refusal:
    /// `reason` is the human-readable text the Owner fails the run with (design
    /// D6, D7). `false` when the ctrl channel is closed.
    #[must_use]
    pub fn send_window_video_core_failed(&self, run: u64, reason: &str) -> bool {
        self.send_ctrl_cmd(CtrlCmd::WindowVideoCoreFailed {
            run,
            reason: reason.to_owned(),
        })
    }
}
