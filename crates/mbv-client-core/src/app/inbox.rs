//! The App's one event mailbox (design D1 of `event-driven-core-mailbox`).
//!
//! Every asynchronous event that a family of workers reports to `App` travels
//! through `AppInbox::rx`. A read moves the ready events to the back of
//! `deferred`, then takes the first event of the wanted kind. Events of one
//! kind keep their order, and an event of another kind is never dropped.

use crate::app::state::events::SessionEvent;
use crate::app::state::types::cast::CastEvent;
use std::collections::VecDeque;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// An asynchronous event that reaches `App` through the mailbox.
pub(in crate::app) enum AppEvent {
    Sessions(SessionEvent),
    Cast(CastEvent),
    NotifAction(String),
}

/// A cloneable handle onto the mailbox. `send` returns `false` only when the
/// receiving `App` is gone.
#[derive(Clone)]
pub(in crate::app) struct AppEventSender {
    tx: mpsc::Sender<AppEvent>,
}

impl AppEventSender {
    pub(in crate::app) fn send(&self, event: AppEvent) -> bool {
        self.tx.send(event).is_ok()
    }
}

/// A sender for one family: it wraps each value in that family's `AppEvent`
/// variant, so a worker sends its own event type unchanged.
pub(in crate::app) struct FamilySender<T> {
    sender: AppEventSender,
    wrap: fn(T) -> AppEvent,
}

impl<T> Clone for FamilySender<T> {
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
            wrap: self.wrap,
        }
    }
}

impl<T> FamilySender<T> {
    pub(in crate::app) fn send(&self, event: T) -> bool {
        self.sender.send((self.wrap)(event))
    }
}

/// The receiving half of the mailbox, owned by `App`.
pub(in crate::app) struct AppInbox {
    tx: mpsc::Sender<AppEvent>,
    rx: mpsc::Receiver<AppEvent>,
    deferred: VecDeque<AppEvent>,
}

impl AppInbox {
    pub(in crate::app) fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            deferred: VecDeque::new(),
        }
    }

    pub(in crate::app) fn sender(&self) -> AppEventSender {
        AppEventSender {
            tx: self.tx.clone(),
        }
    }

    pub(in crate::app) fn sessions_sender(&self) -> FamilySender<SessionEvent> {
        FamilySender {
            sender: self.sender(),
            wrap: AppEvent::Sessions,
        }
    }

    pub(in crate::app) fn cast_sender(&self) -> FamilySender<CastEvent> {
        FamilySender {
            sender: self.sender(),
            wrap: AppEvent::Cast,
        }
    }

    pub(in crate::app) fn notif_action_sender(&self) -> FamilySender<String> {
        FamilySender {
            sender: self.sender(),
            wrap: AppEvent::NotifAction,
        }
    }

    /// The next Sessions event. Ready events move to `deferred` first.
    pub(in crate::app) fn next_session(&mut self) -> Option<SessionEvent> {
        self.collect_ready();
        self.take_deferred_session()
    }

    /// The next cast event. Ready events move to `deferred` first.
    pub(in crate::app) fn next_cast(&mut self) -> Option<CastEvent> {
        self.collect_ready();
        let index = self
            .deferred
            .iter()
            .position(|event| matches!(event, AppEvent::Cast(_)))?;
        match self.deferred.remove(index)? {
            AppEvent::Cast(event) => Some(event),
            event @ (AppEvent::Sessions(_) | AppEvent::NotifAction(_)) => {
                self.deferred.insert(index, event);
                None
            }
        }
    }

    /// The next notification action. Ready events move to `deferred` first.
    pub(in crate::app) fn next_notif_action(&mut self) -> Option<String> {
        self.collect_ready();
        let index = self
            .deferred
            .iter()
            .position(|event| matches!(event, AppEvent::NotifAction(_)))?;
        match self.deferred.remove(index)? {
            AppEvent::NotifAction(action) => Some(action),
            event @ (AppEvent::Sessions(_) | AppEvent::Cast(_)) => {
                self.deferred.insert(index, event);
                None
            }
        }
    }

    /// The first Sessions event already in `deferred`, without reading `rx`.
    pub(in crate::app) fn take_deferred_session(&mut self) -> Option<SessionEvent> {
        let index = self
            .deferred
            .iter()
            .position(|event| matches!(event, AppEvent::Sessions(_)))?;
        match self.deferred.remove(index)? {
            AppEvent::Sessions(event) => Some(event),
            event @ (AppEvent::Cast(_) | AppEvent::NotifAction(_)) => {
                self.deferred.insert(index, event);
                None
            }
        }
    }

    /// Wait up to `timeout` for the next Sessions event on `rx`. Events of
    /// other kinds that arrive meanwhile go to the back of `deferred`.
    pub(in crate::app) fn recv_session_timeout(
        &mut self,
        timeout: Duration,
    ) -> Option<SessionEvent> {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(remaining) {
                Ok(AppEvent::Sessions(event)) => return Some(event),
                Ok(other) => self.deferred.push_back(other),
                Err(_) => return None,
            }
        }
    }

    /// Move every event ready on `rx` to the back of `deferred`, in arrival order.
    fn collect_ready(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            self.deferred.push_back(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_sessions_leaves_other_kinds_in_deferred_in_order() {
        let mut inbox = AppInbox::new();
        let sender = inbox.sender();
        sender.send(AppEvent::NotifAction("first".into()));
        sender.send(AppEvent::Sessions(SessionEvent::Error("one".into())));
        sender.send(AppEvent::Cast(CastEvent::DiscoveryCompleted(Vec::new())));
        sender.send(AppEvent::Sessions(SessionEvent::Error("two".into())));

        let taken = inbox.next_session();

        assert!(matches!(taken, Some(SessionEvent::Error(text)) if text == "one"));
        assert_eq!(inbox.deferred.len(), 3);
        assert!(matches!(&inbox.deferred[0], AppEvent::NotifAction(action) if action == "first"));
        assert!(matches!(&inbox.deferred[1], AppEvent::Cast(_)));
        assert!(matches!(
            &inbox.deferred[2],
            AppEvent::Sessions(SessionEvent::Error(text)) if text == "two"
        ));
    }
}
