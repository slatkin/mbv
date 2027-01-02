use std::path::PathBuf;

use crate::app::dispatch::notify::ToastSeverity;
use crate::app::state::events::{LibEvent, MusicEvent};
use crate::app::{
    App, ConfirmAction, ConfirmModal, PendingQueueAction, QueueLink, SavePlaylistDialog,
    SavePlaylistStage,
};
use mbv_ui_msg::{Key, KeyEvent};

impl App {
    /// Shared dispatcher for the confirmation modal: matches on which
    /// `ConfirmAction` is pending and re-uses each action's existing effect.
    /// Only Enter (and Esc on the session-switch hand-off fork) answers;
    /// every other key is a no-op that leaves the modal mounted.
    pub fn apply_confirm_action(&mut self, action: ConfirmAction, key: KeyEvent) -> bool {
        match action {
            ConfirmAction::ClearQueue => self.confirm_clear_queue(key),
            ConfirmAction::RemoveActiveQueueItem(pos) => {
                self.confirm_remove_active_queue_item_for_key(pos, key);
            }
            ConfirmAction::RemoveActiveQueueSelection { link, slot_ids } => {
                if key.code == Key::Enter {
                    self.confirm_remove_active_queue_selection(link, &slot_ids);
                }
            }
            ConfirmAction::RescanLibrary(lib_idx) => self.confirm_rescan_library(lib_idx, key),
            ConfirmAction::SaveOverwritePlaylist { existing_id, name } => {
                self.confirm_save_overwrite_playlist(&existing_id, name, key);
            }
            ConfirmAction::DeletePlaylist { id, name } => {
                self.confirm_delete_playlist(id, name, key);
            }
            ConfirmAction::RemoveFeedSubscription(index) => {
                self.confirm_remove_feed_subscription(index, key);
            }
            ConfirmAction::RemoveEmby => self.confirm_remove_emby(key),
            ConfirmAction::RemoveAudiobookshelf => self.confirm_remove_audiobookshelf(key),
            ConfirmAction::RemoveSubsonic => self.confirm_remove_subsonic(key),
            ConfirmAction::RemoveOpds => self.confirm_remove_opds(key),
            ConfirmAction::RemoveSnapcast => self.confirm_remove_snapcast(key),
            ConfirmAction::PlayLocallyInstead => self.confirm_play_locally(key),
            // The session-switch hand-off fork: Enter selects the Session as
            // the owner's playback output; Esc runs the plain switch, which
            // stops no playback.
            ConfirmAction::HandOffPlaybackToSession { device_id, name } => {
                self.confirm_hand_off_playback_to_session(&device_id, &name, key);
            }
            // The continue-playback confirm (confirm-output-handoff): Enter
            // (Yes) runs the selection's hand-off; Esc and every other key
            // cancel — nothing changes and the current output keeps playing.
            ConfirmAction::ContinueOutputHandOff {
                target,
                name,
                switch_only,
            } => {
                self.confirm_continue_output_hand_off(target.as_ref(), &name, switch_only, key);
            }
            // The close control's prompt (gui-named-queues design D8): Enter
            // sends the close to the local Owner, and any other answer — Esc
            // above all — changes nothing.
            ConfirmAction::CloseNamedQueue(queue) => {
                if key.code == Key::Enter {
                    let _ = self.send_named_queue_close(queue);
                }
            }
            // The Filesystem delete confirm (change
            // `filesystem-item-rename-delete`, task 2.3): Enter re-checks
            // eligibility and spawns the Trash worker; every other key leaves
            // the modal mounted.
            ConfirmAction::DeleteFilesystemItems(targets) => {
                if key.code == Key::Enter {
                    self.confirm_delete_filesystem_items(targets);
                }
            }
        }
        false
    }

    /// The confirmed Filesystem Trash move (change
    /// `filesystem-item-rename-delete`, task 2.3, design D3): every target is
    /// re-validated through [`App::filesystem_item_target`] against the live
    /// configuration and folder runtime, because the list may have changed
    /// while the modal was up. When any target is no longer eligible, an error
    /// toast shows and no worker starts. Otherwise a worker thread runs the
    /// Trash seam over every added folder, readable or not, then increases the
    /// change counter and sends `MusicEvent::FilesystemDeleted`.
    fn confirm_delete_filesystem_items(
        &mut self,
        targets: Vec<mbv_ui_model::filesystem::FilesystemItemTarget>,
    ) {
        let mut entries = Vec::with_capacity(targets.len());
        for target in &targets {
            if self
                .filesystem_item_target(&target.library, &target.path, target.kind)
                .is_none()
            {
                self.flash(
                    "An item can no longer be moved to Trash".to_string(),
                    ToastSeverity::Error,
                );
                return;
            }
            entries.push(mbv_filesystem::LibraryEntry {
                library: PathBuf::from(&target.library),
                path: PathBuf::from(&target.path),
            });
        }
        let added_folders = self.filesystem_added_folders();
        let generation = self.filesystem_runtime.gate.generation();
        let reads = self.filesystem_music.reads();
        let tx = self.inbox.library_sender();
        std::thread::spawn(move || {
            let result = (reads.trash)(&added_folders, &entries);
            // Increase the affected library counters only when at least one
            // item moved to Trash and before the event is sent, so a list read
            // that overlapped the move reads again instead of sending stale
            // rows (design D3), while a failed batch disturbs nothing.
            if let Ok(outcome) = &result
                && !outcome.trashed.is_empty()
            {
                let trashed: Vec<&std::path::Path> =
                    outcome.trashed.iter().map(PathBuf::as_path).collect();
                reads.note_change_for_paths(&added_folders, &trashed);
            }
            let _ = tx.send(LibEvent::Music(MusicEvent::FilesystemDeleted {
                generation,
                targets,
                result,
            }));
        });
    }

