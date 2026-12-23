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
    /// The unrelayed Search pair a Client's test pushes answers onto. The
    /// production `search_rx` crosses a waking relay thread, so a test's send
    /// is not visible to a drain on the same thread; this pair never does.
    #[cfg(any(test, feature = "test"))]
    pub(in crate::app) search_test_tx: mpsc::Sender<GlobalSearchResponse>,
    /// The receiving half of the unrelayed test pair.
    #[cfg(any(test, feature = "test"))]
    pub(in crate::app) search_test_rx: mpsc::Receiver<GlobalSearchResponse>,
}

impl RuntimeChannels {
    pub(in crate::app) fn new() -> Self {
        let (lib_tx, lib_rx) = mpsc::channel();
        let (search_tx, search_rx) = mpsc::channel();
        let (sessions_tx, sessions_rx) = mpsc::channel();
        let (cast_tx, cast_rx) = mpsc::channel();
        let (notif_action_tx, notif_action_rx) = mpsc::channel();
        #[cfg(any(test, feature = "test"))]
        let (search_test_tx, search_test_rx) = mpsc::channel();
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
            #[cfg(any(test, feature = "test"))]
            search_test_tx,
            #[cfg(any(test, feature = "test"))]
            search_test_rx,
        }
    }
}
