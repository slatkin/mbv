use crate::app::ClientWaker;
use crate::app::state::events::{LibEvent, SessionEvent};
use crate::app::state::types::cast::CastEvent;
use mbv_ui_model::search_sidebar::GlobalSearchResponse;
use std::sync::mpsc;

pub(in crate::app) struct RuntimeChannels {
    pub(in crate::app) lib_tx: mpsc::Sender<LibEvent>,
    pub(in crate::app) lib_rx: mpsc::Receiver<LibEvent>,
    pub(in crate::app) search_tx: mpsc::Sender<GlobalSearchResponse>,
    pub(in crate::app) search_rx: mpsc::Receiver<GlobalSearchResponse>,
    pub(in crate::app) sessions_tx: mpsc::Sender<SessionEvent>,
    pub(in crate::app) sessions_rx: mpsc::Receiver<SessionEvent>,
    pub(in crate::app) cast_tx: mpsc::Sender<CastEvent>,
    pub(in crate::app) cast_rx: mpsc::Receiver<CastEvent>,
    pub(in crate::app) notif_action_tx: mpsc::Sender<String>,
    pub(in crate::app) notif_action_rx: mpsc::Receiver<String>,
}

impl RuntimeChannels {
    pub(in crate::app) fn new() -> Self {
        let (lib_tx, lib_rx) = mpsc::channel();
        let (search_tx, search_rx) = mpsc::channel();
        let (sessions_tx, sessions_rx) = mpsc::channel();
        let (cast_tx, cast_rx) = mpsc::channel();
        let (notif_action_tx, notif_action_rx) = mpsc::channel();
        Self {
            lib_tx,
            lib_rx,
            search_tx,
            search_rx,
            sessions_tx,
            sessions_rx,
            cast_tx,
            cast_rx,
            notif_action_tx,
            notif_action_rx,
        }
    }

    /// Relay the Search receiver through the wake relay (design D2 of
    /// `expand-global-search-services`), so a landed Service's answer wakes the
    /// Client the way the Player's events do instead of waiting out the idle
    /// cadence.
    ///
    /// The test build keeps the raw pair: a test's own send must be readable by
    /// the drain that follows it on the same thread, and the relay thread would
    /// put it one hop behind.
    #[cfg(not(any(test, feature = "test")))]
    pub(in crate::app) fn with_waking_search(mut self, waker: &ClientWaker) -> Self {
        self.search_rx = crate::app::spawn_waking_relay(self.search_rx, waker.clone());
        self
    }

    /// The raw Search pair, with no relay between a send and the drain.
    #[cfg(any(test, feature = "test"))]
    pub(in crate::app) fn with_waking_search(self, _waker: &ClientWaker) -> Self {
        self
    }
}
