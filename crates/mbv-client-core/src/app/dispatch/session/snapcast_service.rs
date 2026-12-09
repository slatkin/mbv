//! The Snapcast Service's setup completion and removal (`add-snapcast-service`
//! design D3/D7). Validation runs off the core thread
//! (`service_startup::start_snapcast_validation`); this module applies its
//! generation-guarded completion: a success saves the setup, replaces any
//! running worker, and connects; a failure keeps the previous setup and
//! runtime untouched and reports the error in the form. Removal clears only
//! Snapcast, as the `snapcast-service` spec requires.

use std::time::{Duration, Instant};

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::SnapcastSetupCompletion;
use mbv_core::service_runtime::ServiceState;

/// How long a typed Snapcast preference waits for the typing to settle
/// before its one durable save and Owner signal. Each later keystroke pushes
/// the deadline forward, so a burst of keystrokes settles once — the same
/// settle window the other settings saves use.
const PREFERENCE_SETTLE: Duration = Duration::from_millis(500);

/// The Snapcast preferences typed in the Settings fields but not yet durable.
/// Each field holds its typed value while the user touched it, `None` while
/// they touched nothing, so one burst across several fields settles into one
/// save that changes only the touched fields.
///
/// The painted surface reads the typed values at once
/// (`snapcast_service_read`); the durable save and the Owner signal wait for
/// the typing to settle, so typing `music.local` restarts the local Snapclient
/// once, not per keystroke.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(in crate::app) struct PendingSnapcastPreference {
    /// The typed play-here flip.
    pub(in crate::app) play_here: Option<bool>,
    /// The typed Snapclient host override, when the user touched the field.
    pub(in crate::app) snapclient_host: Option<SnapclientHostDraft>,
    /// The typed Snapclient port override, when the user touched the field.
    pub(in crate::app) snapclient_port: Option<SnapclientPortDraft>,
    /// The typed Snapclient player, when the user touched the pick. The player
    /// is always known, so the draft is the value itself.
    pub(in crate::app) snapclient_player: Option<mbv_config::Player>,
    /// The typed Snapclient mixer, when the user touched the field.
    pub(in crate::app) snapclient_mixer: Option<SnapclientMixerDraft>,
    /// The typed Snapclient soundcard, when the user touched the field.
    pub(in crate::app) snapclient_soundcard: Option<SnapclientSoundcardDraft>,
    /// The typed Snapclient latency, when the user touched the field.
    pub(in crate::app) snapclient_latency_ms: Option<SnapclientLatencyDraft>,
}

/// The Snapclient host override one touched field names: the host the local
/// Snapclient connects to, or clearing it so the Snapclient connects to the
/// server's own host (the default the form shows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) enum SnapclientHostDraft {
    Clear,
    Host(String),
}

/// The Snapclient port override one touched field names: the port the local
/// Snapclient connects to, or clearing it so the default streaming port 1704
/// applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) enum SnapclientPortDraft {
    Clear,
    Port(u16),
}

/// The Snapclient mixer one touched field names: the mixer the local
/// Snapclient drives, or clearing it so the Snapclient's built-in default
/// applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum SnapclientMixerDraft {
    Clear,
    Mixer(mbv_config::Mixer),
}

/// The Snapclient soundcard one touched field names: the audio output device
/// the local Snapclient opens, or clearing it so the Snapclient opens its
/// default device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) enum SnapclientSoundcardDraft {
    Clear,
    Soundcard(String),
}

/// The local device latency one touched field names: the latency in
/// milliseconds the local Snapclient applies, or clearing it so the
/// Snapclient's default applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum SnapclientLatencyDraft {
    Clear,
    Millis(u32),
}

