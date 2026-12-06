//! The `PipeWire` output worker's App-side half (design D4 and D6 of
//! `local-audio-output`): the start seam, the once-only start, and the per-tick
//! upkeep that publishes the worker's snapshot, latches a failure, and hands
//! the worker the committed Snapcast facts.
//!
//! The worker itself lives in `mbv-audio-output` and owns every `PipeWire`
//! call. [`AudioOutputHandle`] is the seam the App drives: the production value
//! is `AudioOutputWorker`, and a test's value records the commands it receives,
//! so no test opens a `PipeWire` connection.

use super::super::App;
use mbv_audio_output::{
    AudioOutputCommand, AudioOutputError, AudioOutputSnapshot, AudioOutputWorker,
};

/// The worker operations the App drives.
pub(in crate::app) trait AudioOutputHandle {
    /// The latest published snapshot; `Ok(None)` means none is due yet.
    fn snapshot(&self) -> Result<Option<AudioOutputSnapshot>, AudioOutputError>;

    /// Send one output command to the worker thread.
    fn send(&self, command: AudioOutputCommand);

    /// Signal the worker to stop and wait for it.
    fn stop(&mut self);
}

impl AudioOutputHandle for AudioOutputWorker {
    fn snapshot(&self) -> Result<Option<AudioOutputSnapshot>, AudioOutputError> {
        AudioOutputWorker::snapshot(self)
    }

    fn send(&self, command: AudioOutputCommand) {
        AudioOutputWorker::send(self, command);
    }

    fn stop(&mut self) {
        AudioOutputWorker::stop(self);
    }
}

/// The start seam an `App` holds: production connects to the local `PipeWire`
/// instance, and a test answers with a stub handle or a failure.
pub(in crate::app) type AudioOutputStartFn =
    dyn Fn() -> Result<Box<dyn AudioOutputHandle>, AudioOutputError> + Send;

/// The production start seam: the `mbv-audio-output` worker.
pub(in crate::app) fn start_worker() -> Result<Box<dyn AudioOutputHandle>, AudioOutputError> {
    AudioOutputWorker::start().map(|worker| Box::new(worker) as Box<dyn AudioOutputHandle>)
}

impl App {
    /// Start the `PipeWire` output worker once (design D6). A Client calls it
    /// at its first tick, not when the output controls open, so their tooltip
    /// and subtitle already hold a device name.
    ///
    /// A failed start latches `audio_output_failed` and no later call retries
    /// it. The committed Snapcast facts go out with the start, so the first
    /// stream the worker sees is matched against the right set (design D3).
    pub fn start_audio_output(&mut self) {
        if self.audio_output.is_some() || self.audio_output_failed {
            return;
        }
        match (self.audio_output_start)() {
            Ok(worker) => {
                tracing::info!(name: "audio_output.worker.started", target: "audio_output", "started PipeWire output worker");
                let match_snapclient = self.snapcast_client_match();
                worker.send(AudioOutputCommand::SetSnapclientMatch(match_snapclient));
                self.audio_output_snapclient_match = Some(match_snapclient);
                self.audio_output = Some(worker);
            }
            Err(error) => {
                tracing::warn!(name: "audio_output.worker.unavailable", target: "audio_output", { error = %error }, "PipeWire output control unavailable; output devices disabled for this session");
                self.audio_output_failed = true;
            }
        }
    }

    /// One tick's worth of output-worker upkeep, beside `sync_visualizer`:
    /// start the worker if it has not started, publish its newest snapshot,
    /// latch a runtime failure, and send the committed Snapcast facts when they
    /// changed (design D3 and D6).
    pub fn sync_audio_output(&mut self) {
        self.start_audio_output();
        if !self.drain_audio_output_snapshot() {
            return;
        }
        self.send_snapclient_match_if_changed();
    }

