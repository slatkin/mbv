//! The test seams that inject Owner events. An Owner link's events reach
//! `App` through its mailbox (design D1 of `event-driven-core-mailbox`), so a
//! sender here pushes into that inbox, tagged with its link.

#[cfg(any(test, feature = "test"))]
use mbv_ctrl::player::PlayerEvent;

#[cfg(any(test, feature = "test"))]
use crate::app::App;
#[cfg(any(test, feature = "test"))]
use crate::app::inbox::{AppEventSender, LinkId, owner_player_event};

/// The App's mailbox is gone, so an event has no reader.
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
#[derive(Debug)]
pub struct LinkClosed;

/// The sender a test injects one link's Owner events through.
#[cfg(any(test, feature = "test"))]
#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct LinkEventSender {
    link: LinkId,
    sender: AppEventSender,
}

#[cfg(any(test, feature = "test"))]
impl LinkEventSender {
    /// Deliver `event` on the link. `Err` when the App is gone.
    pub fn send(&self, event: PlayerEvent) -> Result<(), LinkClosed> {
        if self.sender.send(owner_player_event(self.link, event)) {
            Ok(())
        } else {
            Err(LinkClosed)
        }
    }
}

#[cfg(any(test, feature = "test"))]
impl App {
    /// A new link id and the sender that injects its events into this App's
    /// mailbox. The id carries events only once a drain reads it as a live
    /// link.
    #[doc(hidden)]
    #[must_use]
    pub fn new_link_for_test(&mut self) -> (LinkId, LinkEventSender) {
        let link = LinkId::fresh();
        let sender = LinkEventSender {
            link,
            sender: self.inbox.sender(),
        };
        (link, sender)
    }

    /// Give the active link, and the suspended home link when one is
    /// suspended, fresh ids; return a sender for each. A test that injects
    /// Owner events on a stub-built App takes these.
    #[doc(hidden)]
    pub fn link_senders_for_test(&mut self) -> (LinkEventSender, Option<LinkEventSender>) {
        let (active, active_tx) = self.new_link_for_test();
        self.player_link = active;
        let home_pair = self
            .suspended_local
            .is_some()
            .then(|| self.new_link_for_test());
        let home_tx = home_pair.map(|(link, tx)| {
            if let Some(home) = self.suspended_local.as_mut() {
                home.player_link = link;
            }
            tx
        });
        (active_tx, home_tx)
    }
}
