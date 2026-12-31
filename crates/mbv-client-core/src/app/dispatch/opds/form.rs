//! The OPDS setup form's intents (change `add-opds-ebook-reader`, task 5.1,
//! and change `collapse-service-setup-lifecycle`, row 3.1): the Save and the
//! Test the setup lifecycle arms, and the required check both share. The shape
//! is the Subsonic form's (`dispatch/subsonic/form.rs`) without its Library
//! layout pick, because the catalog has no browse shape of its own.
//!
//! The submit validates off the core thread; [`super::service_completion`]
//! owns what the answer commits.

use crate::app::App;
use crate::app::dispatch::session::service_startup::OpdsSetupRequest;
use crate::app::state::service_setup::SetupService;
use crate::forms::{self, FormRefusal};

/// The values an OPDS Save or Test sends, once the required check passed.
struct CheckedOpdsSetup {
    server_url: String,
    username: String,
    password: String,
}

impl App {
    /// Drop the OPDS setup refusal when it names `field`, as
    /// [`Self::clear_subsonic_setup_refusal`] does for Subsonic. Until the
    /// Settings screen reads the setup slot, this delegates to the shared
    /// lifecycle.
    pub fn clear_opds_setup_refusal(&mut self, field: &str) {
        self.clear_setup_refusal(SetupService::Opds, field);
    }

    /// The one check an OPDS Save and a Test share (spec `opds-service` *OPDS
    /// setup validates against the OPDS root feed before commit*): the typed
    /// values are normalized ([`crate::forms::normalize_setup_values`]), the
    /// required check refuses the first empty required field, and the password
    /// is the typed one, or the saved credential when the field is empty and
    /// the committed setup is the connection the values name (design D11). An
    /// empty password keeps the saved credential, so a repair of the same
    /// account needs no password.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    fn check_opds_setup(&self, fields: [String; 3]) -> Result<CheckedOpdsSetup, FormRefusal> {
        let values = forms::normalize_setup_values(&forms::OPDS_SETUP_RULES, &fields);
        // The secret is kept exactly as typed, so the typed field is taken from
        // the array as the Subsonic check does.
        let [_, _, typed_password] = fields;
        let server_url = values[0].clone();
        let username = values[1].clone();
        let config = self.config.lock().unwrap().clone();
        let saved_password = committed_password(&config, &server_url, &username);
        let saved = saved_password.is_some();
        forms::check_required(&forms::OPDS_SETUP_RULES, &values, saved)?;
        let password = match saved_password {
            Some(password) if forms::value_is_empty(&values[2]) => password,
            _ => typed_password,
        };
        Ok(CheckedOpdsSetup {
            server_url,
            username,
            password,
        })
    }

    /// Submit the OPDS setup (spec `opds-service` *OPDS setup validates against
    /// the OPDS root feed before commit*): a running attempt refuses the submit,
    /// a failed check reports its refusal on the field it names, and the typed
    /// values reach the root-feed validation off the core thread. The three
    /// fields are the form's own order: the server URL, the username, and the
    /// password.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn submit_opds_setup(&mut self, fields: [String; 3]) {
        if self.setup_attempt_runs(SetupService::Opds) {
            return;
        }
        let checked = match self.check_opds_setup(fields) {
            Ok(checked) => checked,
            Err(refusal) => {
                self.refuse_setup(SetupService::Opds, refusal);
                return;
            }
        };
        let rx = (self.opds_setup_validation)(OpdsSetupRequest {
            server_url: checked.server_url,
            username: checked.username,
            password: checked.password,
        });
        self.begin_setup_save(SetupService::Opds, |s| &mut s.opds, rx);
    }

    /// Test the typed OPDS setup against its server (the Service page's Test
    /// button), as [`Self::test_subsonic_setup`] does for Subsonic: the same
    /// check a submit runs, then the root feed without saving. Nothing of the
    /// committed record, the worker, or the Owner signal changes, and the
    /// result is the one toast it raises.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn test_opds_setup(&mut self, fields: [String; 3]) {
        if self.setup_attempt_runs(SetupService::Opds) {
            return;
        }
        let checked = match self.check_opds_setup(fields) {
            Ok(checked) => checked,
            Err(refusal) => {
                self.refuse_setup(SetupService::Opds, refusal);
                return;
            }
        };
        let rx = (self.opds_setup_test)(checked.server_url, checked.username, checked.password);
        self.begin_setup_test(SetupService::Opds, |s| &mut s.opds, rx);
    }
}

/// The saved OPDS password, when the committed setup still names the typed
/// server URL and username: the credential covers no other connection (design
/// D11), so a submit or a Test of a changed identity asks for the password.
fn committed_password(
    config: &crate::app::config::Config,
    server_url: &str,
    username: &str,
) -> Option<String> {
    config
        .opds_setup
        .as_ref()
        .filter(|setup| {
            forms::identity_unchanged(&setup.server_url, &setup.username, server_url, username)
        })
        .and_then(|_| mbv_config::load_opds_secret())
}
