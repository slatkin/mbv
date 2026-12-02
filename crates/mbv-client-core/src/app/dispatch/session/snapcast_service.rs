//! The Snapcast Service's setup completion and removal (`add-snapcast-service`
//! design D3/D7). Validation runs off the core thread
//! (`service_startup::start_snapcast_validation`); this module applies its
//! generation-guarded completion: a success saves the setup, replaces any
//! running worker, and connects; a failure keeps the previous setup and
//! runtime untouched and reports the error in the form. Removal clears only
//! Snapcast, as the `snapcast-service` spec requires.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::SnapcastSetupCompletion;
use mbv_core::service_runtime::ServiceState;

impl App {
    pub(in crate::app) fn apply_snapcast_setup_completion(
        &mut self,
        completion: SnapcastSetupCompletion,
    ) {
        self.apply_snapcast_setup_completion_inner(completion, true);
    }

    /// The completion application without the worker start: a test injects
    /// the validation outcome here instead of opening a real socket.
    #[cfg(any(test, feature = "test"))]
    pub(in crate::app) fn apply_snapcast_setup_completion_without_network(
        &mut self,
        completion: SnapcastSetupCompletion,
    ) {
        self.apply_snapcast_setup_completion_inner(completion, false);
    }

    fn apply_snapcast_setup_completion_inner(
        &mut self,
        completion: SnapcastSetupCompletion,
        start_network: bool,
    ) {
        if !self.snapcast_runtime.accepts(completion.generation) {
            tracing::debug!(name: "startup.snapcast.stale_setup_completion_ignored", target: "startup", "ignored stale Snapcast setup completion");
            return;
        }
        match completion.result {
            Ok(candidate) => {
                // A replacement keeps the local Snapclient preferences
                // (play-here, the Snapclient endpoint overrides): they are
                // per-machine settings, not facts of the server being
                // replaced.
                let existing = self.config.lock().unwrap().snapcast_setup.clone();
                let mut setup = mbv_config::SnapcastSetup::new(&candidate.host);
                setup.port = candidate.port;
                if let Some(existing) = existing {
                    setup.play_here = existing.play_here;
                    setup.snapclient_host = existing.snapclient_host;
                    setup.snapclient_port = existing.snapclient_port;
                }
                let persisted = match mbv_config::save_snapcast_setup(&setup) {
                    Ok(persisted) => persisted,
                    Err(error) => {
                        self.snapcast_runtime.state = completion.previous_state;
                        if let Some(form) = self.setup.snapcast_setup_form.as_mut() {
                            form.busy = false;
                            form.error = error.to_string();
                        }
                        return;
                    }
                };
                self.snapcast_runtime.stop_worker();
                if start_network {
                    self.start_snapcast_worker(&persisted.host, persisted.port);
                }
                // The worker reports Ready or Unavailable from its own
                // connection; the validation succeeded, but the held state
                // is empty until the worker's handshake lands.
                self.snapcast_runtime.state = ServiceState::Connecting;
                self.config.lock().unwrap().snapcast_setup = Some(persisted);
                self.setup.snapcast_setup_form = None;
                self.setup.snapcast_setup_rx = None;
                self.flash(
                    "Snapcast setup saved; connecting".into(),
                    ToastSeverity::Success,
                );
                tracing::info!(name: "startup.snapcast.setup_saved", target: "startup", "Snapcast setup saved");
            }
            Err(error) => {
                // A failed setup keeps the old setup and runtime unchanged:
                // the worker was never stopped and the saved record untouched.
                // The still-running worker is re-adopted under the generation
                // the failed attempt left behind, so its events apply again.
                self.snapcast_runtime.state = completion.previous_state;
                self.snapcast_runtime.readopt_worker();
                if let Some(form) = self.setup.snapcast_setup_form.as_mut() {
                    form.busy = false;
                    form.error = error.to_string();
                }
            }
        }
    }

    /// The validation worker exited without answering: restore the state
    /// the form opened from and report the failure in it, as the Emby
    /// setup-worker disconnect does.
    pub(in crate::app) fn handle_snapcast_setup_worker_disconnect(&mut self) {
        let Some(form) = self.setup.snapcast_setup_form.as_mut() else {
            self.setup.snapcast_setup_rx = None;
            return;
        };
        if let Some(generation) = form.generation {
            self.snapcast_runtime
                .cancel_setup(generation, form.previous_state);
        } else {
            self.snapcast_runtime.state = form.previous_state;
        }
        self.snapcast_runtime.readopt_worker();
        form.busy = false;
        form.error = "Snapcast setup stopped unexpectedly; check the server and retry".into();
        self.setup.snapcast_setup_rx = None;
    }

    /// The confirmed Snapcast removal (spec `snapcast-service`: "removal
    /// SHALL delete the saved setup, close the connection, clear the held
    /// Snapcast state, and return Snapcast to Not configured"). A durable
    /// removal failure changes nothing in memory.
    pub(in crate::app) fn remove_snapcast_confirmed(&mut self) {
        if let Err(error) = mbv_config::remove_snapcast_setup() {
            self.flash(
                format!("Could not remove Snapcast safely: {error}"),
                ToastSeverity::Error,
            );
            return;
        }
        self.setup.snapcast_setup_form = None;
        self.setup.snapcast_setup_rx = None;
        self.config.lock().unwrap().snapcast_setup = None;
        self.snapcast_runtime.remove_setup();
        // `signal_local_snapclient_setup` is signalled here by a later task
        // (add-snapcast-service 5.5) so the local Owner stops its Snapclient.
        self.flash("Snapcast removed".into(), ToastSeverity::Success);
    }
}
