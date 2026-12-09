//! The Service dispatch the singleton Services repeat: stopping the active item
//! of one Service, dropping the queue memory it owned, and reporting a refused
//! local-Owner setup signal. Only the `ServiceKind`, and how a Service reaches
//! the local Owner, differs.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use mbv_queue::ServiceKind;

impl App {
    /// Stop the active item when it belongs to `kind`, so a replacement or a
    /// removal never leaves the Owner playing a stream its setup no longer
    /// builds.
    pub(in crate::app) fn stop_active_service_playback(&mut self, kind: ServiceKind) {
        let active_index = self.player.status_snapshot().current_idx;
        let active_is_kind = self
            .playback_queue()
            .item_at(active_index)
            .is_some_and(|item| item.service_kind() == Some(kind));
        if active_is_kind {
            self.player.stop();
        }
    }

    /// Stop a playing item of `kind` and remove every slot of it from the
    /// Client's queues, with the transient queue edits that named them: a
    /// pending delete, its selection, and the dirty flag go with the slots.
    pub(in crate::app) fn clear_service_queue_memory(&mut self, kind: ServiceKind) {
        self.stop_active_service_playback(kind);
        self.remove_queue_slots_where(|item| item.service_kind() == Some(kind));
        self.pending_delete_slot = None;
        self.pending_delete_selection = None;
        self.queue_dirty = false;
    }

    /// Report the answer to a Service's local-Owner setup signal: a refusal
    /// flashes its text as a warning, because the user has to restart the
    /// Owner. A Service keeps its own way of reaching that Owner (Audiobookshelf
    /// calls the daemon signal directly, Subsonic through its recording seam),
    /// and shares only this answer.
    pub(in crate::app) fn report_refused_owner_signal(&mut self, result: Result<(), String>) {
        if let Err(error) = result {
            self.flash(error, ToastSeverity::Warning);
        }
    }
}
