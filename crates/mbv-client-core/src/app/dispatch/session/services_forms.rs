//! The Services section's one setup form machine and its Test reporting (the
//! Service pages' always-visible forms, `add-snapcast-service`): the fields
//! the forms carry, the Save attempt they arm, and the one helper a Test's
//! completion reports through. The submit,
//! cancel, and fill intents live in [`super::services_settings`].

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::forms::FormRefusal;
use mbv_core::service_runtime::ServiceState;

/// One Services setup form machine, one for Emby, Audiobookshelf, Subsonic,
/// and Snapcast alike: `N` is the Service's field count (3 / 2 / 3 / 5), and
/// the per-service values live only in the fields and in how each Service's
/// submit validates them.
pub(in crate::app) struct SetupForm<const N: usize> {
    pub(in crate::app) fields: [String; N],
    pub(in crate::app) busy: bool,
    /// The progress text ("Validating…", "Testing…") of the attempt that
    /// runs, `None` while the form runs none (change
    /// `unify-service-setup-lifecycle`, design D5). The form paints no result
    /// of its own: a Save's or a Test's outcome goes to the toast system.
    pub(in crate::app) running: Option<String>,
    /// The required check's refusal, naming the field it paints under. A
    /// server's answer is a toast, never a refusal (design D11).
    pub(in crate::app) refusal: Option<FormRefusal>,
    pub(in crate::app) generation: Option<mbv_core::service_runtime::SetupGeneration>,
    pub(in crate::app) previous_state: ServiceState,
    /// The form's validation saved the setup, so the form carries its values
    /// until the Service reports Ready and closes with it. A cancel no longer
    /// rolls the runtime back: the saved setup owns the connection. Only the
    /// Snapcast submit arms it; Emby and Audiobookshelf close their form at
    /// the completion, so the flag stays false there.
    pub(in crate::app) close_on_ready: bool,
}

/// The Emby setup form: field 0 the server URL, field 1 the username, field 2
/// the password, and field 3 the Library layout pick's value (change
/// `unify-service-setup-lifecycle`, design D9).
pub(in crate::app) type EmbySetupForm = SetupForm<4>;

/// The Audiobookshelf setup form: field 0 the server URL, field 1 the API
/// key.
pub(in crate::app) type AudiobookshelfSetupForm = SetupForm<2>;

/// The Subsonic setup form (change `add-subsonic-service`, task 8.1): field 0
/// the server URL, field 1 the username, field 2 the password, and field 3 the
/// Library layout pick's value (change `unify-service-setup-lifecycle`, design
/// D9).
pub(in crate::app) type SubsonicSetupForm = SetupForm<4>;

/// The OPDS setup form (change `add-opds-ebook-reader`, task 5.1): field 0 the
/// server URL, field 1 the username, and field 2 the password. The catalog has
/// no Library layout, so the form holds no pick.
pub(in crate::app) type OpdsSetupForm = SetupForm<3>;

/// The Snapcast setup form (`add-snapcast-service`, design D7; change
/// `add-snapcast-wss`): field 0 is the host (a `wss://` prefix selects TLS),
/// field 1 the port (empty means 1780, or 1788 with TLS), fields 2–4 the CA
/// file, the client certificate, and the client key, and fields 5–10 the local
/// Snapclient's host, port, soundcard, latency, and its two picks (change
/// `unify-service-setup-lifecycle`, design D10; `snapcast_setup_input` names
/// the indexes).
pub(in crate::app) type SnapcastSetupForm = SetupForm<11>;

impl<const N: usize> SetupForm<N> {
    /// A fresh form seeded with `fields`, no attempt armed and
    /// nothing reported.
    pub(in crate::app) fn fresh(fields: [String; N], previous_state: ServiceState) -> Self {
        Self {
            fields,
            busy: false,
            running: None,
            refusal: None,
            generation: None,
            previous_state,
            close_on_ready: false,
        }
    }

    /// Keep `refusal` as the form's report: the field it names paints the
    /// message, and a server's answer is a toast (design D5, D11).
    pub(in crate::app) fn refuse(&mut self, refusal: FormRefusal) {
        self.refusal = Some(refusal);
    }

    /// Drop the refusal an earlier submit or Test left, so the form reports
    /// only what the current attempt says.
    pub(in crate::app) fn clear_refusal(&mut self) {
        self.refusal = None;
    }

