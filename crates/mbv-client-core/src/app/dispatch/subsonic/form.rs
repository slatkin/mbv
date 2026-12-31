//! The Subsonic setup form's intents (change `add-subsonic-service`, task
//! 8.1, and its Test action in task 8.3): the Save and the Test the setup
//! lifecycle arms, and the required check both share. The shape is the
//! Audiobookshelf form's, extended as Emby's is by the password the form keeps
//! instead of demanding (design D8 *repair*).
//!
//! The submit validates off the core thread; [`super::service_completion`]
//! owns what the answer commits.

use crate::app::App;
use crate::app::dispatch::session::service_startup::SubsonicSetupRequest;
use crate::app::state::service_setup::SetupService;
use crate::forms::{self, FormRefusal};

/// The values a Subsonic Save or Test sends, once the required check passed.
struct CheckedSubsonicSetup {
    server_url: String,
    username: String,
    password: String,
    levels: Vec<String>,
}

impl App {
    /// Drop the Subsonic setup refusal when it names `field`, as
    /// [`Self::clear_emby_setup_refusal`] does for Emby. Until the Settings
    /// screen reads the setup slot, this delegates to the shared lifecycle.
    pub fn clear_subsonic_setup_refusal(&mut self, field: &str) {
        self.clear_setup_refusal(SetupService::Subsonic, field);
    }

    /// The one check a Subsonic Save and a Test share (spec `subsonic-service`
    /// *Setup validates before commit*): the typed values are normalized
    /// ([`crate::forms::normalize_setup_values`]), the required check refuses
    /// the first empty required field, and the password is the typed one, or
    /// the saved credential when the field is empty and the committed
    /// connection is the one the values name (design D11). Both actions send
    /// the password exactly as typed.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    fn check_subsonic_setup(
        &self,
        fields: [String; 4],
    ) -> Result<CheckedSubsonicSetup, FormRefusal> {
        let values = forms::normalize_setup_values(&forms::SUBSONIC_SETUP_RULES, &fields);
        // The secret is kept exactly as typed, so the typed field is the
        // normalized one; taking it from the array moves the form's values in.
        let [_, _, typed_password, _] = fields;
        let server_url = values[0].clone();
        let username = values[1].clone();
        // The saved credential covers the typed connection only while the
        // committed setup still names it (design D11).
        let saved_password = self
            .config
            .lock()
            .unwrap()
            .subsonic_setup
            .as_ref()
            .filter(|setup| {
                forms::identity_unchanged(
                    &setup.server_url,
                    &setup.username,
                    &server_url,
                    &username,
                )
            })
            .and_then(|_| mbv_config::load_service_secret(mbv_queue::ServiceKind::Subsonic));
        let saved = saved_password.is_some();
        forms::check_required(&forms::SUBSONIC_SETUP_RULES, &values, saved)?;
        let password = match saved_password {
            Some(password) if forms::value_is_empty(&values[2]) => password,
            _ => typed_password,
        };
        Ok(CheckedSubsonicSetup {
            server_url,
            username,
            password,
            // The pick's value is the layout the commit writes (change
            // `unify-service-setup-lifecycle`, design D9). A Test carries no
            // pick and ignores it.
            levels: forms::levels_for_layout(&values[3]),
        })
    }

    /// Submit the Subsonic setup (spec `subsonic-service` *Setup validates
    /// before commit*): a running attempt refuses the submit, a failed check
    /// reports its refusal on the field it names, and the typed values reach
    /// one bounded `ping` off the core thread. The four fields are the form's
    /// own order: the server URL, the username, the password, and the Library
    /// layout pick's value.
    pub fn submit_subsonic_setup(&mut self, fields: [String; 4]) {
        if self.setup_attempt_runs(SetupService::Subsonic) {
            return;
        }
        let checked = match self.check_subsonic_setup(fields) {
            Ok(checked) => checked,
            Err(refusal) => {
                self.refuse_setup(SetupService::Subsonic, refusal);
                return;
            }
        };
        let rx = (self.subsonic_setup_validation)(SubsonicSetupRequest {
            server_url: checked.server_url,
            username: checked.username,
            password: checked.password,
            levels: checked.levels,
        });
        self.begin_setup_save(SetupService::Subsonic, |s| &mut s.subsonic, rx);
    }

    /// Test the typed Subsonic setup against its server (the Service page's
    /// Test button): the same check a submit runs, then one bounded `ping`
    /// without saving. Nothing of the committed record, the worker, or the
    /// Owner signal changes, and the result is the one toast it raises (design
    /// D5 of `unify-service-setup-lifecycle`). The layout field is ignored.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn test_subsonic_setup(&mut self, fields: [String; 4]) {
        if self.setup_attempt_runs(SetupService::Subsonic) {
            return;
        }
        let checked = match self.check_subsonic_setup(fields) {
            Ok(checked) => checked,
            Err(refusal) => {
                self.refuse_setup(SetupService::Subsonic, refusal);
                return;
            }
        };
        let rx = (self.subsonic_setup_test)(checked.server_url, checked.username, checked.password);
        self.begin_setup_test(SetupService::Subsonic, |s| &mut s.subsonic, rx);
    }
}
