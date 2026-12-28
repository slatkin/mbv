//! The Player-link, queue, and Home facts a Client changes, and the Settings
//! destination write that a reset pairs with the presentation defaults.
//!
//! The Player-link writes name the link and the intent, never the proxy the
//! core holds.

use crate::app::App;
use mbv_ctrl::CtrlCmd;

impl App {
    /// Report the pinned-window state and its hidden panel state on the local
    /// Owner link (design D12 of `add-gui-pin-window`): the suspended home link
    /// while attached to a peer, else the current link while local. `false` when
    /// attached to a peer with no home link, where no local Owner receives it.
    pub fn report_pinned_window(&mut self, pinned: bool, hidden: bool) -> bool {
        self.local_owner_link().is_some_and(|owner| {
            owner.send_ctrl_cmd(CtrlCmd::ReportPinnedWindow { pinned, hidden })
        })
    }

    /// Report the Player owner this Client follows on the local Owner link
    /// (design D6 of `owner-publishes-remote-mpris`): the local Owner publishes
    /// that owner's playback, so the Client says which endpoint it controls,
    /// and `None` says it follows nothing. The same endpoint again is no
    /// change, so the Owner keeps the link it holds. Best-effort, and no report
    /// at all when this Client holds no local link or the local Owner predates
    /// `remote-follow`.
    pub(in crate::app) fn report_followed_owner(&self, endpoint: Option<String>) {
        if let Some(owner) = self
            .local_owner_link()
            .filter(|owner| owner.remote().supports(mbv_ctrl::CTRL_CAP_REMOTE_FOLLOW))
        {
            let _ = owner.send_ctrl_cmd(CtrlCmd::FollowRemoteOwner { endpoint });
        }
    }

    /// How many Owner connections this Client has opened to its local Owner. A
    /// Client compares it across ticks to learn that its pinned fact needs a
    /// re-report on the new connection (`gui-pin-window` D12).
    #[must_use]
    pub fn local_owner_connections(&self) -> u64 {
        self.local_owner_connections
    }

    /// Count one Owner connection this Client opened to its local Owner.
    pub(in crate::app) fn note_local_owner_connection(&mut self) {
        self.local_owner_connections = self.local_owner_connections.saturating_add(1);
    }

    /// Hold the cover-paint size of the queue card as the geometry
    /// checkpoint. The card painter supplies the size it painted, and passes
    /// `measure` `false` for a paint through the dimmed backdrop's halfblock
    /// fallback (#451): its hardcoded font grid measures cells differently,
    /// so recording it would move the checkpoint on every modal open and
    /// close.
    pub fn record_card_size(&mut self, height: u16, width: u16, measure: bool) {
        if measure {
            self.images.record_card_size(height, width);
        }
    }

    /// Arm the one-shot cursor re-anchor that follows an explicit jump to the
    /// now-playing row.
    pub fn reanchor_queue_cursor_to_playing(&mut self) {
        self.pending_queue_cursor_reanchor = Some(self.playing_queue_link());
    }

    /// Move the queue cursor to the playing slot at `current_idx`: the user
    /// jumped to the now-playing row, so the cursor follows it.
    pub fn move_queue_cursor_to_playing_slot(&mut self, current_idx: usize) {
        self.playback_queue_mut().set_cursor(current_idx);
    }

    /// Mark Home's Continue Watching snapshot as loading: the launch load is in
    /// flight, so the first frame paints the loading presentation.
    pub fn begin_home_load(&mut self) {
        self.home_content.loading = true;
    }

    /// Settle Home's Continue Watching snapshot: the launch load answered, so no
    /// frame paints it as loading.
    pub fn finish_home_load(&mut self) {
        self.home_content.loading = false;
    }

    /// Drop the in-flight marker of the album tracks fetched for `album_id`
    /// without caching them: the fetch ended but holds no tracks, so the next
    /// push may ask for them again.
    pub fn abandon_album_tracks_fetch(&mut self, album_id: &str) {
        self.album_tracks_loading.remove(album_id);
    }
}