impl PendingSnapcastPreference {
    /// Change `setup`'s touched fields, and only them: every untouched field
    /// keeps the committed record's value.
    fn apply_to(&self, setup: &mut mbv_config::SnapcastSetup) {
        if let Some(play_here) = self.play_here {
            setup.play_here = play_here;
        }
        match &self.snapclient_host {
            Some(SnapclientHostDraft::Clear) => setup.snapclient_host = None,
            Some(SnapclientHostDraft::Host(host)) => setup.snapclient_host = Some(host.clone()),
            None => {}
        }
        match self.snapclient_port {
            Some(SnapclientPortDraft::Clear) => setup.snapclient_port = None,
            Some(SnapclientPortDraft::Port(port)) => setup.snapclient_port = Some(port),
            None => {}
        }
        if let Some(player) = self.snapclient_player {
            setup.snapclient_player = player;
        }
        match self.snapclient_mixer {
            Some(SnapclientMixerDraft::Clear) => setup.snapclient_mixer = None,
            Some(SnapclientMixerDraft::Mixer(mixer)) => setup.snapclient_mixer = Some(mixer),
            None => {}
        }
        match &self.snapclient_soundcard {
            Some(SnapclientSoundcardDraft::Clear) => setup.snapclient_soundcard = None,
            Some(SnapclientSoundcardDraft::Soundcard(soundcard)) => {
                setup.snapclient_soundcard = Some(soundcard.clone());
            }
            None => {}
        }
        match self.snapclient_latency_ms {
            Some(SnapclientLatencyDraft::Clear) => setup.snapclient_latency_ms = None,
            Some(SnapclientLatencyDraft::Millis(latency_ms)) => {
                setup.snapclient_latency_ms = Some(latency_ms);
            }
            None => {}
        }
    }
}

impl App {
    /// Signal the local Owner to reread its committed Snapclient setup, as
    /// the Audiobookshelf Service's `signal_running_local_daemon` does
    /// (add-snapcast-service design D12): the seam reaches the local control
    /// socket whatever Player owner is attached, and a rejected reason or a
    /// restart requirement flashes its text as a warning toast. A missing
    /// local Owner is the seam's own `Ok(())`, so this never flashes for a
    /// bare-mode commit.
    pub(in crate::app) fn signal_snapclient_setup(&mut self, revision: u64) {
        let result = (self.snapclient_setup_signal)(revision);
        if let Err(error) = result {
            self.flash(error, ToastSeverity::Warning);
        }
    }

    /// Save the settled pending Snapcast preferences through the durable
    /// boundary and signal the local Owner with the persisted revision. The
    /// save runs as one serialized update: the committed record on disk is
    /// read under the Snapcast save lock and the touched fields apply to
    /// it, not to the Client's cached copy and not to a copy read before
    /// the lock — a preference the user did not touch keeps the file's
    /// value, and a play-here flip the Tray makes while the fields type
    /// lands on top of this save instead of being reverted by it.
    ///
    /// The preferences are per-machine and meaningless without a saved
    /// setup, so a missing setup is a no-op. A durable update failure —
    /// the read or the write — changes nothing in memory and flashes the
    /// error.
    fn save_snapcast_preferences(&mut self, pending: &PendingSnapcastPreference) {
        match mbv_config::update_snapcast_setup(|committed| match committed {
            None => None,
            Some(mut setup) => {
                pending.apply_to(&mut setup);
                Some(setup)
            }
        }) {
            Ok(None) => {
                // The committed record is gone — the setup was removed
                // elsewhere in this Client while the typed preference
                // waited to settle (the Tray daemon only toggles play-here;
                // it never removes the record): drop the typed preference
                // and refresh memory instead of resurrecting the setup. The
                // record's absence is the honest runtime state too: as the
                // confirmed removal does, stop the worker and drop the held
                // server state, so the Services row does not show a Ready
                // Service beside a missing setup. No signal is due from
                // this save: it wrote nothing to signal.
                self.config.lock().unwrap().snapcast_setup = None;
                self.snapcast_runtime.remove_setup();
            }
            Ok(Some(persisted)) => {
                let revision = persisted.revision;
                self.config.lock().unwrap().snapcast_setup = Some(persisted);
                self.signal_snapclient_setup(revision);
            }
            // A malformed or unreadable config: the committed-record read
            // failed, before any save ran.
            Err(error) if error.is_parse() || error.is_io() => {
                self.flash(
                    format!("Could not read Snapcast settings: {error}"),
                    ToastSeverity::Error,
                );
            }
            Err(error) => {
                self.flash(
                    format!("Could not save Snapcast settings: {error}"),
                    ToastSeverity::Error,
                );
            }
        }
    }

