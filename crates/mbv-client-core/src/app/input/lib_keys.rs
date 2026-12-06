use crate::app::App;

impl App {
    pub(in crate::app) fn adjust_volume(&mut self, delta: i64) {
        crate::app::LocalPlaybackTarget::adjust_volume(self, delta);
    }

    /// Set the shown Player owner's volume to `percent` (design D5 of
    /// `local-audio-output`): the dropdown's slider sends this absolute
    /// intent, clamped to the shown status's `0..=volume_max`.
    pub fn set_player_volume(&mut self, percent: i64) {
        crate::app::LocalPlaybackTarget::set_volume(self, percent);
    }
}