    /// Drop the refusal when it names `field` (change
    /// `per-source-settings-pages`, design D11 *Timing*): the refused field's
    /// own keystroke clears it, and a keystroke in another field leaves it
    /// standing.
    pub(in crate::app) fn clear_refusal_in(&mut self, field: &str) {
        FormRefusal::clear_in(&mut self.refusal, field);
    }

    /// End the form's attempt on its progress: the form stops busy and shows no
    /// running text. The fields and the refusal stay as they are.
    pub(in crate::app) fn end_attempt(&mut self) {
        self.busy = false;
        self.running = None;
    }

    /// Start the form's attempt with its progress text, which the caller
    /// raises as the one toast the attempt reports through: the form paints no
    /// status of its own (change `unify-service-setup-lifecycle`, design D5).
    pub(in crate::app) fn begin_attempt(&mut self, progress: impl Into<String>) -> String {
        let progress = progress.into();
        self.running = Some(progress.clone());
        progress
    }

    /// Whether a mounted form keeps its fields against a re-seed: a running
    /// validation or Test, an armed attempt, a saved setup it keeps open, or a
    /// refusal it still reports. A result no longer holds the fields: a Save's
    /// and a Test's outcome is a toast, not a line in the form (design D5).
    pub(in crate::app) fn holds(&self) -> bool {
        self.busy
            || self.close_on_ready
            || self.generation.is_some()
            || self.running.is_some()
            || self.refusal.is_some()
    }
}

impl EmbySetupForm {
    /// The Emby form the Settings screen opens with: the committed server
    /// URL and the committed username (else the legacy server URL and an
    /// empty username), the password empty, and the Library layout pick on the
    /// shape `[emby.music]` names (change `unify-service-setup-lifecycle`,
    /// design D9). The password never seeds: the saved credential is a secret
    /// the form does not hold, and an empty password field keeps it (change
    /// `per-source-settings-pages`).
    pub(in crate::app) fn new(
        config: &crate::app::config::Config,
        previous_state: ServiceState,
    ) -> Self {
        let (server_url, username) = emby_committed_fields(config);
        let layout = crate::forms::layout_for_levels(&config.music_levels).to_owned();
        Self::fresh(
            [server_url, username, String::new(), layout],
            previous_state,
        )
    }
}

/// The committed Emby server URL and username, else the legacy server URL and
/// an empty username. The form seeds from these and the page's dirty rule
/// compares against them.
pub(in crate::app) fn emby_committed_fields(
    config: &crate::app::config::Config,
) -> (String, String) {
    config.emby_setup.as_ref().map_or_else(
        || {
            (
                config.server_url.trim_end_matches('/').to_string(),
                String::new(),
            )
        },
        |setup| (setup.server_url.clone(), setup.username.clone()),
    )
}

/// The setup form a Save or Test reports into, one slot per Service: the
/// drains name the slot and the form state stays in `App` (change
/// `unify-service-setup-lifecycle`, design D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum SetupService {
    Emby,
    Audiobookshelf,
    Subsonic,
    Opds,
    Snapcast,
}

/// The one toast a Save or Test outcome raises: its message and severity,
/// ready for [`App::flash`]. The form holds no result line (design D5).
pub(in crate::app) struct SetupOutcome {
    pub(in crate::app) message: String,
    pub(in crate::app) severity: ToastSeverity,
}

impl SetupOutcome {
    /// A success: the Service answered the Save or Test and accepted it.
    pub(in crate::app) fn success(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            severity: ToastSeverity::Success,
        }
    }

    /// A failure, at the warning severity every Service failure path beside
    /// the setup forms raises ([`super::super::notify`]).
    pub(in crate::app) fn warning(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            severity: ToastSeverity::Warning,
        }
    }
}