    /// Stage one Snapcast preference the user typed: the painted surface
    /// reads it at once and the durable save waits for the typing to settle
    /// (`run_periodic_maintenance`). A burst across several fields stages
    /// all of them and settles once. Preferences are meaningless without a
    /// saved setup, so a missing setup stages nothing.
    fn stage_snapcast_preference(&mut self, stage: impl FnOnce(&mut PendingSnapcastPreference)) {
        if self.config.lock().unwrap().snapcast_setup.is_none() {
            return;
        }
        let pending = self
            .pending_snapcast_preference
            .get_or_insert_with(PendingSnapcastPreference::default);
        stage(pending);
        self.pending_snapcast_preference_at = Some(Instant::now() + PREFERENCE_SETTLE);
    }

    /// Apply the pending Snapcast preference once the typing settled: the
    /// periodic maintenance runs this each tick.
    pub(in crate::app) fn apply_pending_snapcast_preference(&mut self) {
        let Some(at) = self.pending_snapcast_preference_at else {
            return;
        };
        if Instant::now() < at {
            return;
        }
        self.pending_snapcast_preference_at = None;
        if let Some(pending) = self.pending_snapcast_preference.take() {
            self.save_snapcast_preferences(&pending);
        }
    }

    /// Refresh the cached Snapcast setup's play-here preference from the
    /// committed on-disk record. The Tray daemon flips play-here in its own
    /// process through `mbv_config::update_snapcast_setup`, and no channel
    /// carries that change to a running Client, so the Snapcast surface's
    /// reads would answer the startup cache until the Client restarted and
    /// the `p` key would send the stale value back. The Snapcast section's
    /// load calls this once per open or section switch — a disk read per
    /// paint is not acceptable, so a flip made while the section is already
    /// open lands at its next open.
    ///
    /// # Panics
    ///
    /// Panics when the configuration lock is poisoned, as every core reader
    /// of it already does.
    pub fn snapcast_refresh_play_here(&mut self) {
        let Ok(Some(committed)) = mbv_config::committed_snapcast_setup() else {
            // No record on disk, or the file did not read: the cache keeps
            // its values. The tray never removes a record, and a parse
            // failure must not tear down the saved setup — the removal
            // path clears this Client's cache itself.
            return;
        };
        if let Some(setup) = self.config.lock().unwrap().snapcast_setup.as_mut() {
            setup.play_here = committed.play_here;
        }
    }

    /// The `play_here` preference: whether this machine's local Owner runs
    /// its Snapclient into the saved server. Saving it raises the setup's
    /// revision and signals the local Owner.
    pub fn snapcast_set_play_here(&mut self, play_here: bool) {
        self.stage_snapcast_preference(|pending| pending.play_here = Some(play_here));
    }

    /// The Snapclient host override: the host the local Snapclient connects
    /// to. An empty or whitespace field clears the override, so the
    /// Snapclient connects to the server's own host (the default the form
    /// shows).
    pub fn snapcast_set_snapclient_host(&mut self, host: &str) {
        let host = host.trim().to_string();
        let draft = if host.is_empty() {
            SnapclientHostDraft::Clear
        } else {
            SnapclientHostDraft::Host(host)
        };
        self.stage_snapcast_preference(move |pending| {
            pending.snapclient_host = Some(draft);
        });
    }

