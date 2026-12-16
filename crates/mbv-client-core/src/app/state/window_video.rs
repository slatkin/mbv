//! The window video route's Client half (`add-gui-inline-video` design D7): the
//! availability a Client reports for its window, what the local Owner link was
//! last sent, and the one core request the Owner asks that window to host.
//!
//! The Owner holds at most one route, so the offer and its withdraw are the
//! whole passive lifetime; the one other message is the toggle's switch, which
//! states the route and moves an active run in the same breath. The core names
//! no Client: a Client that has no window never reports availability, and its
//! Hello never claims the capability, so no traffic is ever gated on a Client
//! kind.

use std::mem;

use crate::app::App;
use mbv_ctrl::{CTRL_CAP_WINDOW_VIDEO_HANDOFF, CTRL_CAP_WINDOW_VIDEO_ROUTE};

/// One `PlayerEvent::WindowVideoCoreRequest` the Owner sent this Client: the
/// run whose mpv core the window hosts, the IPC socket that core listens on,
/// and the run's mpv options.
///
/// A Client takes it with [`App::take_window_video_core_request`] and answers
/// with [`App::reply_window_video_core`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowVideoCoreRequest {
    /// The playback run the request answers for: the reply names it, so a
    /// reply for another run is dropped.
    pub run: u64,
    /// The IPC socket the window's mpv core listens on.
    pub socket_path: String,
    /// The run's mpv options, as the Owner's own child spawn would pass them.
    pub options: Vec<String>,
}

/// What the local Owner link holds for the window video route (design D7). The
/// route belongs to one connection, so the last send is recorded against the
/// connection it went out on: a re-attach has to state the offer again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct WindowVideoRouteOffer {
    /// The availability the Client last reported.
    available: bool,
    /// The local Owner connection this Client last stated a position on, and
    /// whether that position was an offer (`true`) or a withdraw (`false`).
    sent: Option<(u64, bool)>,
}

/// The window video route's Client-side state (`add-gui-inline-video` design D7):
/// the offer the local Owner link holds, and the Owner's one run request until a
/// Client takes it. It lives as one field so the route's whole Client half has
/// one owner, and a re-attached link re-states the offer and nothing else.
#[derive(Debug, Default)]
pub(in crate::app) struct WindowVideoState {
    /// The availability this Client reported, and what the local Owner link was
    /// last sent.
    pub(in crate::app) route_offer: WindowVideoRouteOffer,
    /// The Owner's request that this Client's window host a playback run's mpv
    /// core.
    pub(in crate::app) core_request: Option<WindowVideoCoreRequest>,
    /// The run the Owner last asked this window to host, kept after the request
    /// is taken so a withdrawal can name it (review finding 4).
    pub(in crate::app) hosted_run: Option<u64>,
    /// A one-shot flag: the daemon-lost edge and the Owner's withdrawal of a core
    /// request set it, so the Client stops the window's video route and returns
    /// the stage to the still.
    pub(in crate::app) stop_video_route: bool,
    /// The run generation a route switch was sent from, until the replacement
    /// run reports. While it is `Some`, the Client adopts the mute that run
    /// carries instead of pushing its own, which may predate the mute the
    /// switch preserves (spec `window-video-route`, invariant 42).
    pub(in crate::app) mute_adoption: Option<u64>,
}

impl App {
    /// Whether this Client plays video in its window rather than the Owner's
    /// own external player (`[mpv] video_in_window`, change
    /// `toggle-video-in-window` D4).
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned: a
    /// writer panicked holding it, and the cached configuration cannot be
    /// trusted.
    #[must_use]
    pub fn video_in_window(&self) -> bool {
        self.config.lock().unwrap().video_in_window
    }

    /// Whether the video-in-window toggle has a route to act on (change
    /// `toggle-video-in-window` D4): this Client's window reported
    /// availability and the local Owner link advertises the window video
    /// route. A Client with no window never reports one, so it offers the
    /// toggle to no one.
    ///
    /// The handoff capability is not part of this: an Owner that takes the
    /// route without the switch still stores the flag, for its next run.
    #[must_use]
    pub fn window_video_route_available(&self) -> bool {
        self.window_video.route_offer.available
            && self
                .local_owner_link()
                .is_some_and(|owner| owner.remote().supports(CTRL_CAP_WINDOW_VIDEO_ROUTE))
    }