/// Apply a setup Test's answer to one form, one helper for the four Services
/// (PR 1091 review, 2026-12-03): the form stops running and the outcome comes
/// back as the one toast it raises (change `unify-service-setup-lifecycle`,
/// design D5).
///
/// A form whose Save attempt is still armed is left alone — a completion that
/// landed beside a running Save used to clear its busy flag and overwrite the
/// report the Save's "Validating…" line holds. The armed window is the busy flag
/// itself: the submit sets it and every completion, success and failure alike,
/// clears it. The generation is deliberately not consulted, because a failed
/// Save leaves it armed forever, which used to make every later Test completion
/// drop its report (PR 1091 review finding 3, 2026-12-03).
pub(in crate::app) fn apply_setup_test_report<const N: usize>(
    form: &mut SetupForm<N>,
    success_message: &str,
    result: Result<(), String>,
) -> Option<SetupOutcome> {
    if form.busy {
        return None;
    }
    form.clear_refusal();
    form.running = None;
    Some(match result {
        Ok(()) => SetupOutcome::success(success_message),
        Err(message) => SetupOutcome::warning(message),
    })
}

/// Apply a setup Test's answer to the form its Service's Test button reports
/// into, one helper for every Service: no mounted form reports nothing, and
/// [`apply_setup_test_report`] ends the attempt and returns its toast. The
/// committed record, the worker, and the Owner signal are untouched either
/// way.
pub(in crate::app) fn apply_setup_test_completion<const N: usize>(
    form: &mut Option<SetupForm<N>>,
    success_message: &str,
    result: Result<(), String>,
) -> Option<SetupOutcome> {
    let form = form.as_mut()?;
    apply_setup_test_report(form, success_message, result)
}

/// Report a setup validation worker that stopped without answering, one helper
/// for every Service: the form stops running and says so in a toast, and the
/// caller rolls its runtime back to the state the attempt started from. A form
/// that never opened reports Not configured, which is the state a Service with
/// no attempt holds.
pub(in crate::app) fn setup_worker_disconnect_report<const N: usize>(
    form: &mut Option<SetupForm<N>>,
    service: &str,
) -> (ServiceState, SetupOutcome) {
    let previous = form
        .as_ref()
        .map_or(ServiceState::NotConfigured, |form| form.previous_state);
    if let Some(form) = form.as_mut() {
        form.end_attempt();
    }
    let outcome = SetupOutcome::warning(format!("{service} setup stopped unexpectedly; retry"));
    (previous, outcome)
}

impl App {
    /// Report a setup Test's answer into its Service's form and the toast
    /// system: the form stops running, and the outcome raises its one toast
    /// (change `unify-service-setup-lifecycle`, design D5).
    pub(in crate::app) fn report_setup_test(
        &mut self,
        service: SetupService,
        success_message: &str,
        result: Result<(), String>,
    ) {
        let outcome = match service {
            SetupService::Emby => apply_setup_test_completion(
                &mut self.setup.emby_setup_form,
                success_message,
                result,
            ),
            SetupService::Audiobookshelf => apply_setup_test_completion(
                &mut self.setup.audiobookshelf_setup_form,
                success_message,
                result,
            ),
            SetupService::Subsonic => apply_setup_test_completion(
                &mut self.setup.subsonic_setup_form,
                success_message,
                result,
            ),
            SetupService::Opds => apply_setup_test_completion(
                &mut self.setup.opds_setup_form,
                success_message,
                result,
            ),
            SetupService::Snapcast => apply_setup_test_completion(
                &mut self.setup.snapcast_setup_form,
                success_message,
                result,
            ),
        };
        if let Some(outcome) = outcome {
            self.flash(outcome.message, outcome.severity);
        }
    }

    /// End a setup form's attempt when its Test worker stopped without
    /// answering: the progress text goes and the form paints no result.
    pub(in crate::app) fn end_setup_attempt(&mut self, service: SetupService) {
        let running = match service {
            SetupService::Emby => self
                .setup
                .emby_setup_form
                .as_mut()
                .map(|form| &mut form.running),
            SetupService::Audiobookshelf => self
                .setup
                .audiobookshelf_setup_form
                .as_mut()
                .map(|form| &mut form.running),
            SetupService::Subsonic => self
                .setup
                .subsonic_setup_form
                .as_mut()
                .map(|form| &mut form.running),
            SetupService::Opds => self
                .setup
                .opds_setup_form
                .as_mut()
                .map(|form| &mut form.running),
            SetupService::Snapcast => self
                .setup
                .snapcast_setup_form
                .as_mut()
                .map(|form| &mut form.running),
        };
        if let Some(running) = running {
            *running = None;
        }
    }
}
