//! The window video route's Client half (`add-gui-inline-video` design D7): the
//! availability a Client reports for its window, what the local Owner link was
//! last sent, and the one core request the Owner asks that window to host.
//!
//! The Owner holds at most one route, so the offer and its withdraw are the
//! whole Client-side lifetime. The core names no Client: a Client that has no
//! window never reports availability, and its Hello never claims the
//! capability, so no traffic is ever gated on a Client kind.

use std::mem;

use crate::app::App;
use mbv_ctrl::CTRL_CAP_WINDOW_VIDEO_ROUTE;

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
    /// A one-shot flag: the daemon-lost edge sets it so the Client stops the
    /// window's video route and returns the stage to the still.
    pub(in crate::app) stop_video_route: bool,
}

impl App {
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
    ) {
        self.window_video.core_request = Some(WindowVideoCoreRequest {
            run,
            socket_path,
            options,
        });
    }

    /// Take the one-shot stop flag the daemon-lost edge set, so the Client
    /// stops the window's video route and returns the stage to the still.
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
    /// Called on the intent, on the setting's toggle, and per tick, so a
    /// re-attached Owner link is offered the route again — a new connection
    /// holds no offer, because the Owner clears the route with the connection
    /// that made it.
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
        let wants = self.window_video.route_offer.available
            && self.config.lock().unwrap().video_in_window
            && owner.remote().supports(CTRL_CAP_WINDOW_VIDEO_ROUTE);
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