    /// The Snapclient port override. `None` clears it, so the Snapclient
    /// connects to the default streaming port 1704 (the default the form
    /// shows).
    pub fn snapcast_set_snapclient_port(&mut self, port: Option<u16>) {
        let draft = port.map_or(SnapclientPortDraft::Clear, SnapclientPortDraft::Port);
        self.stage_snapcast_preference(move |pending| {
            pending.snapclient_port = Some(draft);
        });
    }

    /// The Snapclient player: the audio backend the local Snapclient drives.
    /// The soundcard and the latency apply only under `Player::Alsa`; their
    /// saved values stay in the record, so switching back re-applies them.
    pub fn snapcast_set_snapclient_player(&mut self, player: mbv_config::Player) {
        self.stage_snapcast_preference(move |pending| {
            pending.snapclient_player = Some(player);
        });
    }

    /// The Snapclient mixer. `None` clears it, so the local Snapclient uses
    /// its built-in default mixer.
    pub fn snapcast_set_snapclient_mixer(&mut self, mixer: Option<mbv_config::Mixer>) {
        let draft = mixer.map_or(SnapclientMixerDraft::Clear, SnapclientMixerDraft::Mixer);
        self.stage_snapcast_preference(move |pending| {
            pending.snapclient_mixer = Some(draft);
        });
    }

    /// The Snapclient soundcard: the audio output device the local
    /// Snapclient opens. An empty or whitespace field clears the option, so
    /// the Snapclient opens its default device.
    pub fn snapcast_set_snapclient_soundcard(&mut self, soundcard: &str) {
        let soundcard = soundcard.trim().to_string();
        let draft = if soundcard.is_empty() {
            SnapclientSoundcardDraft::Clear
        } else {
            SnapclientSoundcardDraft::Soundcard(soundcard)
        };
        self.stage_snapcast_preference(move |pending| {
            pending.snapclient_soundcard = Some(draft);
        });
    }

