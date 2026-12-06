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

    /// Toggle the shown Player owner's mute (design D5 of
    /// `local-audio-output`): the Speaker dropdown's mute row sends this
    /// intent, the same shown-Player-owner path the mute key takes, so the
    /// pointer path does not depend on a key dispatch.
    pub fn toggle_player_mute(&mut self) {
        crate::app::LocalPlaybackTarget::toggle_command_mute(self);
    }
}