    fn confirm_clear_queue(&mut self, key: KeyEvent) {
        if key.code == Key::Enter {
            self.execute_pending_queue_action(PendingQueueAction::ClearQueue);
        }
    }

    fn confirm_remove_active_queue_item_for_key(&mut self, pos: usize, key: KeyEvent) {
        if key.code == Key::Enter {
            self.confirm_remove_active_queue_item(pos);
        }
    }

    fn confirm_rescan_library(&mut self, lib_idx: usize, key: KeyEvent) {
        if key.code == Key::Enter {
            self.trigger_lib_rescan(lib_idx);
        }
    }

    fn confirm_save_overwrite_playlist(&mut self, existing_id: &str, name: String, key: KeyEvent) {
        match key.code {
            Key::Enter => self.do_overwrite_playlist(existing_id, &name),
            Key::Esc => self.open_save_playlist_dialog(SavePlaylistDialog {
                input: name,
                stage: SavePlaylistStage::EnterName,
            }),
            _ => {}
        }
    }

    fn confirm_delete_playlist(&mut self, id: String, name: String, key: KeyEvent) {
        if key.code == Key::Enter {
            self.spawn_delete_playlist(id, name);
        }
    }

    fn confirm_remove_feed_subscription(&mut self, index: usize, key: KeyEvent) {
        if key.code == Key::Enter {
            self.remove_feed_confirmed(index);
        }
    }

    fn confirm_remove_emby(&mut self, key: KeyEvent) {
        if key.code == Key::Enter {
            self.remove_emby_confirmed();
        }
    }

    fn confirm_remove_audiobookshelf(&mut self, key: KeyEvent) {
        if key.code == Key::Enter {
            self.remove_audiobookshelf_confirmed();
        }
    }

    fn confirm_remove_snapcast(&mut self, key: KeyEvent) {
        if key.code == Key::Enter {
            self.remove_snapcast_confirmed();
        }
    }

    fn confirm_remove_subsonic(&mut self, key: KeyEvent) {
        if key.code == Key::Enter {
            self.remove_subsonic_confirmed();
        }
    }

    fn confirm_remove_opds(&mut self, key: KeyEvent) {
        if key.code == Key::Enter {
            self.remove_opds_confirmed();
        }
    }

    fn confirm_play_locally(&mut self, key: KeyEvent) {
        match key.code {
            Key::Enter => {
                self.play_pending_local_play();
            }
            Key::Esc => {
                self.queue_deferrals.cancel_local_play();
            }
            _ => {}
        }
    }

    /// Confirmed removal of a multi-select that includes the now-playing
    /// row: leave the displayed queue untouched, stop playback, then remove
    /// every named slot in one owner edit from the resulting `Stopped`
    /// event. When the now-playing row left the selection while the modal
    /// was up, the remainder is a plain batch edit with no stop.
    fn confirm_remove_active_queue_selection(
        &mut self,
        link: QueueLink,
        slot_ids: &[mbv_queue::QueueSlotId],
    ) {
        let live: Vec<mbv_queue::QueueSlotId> = slot_ids
            .iter()
            .copied()
            .filter(|slot_id| self.slot_index(link, *slot_id).is_some())
            .collect();
        if live.is_empty() {
            return;
        }
        let still_needs = live
            .iter()
            .any(|slot_id| self.queue_slot_needs_active_confirm(link, *slot_id));
        if !still_needs {
            self.remove_slots_from_queue(self.queue_target(link), &live);
            return;
        }
        self.pending_delete_selection = Some(live);
        // The removal is deferred to the shown owner's own `Stopped`, so the
        // stop names that owner: the active link may be a connected peer's
        // playback, which the removal never touches (design D7 of
        // `gui-named-queues`).
        self.shown_queue_owner_player().stop();
        if self.local_queue_metadata_applies(link) {
            self.queue_dirty = true;
        }
        self.advance_queue_epoch();
    }

    /// Confirmed removal of the active queue item at `pos`: leave the
    /// displayed queue untouched, stop playback, then remove the slot through
    /// the Player owner from the resulting `Stopped` event.
    fn confirm_remove_active_queue_item(&mut self, pos: usize) {
        let link = self.playing_queue_link();
        let slot_id = self.queue_for_link_mut(link).slot_id_at(pos);
        if let Some(slot_id) = slot_id {
            self.pending_delete_slot = Some(slot_id);
            // As above: the deferred removal belongs to the shown owner's
            // `Stopped`, so this stop reaches the shown owner's playback.
            self.shown_queue_owner_player().stop();
            if self.local_queue_metadata_applies(link) {
                self.queue_dirty = true;
            }
            self.advance_queue_epoch();
        }
    }

    /// Show the clear-queue confirmation modal (called from `QueueIntent::Clear`).
    pub fn request_clear_queue(&mut self) {
        let link = self.playing_queue_link();
        // Legacy `handle_key_clear_queue_prompt` refused a Queue-focused remote
        // link outright, which also swallowed `c` for a socket-attached mbvd
        // whose queue the confirm's `y` handler can clear. The direct-remote
        // daemon queue falls through to the same prompt a local queue gets.
        if self.queue_for_link(link).total_queue_len() == 0 {
            return;
        }
        self.ask_confirm(ConfirmModal::two_button(
            "Clear the queue?".into(),
            "Confirm",
            "Cancel",
            ConfirmAction::ClearQueue,
        ));
    }
}

#[cfg(test)]
mod tests;