    /// Publish the worker's newest snapshot; `false` when no worker runs or a
    /// runtime failure stopped it.
    fn drain_audio_output_snapshot(&mut self) -> bool {
        let Some(worker) = self.audio_output.as_ref() else {
            return false;
        };
        match worker.snapshot() {
            Ok(Some(snapshot)) => self.audio_output_snapshot = Some(snapshot),
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(name: "audio_output.worker.stopped", target: "audio_output", { error = %error }, "PipeWire output worker stopped; audio output control disabled for this session");
                self.audio_output_failed = true;
                self.stop_audio_output();
                return false;
            }
        }
        true
    }

    /// Send the committed Snapcast match when it differs from the one the
    /// worker already holds (design D3): a pending Settings edit never moves a
    /// stream, and an unchanged value sends nothing.
    fn send_snapclient_match_if_changed(&mut self) {
        let Some(worker) = self.audio_output.as_ref() else {
            return;
        };
        let match_snapclient = self.snapcast_client_match();
        if self.audio_output_snapclient_match == Some(match_snapclient) {
            return;
        }
        worker.send(AudioOutputCommand::SetSnapclientMatch(match_snapclient));
        self.audio_output_snapclient_match = Some(match_snapclient);
    }

    /// Signal the worker to stop and forget what it told this App, so a latched
    /// failure keeps no stale device list and no half-written match.
    fn stop_audio_output(&mut self) {
        if let Some(mut worker) = self.audio_output.take() {
            worker.stop();
        }
        self.audio_output_snapshot = None;
        self.audio_output_snapclient_match = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{AudioOutputHandle, AudioOutputStartFn};
    use crate::app::App;
    use crate::app::dispatch::session::snapcast_service::PendingSnapcastPreference;
    use mbv_audio_output::{AudioOutputCommand, AudioOutputError, AudioOutputSnapshot};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    /// A worker stand-in: it records every command, and either publishes no
    /// snapshot or fails the poll the way a stopped worker does.
    struct StubHandle {
        commands: Arc<Mutex<Vec<AudioOutputCommand>>>,
        fails: bool,
    }

    impl AudioOutputHandle for StubHandle {
        fn snapshot(&self) -> Result<Option<AudioOutputSnapshot>, AudioOutputError> {
            if self.fails {
                return Err(AudioOutputError::from(
                    std::sync::mpsc::RecvTimeoutError::Timeout,
                ));
            }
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

    /// A start seam that counts its calls and answers with a stub handle, or
    /// with a failure when `fails` is set.
    fn counting_start(
        starts: Arc<AtomicUsize>,
        commands: Arc<Mutex<Vec<AudioOutputCommand>>>,
        fails: bool,
    ) -> Box<AudioOutputStartFn> {
        Box::new(move || {
            starts.fetch_add(1, Ordering::SeqCst);
            if fails {
                return Err(AudioOutputError::from(
                    std::sync::mpsc::RecvTimeoutError::Timeout,
                ));
            }
            Ok(Box::new(StubHandle {
                commands: Arc::clone(&commands),
                fails,
            }) as Box<dyn AudioOutputHandle>)
        })
    }

    /// The commands the stub worker received, in order.
    fn sent(commands: &Arc<Mutex<Vec<AudioOutputCommand>>>) -> Vec<AudioOutputCommand> {
        commands
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn app_with_stub_worker(
        fails: bool,
    ) -> (App, Arc<AtomicUsize>, Arc<Mutex<Vec<AudioOutputCommand>>>) {
        let starts = Arc::new(AtomicUsize::new(0));
        let commands = Arc::new(Mutex::new(Vec::new()));
        let mut app = crate::app::tests::make_app_stub();
        app.audio_output_start = counting_start(Arc::clone(&starts), Arc::clone(&commands), fails);
        (app, starts, commands)
    }

    fn committed_play_here(app: &mut App, play_here: bool) {
        let mut setup = mbv_config::SnapcastSetup::new("snapserver.example.test");
        setup.play_here = play_here;
        app.config.lock().unwrap().snapcast_setup = Some(setup);
    }

    #[test]
    fn the_worker_starts_once_across_ticks() {
        let (mut app, starts, _commands) = app_with_stub_worker(false);

        app.sync_audio_output();
        app.sync_audio_output();

        assert_eq!(starts.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_failed_start_latches_and_never_retries() {
        let (mut app, starts, _commands) = app_with_stub_worker(true);

        app.sync_audio_output();
        app.sync_audio_output();

        assert!(app.audio_output_failed);
        assert_eq!(starts.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_runtime_failure_latches_and_drops_the_worker() {
        let (mut app, starts, commands) = app_with_stub_worker(false);
        // The start succeeds and the poll then fails, which is the shape of a
        // worker that stopped after it started.
        app.audio_output_start = Box::new(move || {
            starts.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(StubHandle {
                commands: Arc::clone(&commands),
                fails: true,
            }) as Box<dyn AudioOutputHandle>)
        });

        app.sync_audio_output();
        app.sync_audio_output();

        assert!(app.audio_output_failed);
        assert!(app.audio_output.is_none());
        assert!(app.audio_output_snapshot.is_none());
    }

    #[test]
    fn the_committed_snapcast_facts_go_out_at_the_start_and_on_a_change() {
        let (mut app, _starts, commands) = app_with_stub_worker(false);
        committed_play_here(&mut app, true);

        app.sync_audio_output();
        committed_play_here(&mut app, false);
        app.sync_audio_output();
        app.sync_audio_output();

        assert_eq!(
            sent(&commands),
            vec![
                AudioOutputCommand::SetSnapclientMatch(true),
                AudioOutputCommand::SetSnapclientMatch(false),
            ]
        );
    }

    #[test]
    fn a_pending_settings_edit_never_moves_a_stream() {
        let (mut app, _starts, commands) = app_with_stub_worker(false);
        committed_play_here(&mut app, false);
        app.pending_snapcast_preference = Some(PendingSnapcastPreference {
            play_here: Some(true),
            snapclient_host: None,
            snapclient_port: None,
            snapclient_player: None,
            snapclient_mixer: None,
            snapclient_soundcard: None,
            snapclient_latency_ms: None,
        });

        app.sync_audio_output();

        assert_eq!(
            sent(&commands),
            vec![AudioOutputCommand::SetSnapclientMatch(false)]
        );
        assert!(app.snapcast_service_read().play_here);
    }
}
