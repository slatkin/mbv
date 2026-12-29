use crate::app::App;
use crate::app::dispatch::session::player_event::PlayerEventFlow;
use mbv_ctrl::player::PlayerEvent;
use mbv_ctrl::{AudiobookshelfBookProgressEvent, AudiobookshelfProgressEvent};

impl App {
    /// Apply one redacted Audiobookshelf progress event of either shape, so the
    /// playback dispatch hands both here in one arm. Neither shape changes the
    /// playhead's flow.
    pub(in crate::app) fn handle_progress_event(&mut self, event: PlayerEvent) -> PlayerEventFlow {
        match event {
            PlayerEvent::AudiobookshelfProgress(ev) => self.handle_audiobookshelf_progress(&ev),
            PlayerEvent::AudiobookshelfBookProgress(ev) => {
                self.handle_audiobookshelf_book_progress(&ev);
            }
            _ => {}
        }
        PlayerEventFlow::Proceed
    }

    pub(super) fn handle_audiobookshelf_progress(&mut self, ev: &AudiobookshelfProgressEvent) {
        // No client-side generation gate: the daemon drops stale updates before emitting, and its
        // generation counter is unrelated to this client's runtime generation.
        let current_time_seconds = mbv_emby_model::ticks_to_seconds(ev.position_ticks);
        self.reconcile_audiobookshelf_progress(
            &ev.library_item_id,
            &ev.episode_id,
            current_time_seconds,
            ev.is_finished,
        );
    }

    pub(super) fn handle_audiobookshelf_book_progress(
        &mut self,
        ev: &AudiobookshelfBookProgressEvent,
    ) {
        self.reconcile_audiobookshelf_book_progress(
            &ev.library_item_id,
            mbv_emby_model::ticks_to_seconds(ev.position_ticks),
            ev.is_finished,
        );
    }
}