    /// Flip `[mpv] video_in_window` and persist it, then state the route on
    /// the local Owner link (change `toggle-video-in-window` D4).
    ///
    /// An Owner that advertises [`CTRL_CAP_WINDOW_VIDEO_HANDOFF`] takes the
    /// route and the live handoff in one message, so an active local video
    /// moves to the new host instead of waiting for the next run. One without
    /// it keeps the passive offer, which states the route and leaves playback
    /// alone. A toggle with no route to act on
    /// ([`App::window_video_route_available`] false) only saves the flag: the
    /// switch can state nothing but `false`, which is where the link already
    /// is.
    ///
    /// # Panics
    ///
    /// Panics while writing the configuration when its lock is poisoned: a
    /// writer panicked holding it, and the cached configuration cannot be
    /// trusted.
    pub fn toggle_video_in_window(&mut self) {
        let cfg = {
            let mut config = self.config.lock().unwrap();
            config.video_in_window = !config.video_in_window;
            config.clone()
        };
        crate::app::config::save_config_with_ui(&cfg, &self.ui_config_snapshot());

        let connection = self.local_owner_connections;
        let Some(owner) = self.local_owner_link() else {
            return;
        };
        // Without a route to act on, the switch could only state `false` — the
        // position the link already holds — so the toggle sends nothing over
        // the wire and the per-tick sync withdraws whatever the link offered.
        if !self.window_video_route_available() {
            return;
        }
        if !owner.remote().supports(CTRL_CAP_WINDOW_VIDEO_HANDOFF) {
            self.sync_window_video_route_offer();
            return;
        }
        // The switch states the route the toggle just asked for, so it is the
        // route position the link now holds: the next tick sends nothing.
        let in_window = cfg.video_in_window;
        self.arm_handoff_mute_adoption();
        // Arming borrows the App mutably, so the link is read again.
        let Some(owner) = self.local_owner_link() else {
            return;
        };
        // A closed channel keeps the state, so the next tick tries again.
        if owner.remote().send_window_video_route_switch(in_window) {
            self.window_video.route_offer.sent = Some((connection, in_window));
        }
    }

    /// Mark the run this switch replaces, so the Client adopts the replacement
    /// run's mute instead of pushing its own (spec `window-video-route`: the
    /// switch preserves mute, invariant 42).
    ///
    /// The replacement run carries the outgoing run's mute, and that mute can
    /// be one this Client never asked for: set in an `mpv` window, or by an
    /// Emby remote that reached the Owner directly. The last status this Client
    /// got can predate it — the switch carries it from the run's own report,
    /// which this Client hears a moment later — so reading it here would carry a
    /// stale value to the new run either way. The run the switch creates reports
    /// the mute the Owner handed it, and that report is what the Client takes.
    /// Nothing plays means nothing is handed off, so nothing is armed, and
    /// neither does a local audio slot: the switch hands off video only, so an
    /// armed adoption there would outlive it and answer the next run instead.
    fn arm_handoff_mute_adoption(&mut self) {
        let status = self.local_queue_player().status_snapshot();
        self.window_video.mute_adoption =
            (status.active && !self.local_slot_is_audio()).then_some(status.sequence_generation);
    }

    /// Whether the local queue's active slot holds audio, the one slot kind a
    /// window video route switch hands nothing over for. A slot the Client
    /// cannot resolve is not known to be audio, so it counts as a video run.
    fn local_slot_is_audio(&self) -> bool {
        self.local_view.active_slot_id().is_some_and(|slot_id| {
            self.local_view
                .slot(slot_id)
                .is_some_and(|slot| slot.item.is_audio())
        })
    }

    /// Forget the armed adoption: a mute the user asks for is theirs, so the
    /// replacement run's report must not answer it (invariant 42).
    pub(in crate::app) fn disarm_handoff_mute_adoption(&mut self) {
        self.window_video.mute_adoption = None;
    }

    /// Report whether this Client's window can host the mpv core of a video
    /// playback run (design D7): the intent a Client calls once its renderer is
    /// usable, and again with `false` when it goes away.
    ///
    /// The core offers the route when `available` and the `video_in_window`
    /// setting are both true and the Owner advertises the capability, and
    /// withdraws it when that stops holding. A state the link was already sent
    /// sends nothing.
    pub fn set_window_video_route_offer(&mut self, available: bool) {
        self.window_video.route_offer.available = available;
        self.sync_window_video_route_offer();
    }

