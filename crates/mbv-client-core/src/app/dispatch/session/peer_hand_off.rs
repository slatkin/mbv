//! Which hand-off a Session row gets when it names another Player owner
//! (`mbvd`, or another machine's Owner): the Emby Session output loads Emby
//! items only, so every other slot copies the local Owner's queue to the
//! Session's own Player owner instead. The row's switch answer, the prompt's
//! raise, and the Emby Session output selection stay in `switch` and
//! `output_handoff`.

use crate::app::App;

impl App {
    /// Whether the local Owner's active slot is an Emby item: the only kind
    /// the Emby Session output can load (spec "An Emby Session plays only Emby
    /// items it can play"). No active slot counts as not Emby, so the peer
    /// hand-off path asks and reports for itself.
    pub(in crate::app) fn local_owner_active_item_is_emby(&self) -> bool {
        self.local_view
            .active_slot_id()
            .and_then(|slot_id| self.local_view.slot(slot_id))
            .is_some_and(|slot| matches!(slot.item, mbv_queue::QueueItem::Emby(_)))
    }

    /// Copy the local Owner's queue to a Session that is another Player owner
    /// (it advertises a direct endpoint): its own Player owner plays the
    /// queue, so the hand-off carries every Service kind that peer admits,
    /// with the Queue credentials those items need, and the Client ends
    /// attached to the peer as by Connect. Returns whether the transfer was
    /// staged: `false` means it refused before anything was opened, staged, or
    /// sent, and the caller keeps its own path.
    pub(in crate::app) fn hand_off_queue_to_session(
        &mut self,
        sess: &mbv_emby::SessionInfo,
    ) -> bool {
        if !self.session_has_direct_endpoint(sess) {
            return false;
        }
        let target = mbv_ui_model::panel_targets::SessionTargetKey::Emby(sess.id.clone());
        if !self.begin_queue_transfer(
            crate::app::state::queue_transfer::QueueTransferDirection::HandOff,
            &target,
        ) {
            return false;
        }
        tracing::info!(name: "sessions.output.handoff.queue_copy", target: "sessions", device = %sess.device_name, device_id = %sess.device_id, "handing the queue to the Session's own Player owner");
        // `pending_overlay` is a single slot: when the transfer staged a
        // populated-queue confirm modal, dismissing the Sessions sidebar here
        // would overwrite that modal and leave the transfer stranded.
        if self.pending_overlay.is_none() {
            self.request_sidebar_dismiss(mbv_ui_model::overlay::SidebarId::Sessions);
        }
        true
    }
}
