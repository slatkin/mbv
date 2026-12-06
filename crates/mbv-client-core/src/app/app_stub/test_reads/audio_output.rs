//! The Speaker control's test seams (design D4 and D8 of
//! `local-audio-output`): a worker stand-in that records what the App sends,
//! the live snapshot a Client's test seeds, and the shown owner's volume the
//! dropdown's Left/Right steps read. No test opens a `PipeWire` connection.

use std::sync::{Arc, Mutex};

use mbv_audio_output::{AudioOutputCommand, AudioOutputError, AudioOutputSnapshot};

use crate::app::App;
use crate::app::infra::audio_output::AudioOutputHandle;

/// The worker stand-in a Client's test drives: it records every command the
/// App sends and publishes no snapshot, so the ticks it answers change
/// nothing the test did not seed.
struct RecordingAudioOutput {
    commands: Arc<Mutex<Vec<AudioOutputCommand>>>,
}

impl AudioOutputHandle for RecordingAudioOutput {
    fn snapshot(&self) -> Result<Option<AudioOutputSnapshot>, AudioOutputError> {
        Ok(None)
    }

    fn send(&self, command: AudioOutputCommand) {
        self.commands
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(command);
    }

    fn stop(&mut self) {}
}

impl App {
    /// Install the recording worker stand-in and hand the test the commands it
    /// receives, in order: the device acts and the Snapclient match a Client's
    /// test asserts, with no `PipeWire` connection.
    #[cfg(any(test, feature = "test"))]
    pub fn install_audio_output_worker_for_test(&mut self) -> Arc<Mutex<Vec<AudioOutputCommand>>> {
        let commands = Arc::new(Mutex::new(Vec::new()));
        self.audio_output = Some(Box::new(RecordingAudioOutput {
            commands: Arc::clone(&commands),
        }));
        commands
    }

    /// Publish `snapshot` as the worker's live output state, as a drain of the
    /// worker's newest snapshot leaves it.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_audio_output_snapshot_for_test(&mut self, snapshot: AudioOutputSnapshot) {
        self.audio_output_snapshot = Some(snapshot);
    }

    /// Latch the session's output failure, as an unreachable `PipeWire` does:
    /// the device part stays disabled.
    #[cfg(any(test, feature = "test"))]
    pub fn seed_audio_output_failure_for_test(&mut self) {
        self.audio_output_failed = true;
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