    /// Take the Owner's request that this Client's window host a playback run's
    /// mpv core (design D7). The request is handed out once: a Client drains it
    /// after each tick and pushes it to its window.
    pub fn take_window_video_core_request(&mut self) -> Option<WindowVideoCoreRequest> {
        self.window_video.core_request.take()
    }

    /// Store the Owner's request that this Client's window host the mpv core of
    /// `run` (the `PlayerEvent::WindowVideoCoreRequest` dispatch arm, design
    /// D7), until a Client takes it with
    /// [`App::take_window_video_core_request`]. The latest request replaces an
    /// untaken one: the Owner holds one route, so it has one run to host.
    pub(in crate::app) fn store_window_video_core_request(
        &mut self,
        run: u64,
        socket_path: String,
        options: Vec<String>,
    ) -> crate::app::dispatch::session::player_event::PlayerEventFlow {
        self.window_video.hosted_run = Some(run);
        self.window_video.core_request = Some(WindowVideoCoreRequest {
            run,
            socket_path,
            options,
        });
        crate::app::dispatch::session::player_event::PlayerEventFlow::Proceed
    }

    /// Stop the window's video route for a core request the Owner withdrew
    /// before the window answered it (review finding 4): no run will connect
    /// that core, so the window ends it, with its render thread, instead of
    /// holding both with no owner. A withdrawal for another run leaves this
    /// window's request alone, so two requests cannot stop each other.
    pub(in crate::app) fn withdraw_window_video_core_request(
        &mut self,
        run: u64,
    ) -> crate::app::dispatch::session::player_event::PlayerEventFlow {
        if self.window_video.hosted_run == Some(run) {
            self.window_video.hosted_run = None;
            self.window_video.core_request = None;
            self.window_video.stop_video_route = true;
        }
        crate::app::dispatch::session::player_event::PlayerEventFlow::Proceed
    }

    /// Take the one-shot stop flag, so the Client stops the window's video route
    /// and returns the stage to the still. The daemon-lost edge and the Owner's
    /// withdrawal of a core request both raise it.
    pub fn take_stop_video_route(&mut self) -> bool {
        mem::take(&mut self.window_video.stop_video_route)
    }

    /// Answer the Owner's core request for `run` (design D7): `Ok(())` when the
    /// window holds the run's mpv core and its IPC socket listens, `Err(reason)`
    /// with the text the Owner fails the run with. `false` when this Client
    /// holds no local Owner link to answer on.
    pub fn reply_window_video_core(&mut self, run: u64, result: Result<(), String>) -> bool {
        self.local_owner_link().is_some_and(|owner| match result {
            Ok(()) => owner.remote().send_window_video_core_ready(run),
            Err(reason) => owner.remote().send_window_video_core_failed(run, &reason),
        })
    }

    /// Send the route offer, or its withdraw, when the local Owner link should
    /// hold something other than what it was last sent (design D7): the
    /// Client's reported availability, the `video_in_window` setting, the
    /// Owner's advertised capability, and the connection that send went out on.
    ///
    /// Called on the intent, on the toggle's fallback for an Owner without the
    /// handoff capability, and per tick, so a re-attached Owner link is offered
    /// the route again — a new connection holds no offer, because the Owner
    /// clears the route with the connection that made it.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned: a
    /// writer panicked holding it, and the cached configuration cannot be
    /// trusted.
    pub(in crate::app) fn sync_window_video_route_offer(&mut self) {
        let connection = self.local_owner_connections;
        let held = self
            .window_video
            .route_offer
            .sent
            .filter(|(on, _)| *on == connection)
            .map(|(_, offered)| offered);
        let Some(owner) = self.local_owner_link() else {
            return;
        };
        let wants = self.window_video_route_available() && self.video_in_window();
        // A withdraw is owed only for an offer this connection took: the Owner
        // holds nothing else from this Client.
        if held.unwrap_or(false) == wants {
            return;
        }
        let sent = if wants {
            owner.remote().send_window_video_route_offer()
        } else {
            owner.remote().send_window_video_route_withdraw()
        };
        // A closed channel keeps the state, so the next tick tries again.
        if sent {
            self.window_video.route_offer.sent = Some((connection, wants));
        }
    }
}
