//! The Services section's one setup form machine and its Test reporting (the
//! Service pages' always-visible forms, `add-snapcast-service`): the fields
//! the forms carry, the Save attempt they arm, and the one helper a Test's
//! completion reports through. The submit,
//! cancel, and fill intents live in [`super::services_settings`].

use crate::forms::FormRefusal;
use mbv_core::service_runtime::ServiceState;

/// One Services setup form machine, one for Emby, Audiobookshelf, Subsonic,
/// and Snapcast alike: `N` is the Service's field count (3 / 2 / 3 / 5), and
/// the per-service values live only in the fields and in how each Service's
/// submit validates them.
pub(in crate::app) struct SetupForm<const N: usize> {
    pub(in crate::app) fields: [String; N],
    pub(in crate::app) busy: bool,
    pub(in crate::app) error: String,
    /// The required check's refusal, naming the field it paints under. A
    /// server's answer is the form-wide `error`, never a refusal (design D11).
    pub(in crate::app) refusal: Option<FormRefusal>,
    /// The success line a Test left, empty while it reports none.
    pub(in crate::app) success: String,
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
/// the password.
pub(in crate::app) type EmbySetupForm = SetupForm<3>;

/// The Audiobookshelf setup form: field 0 the server URL, field 1 the API
/// key.
pub(in crate::app) type AudiobookshelfSetupForm = SetupForm<2>;

/// The Subsonic setup form (change `add-subsonic-service`, task 8.1): field 0
/// the server URL, field 1 the username, field 2 the password.
pub(in crate::app) type SubsonicSetupForm = SetupForm<3>;

/// The Snapcast setup form (`add-snapcast-service`, design D7; change
/// `add-snapcast-wss`): field 0 is the host (a `wss://` prefix selects TLS),
/// field 1 the port (empty means 1780, or 1788 with TLS), and fields 2–4 the
/// CA file, the client certificate, and the client key
/// (`snapcast_setup_input` names the indexes).
pub(in crate::app) type SnapcastSetupForm = SetupForm<5>;

impl<const N: usize> SetupForm<N> {
    /// A fresh form seeded with `fields`, no attempt armed and
    /// nothing reported.
    pub(in crate::app) fn fresh(fields: [String; N], previous_state: ServiceState) -> Self {
        Self {
            fields,
            busy: false,
            error: String::new(),
            refusal: None,
            success: String::new(),
            generation: None,
            previous_state,
            close_on_ready: false,
        }
    }

    /// Keep `refusal` as the form's report: the field it names paints the
    /// message, and the form-wide `error` stays the server's answer (design
    /// D11).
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

    /// Whether a mounted form keeps its fields against a re-seed: a running
    /// validation, an armed attempt, a saved setup it keeps open, or a
    /// failure, refusal, or success line it still reports.
    pub(in crate::app) fn holds(&self) -> bool {
        self.busy
            || self.close_on_ready
            || self.generation.is_some()
            || !self.error.is_empty()
            || self.refusal.is_some()
            || !self.success.is_empty()
    }
}

impl EmbySetupForm {
    /// The Emby form the Settings screen opens with: the committed server
    /// URL and the committed username (else the legacy server URL and an
    /// empty username), and the password empty. The password never seeds: the
    /// saved credential is a secret the form does not hold, and an empty
    /// password field keeps it (change `per-source-settings-pages`).
    pub(in crate::app) fn new(
        config: &crate::app::config::Config,
        previous_state: ServiceState,
    ) -> Self {
        let (server_url, username) = emby_committed_fields(config);
        Self::fresh([server_url, username, String::new()], previous_state)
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

/// Apply a setup Test's answer to one form, one helper for the three Services
/// (PR 1091 review, 2026-12-03): the busy flag clears and the success or the
/// error line reports the outcome, clearing the other line.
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
    success_line: &str,
    result: Result<(), String>,
) {
    if form.busy {
        return;
    }
    form.clear_refusal();
    match result {
        Ok(()) => {
            form.error.clear();
            success_line.clone_into(&mut form.success);
        }
        Err(message) => {
            form.success.clear();
            form.error = message;
        }
    }
}

/// Apply a setup Test's answer to the form its Service's Test button reports
/// into, one helper for every Service: no mounted form reports nothing, and
/// [`apply_setup_test_report`] paints the outcome. The committed record, the
/// worker, and the Owner signal are untouched either way.
pub(in crate::app) fn apply_setup_test_completion<const N: usize>(
    form: &mut Option<SetupForm<N>>,
    success_line: &str,
    result: Result<(), String>,
) {
    let Some(form) = form.as_mut() else {
        return;
    };
    apply_setup_test_report(form, success_line, result);
}

/// Report a setup validation worker that stopped without answering, one helper
/// for every Service: the form says so, and the caller rolls its runtime back
/// to the state the attempt started from. A form that never opened reports
/// Not configured, which is the state a Service with no attempt holds.
pub(in crate::app) fn setup_worker_disconnect_report<const N: usize>(
    form: &mut Option<SetupForm<N>>,
    service: &str,
) -> ServiceState {
    let previous = form
        .as_ref()
        .map_or(ServiceState::NotConfigured, |form| form.previous_state);
    if let Some(form) = form.as_mut() {
        form.busy = false;
        form.error = format!("{service} setup stopped unexpectedly; retry");
    }
    previous
}