    /// The local device latency in milliseconds. `None` clears it, so the
    /// Snapclient applies its default latency.
    pub fn snapcast_set_snapclient_latency_ms(&mut self, latency_ms: Option<u32>) {
        let draft = latency_ms.map_or(
            SnapclientLatencyDraft::Clear,
            SnapclientLatencyDraft::Millis,
        );
        self.stage_snapcast_preference(move |pending| {
            pending.snapclient_latency_ms = Some(draft);
        });
    }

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
                // (play-here, the Snapclient endpoint overrides, and the
                // Snapclient player, mixer, soundcard and latency): they are
                // per-machine settings, not facts of the server being
                // replaced. The carry-over reads the committed on-disk
                // record under the save lock, not the Client's cache and
                // not a copy read before the lock: a play-here flip the
                // Tray daemon writes to disk between this Client's last
                // read and this save lands on top of it instead of being
                // reverted (the same serialized shape the preference save
                // uses).
                let saved = match mbv_config::update_snapcast_setup(|committed| {
                    let mut setup = mbv_config::SnapcastSetup::new(&candidate.host);
                    setup.port = candidate.port;
                    // TLS is a fact of the server being saved, so it comes
                    // from the validated form, never from the replaced
                    // record (change `add-snapcast-wss`, design D3).
                    setup.tls = candidate.tls;
                    if let Some(existing) = committed {
                        setup.play_here = existing.play_here;
                        setup.snapclient_host = existing.snapclient_host;
                        setup.snapclient_port = existing.snapclient_port;
                        setup.snapclient_player = existing.snapclient_player;
                        setup.snapclient_mixer = existing.snapclient_mixer;
                        setup.snapclient_soundcard = existing.snapclient_soundcard;
                        setup.snapclient_latency_ms = existing.snapclient_latency_ms;
                    }
                    Some(setup)
                }) {
                    Ok(Some(persisted)) => Ok(persisted),
                    // The closure always answers a record, so this arm
                    // cannot happen; the form reports the save as failed,
                    // as a durable failure does.
                    Ok(None) => Err("could not save the Snapcast setup".to_owned()),
                    Err(error) => Err(error.to_string()),
                };
                let persisted = match saved {
                    Ok(persisted) => persisted,
                    Err(error) => {
                        self.snapcast_runtime.gate.state = completion.previous_state;
                        // The worker was never stopped, so it is re-adopted
                        // under the generation the failed attempt left
                        // behind, as the validation failure does.
                        self.snapcast_runtime.readopt_worker();
                        if let Some(form) = self.setup.snapcast_setup_form.as_mut() {
                            form.busy = false;
                            form.error = error;
                        }
                        return;
                    }
                };
                self.snapcast_runtime.stop_worker();
                if start_network {
                    self.start_snapcast_worker(&persisted);
                }
                // The worker reports Ready or Unavailable from its own
                // connection; the validation succeeded, but the held state
                // is empty until the worker's handshake lands.
                self.snapcast_runtime.gate.state = ServiceState::Connecting;
                let revision = persisted.revision;
                self.config.lock().unwrap().snapcast_setup = Some(persisted);
                // The form keeps the values it submitted until the Service
                // reports Ready: a successful validation only starts the
                // connection, so closing here would take the values the user
                // was watching out of the fields (live-test defect,
                // 2026-12-02).
                if let Some(form) = self.setup.snapcast_setup_form.as_mut() {
                    form.busy = false;
                    form.error.clear();
                    // The saved setup owns the connection now, so a cancel
                    // must not roll the runtime back to the state the form
                    // opened from.
                    form.generation = None;
                    form.close_on_ready = true;
                }
                self.setup.snapcast_setup_rx = None;
                // A replacement re-applies the per-machine Snapclient
                // preferences on the local Owner (add-snapcast-service 5.5).
                self.signal_snapclient_setup(revision);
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
                self.snapcast_runtime.gate.state = completion.previous_state;
                self.snapcast_runtime.readopt_worker();
                if let Some(form) = self.setup.snapcast_setup_form.as_mut() {
                    form.busy = false;
                    form.error = error.to_string();
                }
            }
        }
    }

    /// Apply the setup Test's answer (the Service page's Test button): the
    /// form reports the outcome through the shared helper
    /// ([`apply_setup_test_report`]), and the committed record, the worker,
    /// and the Owner signal are untouched.
    pub(in crate::app) fn apply_snapcast_setup_test_completion(
        &mut self,
        completion: crate::app::dispatch::session::service_startup::SnapcastSetupTestCompletion,
    ) {
        let Some(form) = self.setup.snapcast_setup_form.as_mut() else {
            return;
        };
        super::services_forms::apply_setup_test_report(
            form,
            "Snapcast setup checks out",
            completion.result.map_err(|error| error.to_string()),
        );
    }

    /// Close the setup form a saved setup keeps open once the Service reports
    /// Ready: the form carries the values it submitted through validation and
    /// connecting, and the completed setup closes it.
    pub(in crate::app) fn close_snapcast_setup_form_when_ready(&mut self) {
        let Some(form) = self.setup.snapcast_setup_form.as_ref() else {
            return;
        };
        if !form.close_on_ready {
            return;
        }
        self.setup.snapcast_setup_form = None;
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
            self.snapcast_runtime.gate.state = form.previous_state;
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
        let revision = self
            .config
            .lock()
            .unwrap()
            .snapcast_setup
            .as_ref()
            .map(|setup| setup.revision);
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
        // The local Owner stops its Snapclient on the removed setup's
        // revision (add-snapcast-service 5.5): the removal itself writes no
        // new revision, so the signal carries the last one the record held.
        if let Some(revision) = revision {
            self.signal_snapclient_setup(revision);
        }
        self.flash("Snapcast removed".into(), ToastSeverity::Success);
    }
}
