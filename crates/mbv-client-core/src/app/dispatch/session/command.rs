use crate::app::{App, SessionEvent};
impl App {
    /// Advances whenever queue identity or state is replaced, so in-flight
    /// playlist mutations can detect stale completions.
    pub(in crate::app) fn advance_queue_epoch(&mut self) {
        self.queue_epoch.advance();
    }

    /// Counts a sessions load that reached its fetch. Test builds keep the
    /// count for the `sessions_load_starts_for_test` seam.
    #[cfg(any(test, feature = "test"))]
    fn note_sessions_load_start(&mut self) {
        self.sessions_load_starts = self.sessions_load_starts.saturating_add(1);
    }

    #[cfg(not(any(test, feature = "test")))]
    fn note_sessions_load_start(&mut self) {}

    pub fn spawn_sessions_load(&mut self) {
        if self.sessions_loading {
            return;
        }
        self.sessions_loading = true;
        let Some(client) = self.emby_snapshot() else {
            // Nothing is in flight without a client: the flag must not stay
            // set, or every later load would be skipped as a duplicate.
            self.sessions_loading = false;
            return;
        };
        self.note_sessions_load_start();
        let tx = self.inbox.sessions_sender();
        std::thread::spawn(move || match client.get_sessions() {
            Ok(sessions) => {
                let _ = tx.send(SessionEvent::Loaded { sessions });
            }
            Err(e) => {
                let _ = tx.send(SessionEvent::Error(e.to_string()));
            }
        });
    }
}
