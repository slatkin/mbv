//! The Services section's three setup forms and their Test reporting (the
//! Sources pane's always-visible forms, `add-snapcast-service`): the fields
//! the forms carry, the Save attempt they arm, and the one helper a Test's
//! completion reports through. The submit, cancel, and fill intents live in
//! [`super::services_settings`].

use mbv_core::service_runtime::ServiceState;

pub(in crate::app) struct EmbySetupForm {
    pub(in crate::app) fields: [String; 3],
    pub(in crate::app) focus: usize,
    pub(in crate::app) busy: bool,
    pub(in crate::app) error: String,
    /// The success line a Test left, empty while it reports none.
    pub(in crate::app) success: String,
    pub(in crate::app) generation: Option<mbv_core::service_runtime::SetupGeneration>,
    pub(in crate::app) previous_state: ServiceState,
}

pub(in crate::app) struct AudiobookshelfSetupForm {
    pub(in crate::app) fields: [String; 2],
    pub(in crate::app) focus: usize,
    pub(in crate::app) busy: bool,
    pub(in crate::app) error: String,
    /// The success line a Test left, empty while it reports none.
    pub(in crate::app) success: String,
    pub(in crate::app) generation: Option<mbv_core::service_runtime::SetupGeneration>,
    pub(in crate::app) previous_state: ServiceState,
}

/// The Snapcast setup form (`add-snapcast-service`, design D7): field 0 is
/// the host, field 1 the port. An empty port means the Snapserver HTTP
/// control port (1780).
pub(in crate::app) struct SnapcastSetupForm {
    pub(in crate::app) fields: [String; 2],
    pub(in crate::app) focus: usize,
    pub(in crate::app) busy: bool,
    pub(in crate::app) error: String,
    /// The success line a Test left, empty while it reports none.
    pub(in crate::app) success: String,
    pub(in crate::app) generation: Option<mbv_core::service_runtime::SetupGeneration>,
    pub(in crate::app) previous_state: ServiceState,
    /// The form's validation saved the setup, so the form carries its values
    /// until the Service reports Ready and closes with it. A cancel no longer
    /// rolls the runtime back: the saved setup owns the connection.
    pub(in crate::app) close_on_ready: bool,
}

/// The report fields the three setup forms share (the Sources pane's
/// always-visible forms): a Test's answer lands in them, while a Save attempt
/// still armed leaves them to its own completion.
pub(in crate::app) trait SetupTestReport {
    /// Whether a Save attempt is still armed on the form: the submit sets the
    /// busy flag and every completion — success and failure alike — clears
    /// it, so the flag alone covers the whole armed window. The generation is
    /// deliberately not consulted: a failed Save leaves it armed forever,
    /// which used to make every later Test completion drop its report (PR
    /// 1091 review finding 3, 2026-12-03).
    fn save_attempt_armed(&self) -> bool;

    /// The form's busy flag, success line, and error line, for the Test's
    /// answer to set.
    fn test_report_fields(&mut self) -> (&mut bool, &mut String, &mut String);
}

/// Apply a setup Test's answer to one form, one helper for the three Services
/// (PR 1091 review, 2026-12-03): while no Save attempt is armed, the busy flag
/// clears and the success or the error line reports the outcome, clearing the
/// other line. A form whose Save attempt is still armed is left alone — a
/// completion that landed beside a running Save used to clear its busy flag
/// and overwrite the report the Save's "Validating…" line holds.
pub(in crate::app) fn apply_setup_test_report(
    form: &mut impl SetupTestReport,
    success_line: &str,
    result: Result<(), String>,
) {
    if form.save_attempt_armed() {
        return;
    }
    let (busy, success, error) = form.test_report_fields();
    *busy = false;
    match result {
        Ok(()) => {
            error.clear();
            success_line.clone_into(success);
        }
        Err(message) => {
            success.clear();
            *error = message;
        }
    }
}

impl SetupTestReport for EmbySetupForm {
    fn save_attempt_armed(&self) -> bool {
        self.busy
    }

    fn test_report_fields(&mut self) -> (&mut bool, &mut String, &mut String) {
        (&mut self.busy, &mut self.success, &mut self.error)
    }
}

impl SetupTestReport for AudiobookshelfSetupForm {
    fn save_attempt_armed(&self) -> bool {
        self.busy
    }

    fn test_report_fields(&mut self) -> (&mut bool, &mut String, &mut String) {
        (&mut self.busy, &mut self.success, &mut self.error)
    }
}

impl SetupTestReport for SnapcastSetupForm {
    fn save_attempt_armed(&self) -> bool {
        self.busy
    }

    fn test_report_fields(&mut self) -> (&mut bool, &mut String, &mut String) {
        (&mut self.busy, &mut self.success, &mut self.error)
    }
}

impl EmbySetupForm {
    pub(in crate::app) fn new(
        config: &crate::app::config::Config,
        previous_state: ServiceState,
    ) -> Self {
        Self {
            fields: [
                config.emby_setup.as_ref().map_or_else(
                    || config.server_url.trim_end_matches('/').to_string(),
                    |setup| setup.server_url.clone(),
                ),
                String::new(),
                String::new(),
            ],
            focus: 1,
            busy: false,
            error: String::new(),
            success: String::new(),
            generation: None,
            previous_state,
        }
    }
}
