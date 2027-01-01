//! The Player events of one Owner link. A link's events reach the Client
//! through [`LinkEvents`]; only this module reads its inside. The App-level
//! reads in `queue_link.rs` go through its methods, so its inside can change
//! without touching a caller.

use std::sync::mpsc;

use mbv_ctrl::player::PlayerEvent;

use crate::app::{App, ClientWaker};

/// The receiving end of one Owner link's Player events.
#[derive(Debug)]
pub struct LinkEvents {
    rx: mpsc::Receiver<PlayerEvent>,
}

impl LinkEvents {
    /// Wrap the receiver a connect returns. The link carries no wake relay
    /// until [`LinkEvents::waking`] applies one.
    pub(in crate::app) fn new(rx: mpsc::Receiver<PlayerEvent>) -> Self {
        Self { rx }
    }

    /// Take the next ready event without blocking.
    pub(in crate::app) fn try_recv(&mut self) -> Result<PlayerEvent, mpsc::TryRecvError> {
        self.rx.try_recv()
    }

    /// Wait up to `timeout` for the next event. `Err` is `Timeout` or
    /// `Disconnected`.
    pub(in crate::app) fn recv_timeout(
        &mut self,
        timeout: std::time::Duration,
    ) -> Result<PlayerEvent, mpsc::RecvTimeoutError> {
        self.rx.recv_timeout(timeout)
    }

    /// Relay this link through the wake relay (design D7 of
    /// `extract-client-core`): forwarded events reach the drain in order and
    /// each send wakes the Client. A link already behind a relay must not be
    /// wrapped again.
    pub(in crate::app) fn waking(self, waker: ClientWaker) -> Self {
        Self {
            rx: crate::app::spawn_waking_relay(self.rx, waker),
        }
    }
}

/// The receiving end of a link is gone, so an event has no reader.
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
#[derive(Debug)]
pub struct LinkClosed;

/// The sending end a test injects Owner events through.
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct LinkEventSender {
    tx: mpsc::Sender<PlayerEvent>,
}

#[cfg(any(test, feature = "test"))]
impl LinkEventSender {
    /// Deliver `event` on the link. `Err` when the link's receiver is gone.
    pub fn send(&self, event: PlayerEvent) -> Result<(), LinkClosed> {
        self.tx.send(event).ok().ok_or(LinkClosed)
    }
}

#[cfg(any(test, feature = "test"))]
impl LinkEvents {
    /// Block until the link delivers its next event, or its sender is gone.
    #[doc(hidden)]
    pub fn recv_for_test(&mut self) -> Result<PlayerEvent, mpsc::RecvError> {
        self.rx.recv()
    }

    /// A link with no relay, and the sender that feeds it.
    #[doc(hidden)]
    #[must_use]
    pub fn pair_for_test() -> (Self, LinkEventSender) {
        let (tx, rx) = mpsc::channel();
        (Self { rx }, LinkEventSender { tx })
    }
}

#[cfg(any(test, feature = "test"))]
impl App {
    /// A new link for a connect, switch, or probe call, and the sender that
    /// injects its events.
    #[doc(hidden)]
    #[must_use]
    pub fn new_link_for_test(&mut self) -> (LinkEvents, LinkEventSender) {
        LinkEvents::pair_for_test()
    }

    /// Replace the active link's receiver, and the suspended home link's when
    /// one is suspended, with fresh links; return a sender for each. A test
    /// that injects Owner events on a stub-built App takes these.
    #[doc(hidden)]
    pub fn link_senders_for_test(&mut self) -> (LinkEventSender, Option<LinkEventSender>) {
        let (active, active_tx) = LinkEvents::pair_for_test();
        self.player_rx = active;
        let home_tx = self.suspended_local.as_mut().map(|home| {
            let (events, tx) = LinkEvents::pair_for_test();
            home.player_rx = events;
            tx
        });
        (active_tx, home_tx)
    }
}
