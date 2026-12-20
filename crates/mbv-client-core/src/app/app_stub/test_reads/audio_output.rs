//! The Speaker control's test seams (design D8 and D9 of `output-priority`):
//! the output-device state a Client's test seeds, and the shown owner's volume
//! the dropdown's Left/Right steps read.

use crate::app::App;

impl App {
    /// Publish `state` as the local Owner's newest output-device state, as a
    /// drain of its `CtrlEvent::OutputDevices` leaves it.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_audio_output_snapshot_for_test(&mut self, state: mbv_ctrl::OutputDevicesState) {
        self.audio_output_state = Some(state);
    }

    /// Hold `priority` as this Client's saved Output priority, as a load of
    /// `[output_priority]` leaves it (design D8 of `output-priority`).
    ///
    /// # Panics
    ///
    /// Panics while writing the configuration when its lock is poisoned: a
    /// writer panicked holding it.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_output_priority_for_test(&mut self, priority: mbv_config::OutputPriority) {
        self.config.lock().unwrap().output_priority = priority;
    }

    /// Hold `volume` as the shown Player owner's reported volume, so a test
    /// reads the step the dropdown's Left and Right send.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_played_volume_for_test(&mut self, volume: i64) {
        self.player.update_status(|status| status.volume = volume);
    }

    /// Hold `volume_max` as the shown Player owner's reported maximum, so a
    /// test reads the range end the dropdown paints.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_played_volume_max_for_test(&mut self, volume_max: i64) {
        self.player
            .update_status(|status| status.volume_max = volume_max);
    }

    /// Hold the shown Player owner as muted, as its mute key leaves it: the
    /// held preference and the reported state both, so the mute row paints
    /// checked and the volume row still reads the level it changes.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_played_mute_for_test(&mut self, muted: bool) {
        self.mute_on = muted;
        self.player.update_status(|status| status.muted = muted);
    }
}
