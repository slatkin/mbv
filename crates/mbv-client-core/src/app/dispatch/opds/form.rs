//! The OPDS setup form's intents (change `add-opds-ebook-reader`, task 5.1):
//! the fields it mounts, the Save and Test attempts it arms, and the cancel
//! that reverts them. The shape is the Subsonic form's
//! (`dispatch/subsonic/form.rs`) without its Library layout pick, because the
//! catalog has no browse shape of its own to name.
//!
//! The submit validates off the core thread; [`super::service_completion`]
//! owns what the answer commits.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::OpdsSetupRequest;
use crate::app::dispatch::session::services_forms::OpdsSetupForm;
use crate::forms;

impl App {
    /// Mount the OPDS setup form from the committed record: the server URL and
    /// username it holds, an empty password, and the Service state it reports.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn open_opds_setup(&mut self) {
        let config = self.config.lock().unwrap().clone();
        self.open_opds_setup_from(&config);
    }

    /// Mount the form from `config`'s committed record, for the caller that
    /// already holds it (the Services setup-page mount).
    pub(in crate::app) fn open_opds_setup_from(&mut self, config: &crate::app::config::Config) {
        let (server_url, username) = opds_committed_fields(config);
        self.setup.opds_setup_form = Some(OpdsSetupForm::fresh(
            [server_url, username, String::new()],
            self.opds_runtime.gate.state,
        ));
    }

    /// Fill the OPDS setup form with a submitted command's fields, as
    /// [`Self::fill_subsonic_setup_form`] does for Subsonic. The three fields
    /// are the form's own order: the server URL, the username, and the
    /// password.
    pub fn fill_opds_setup_form(&mut self, fields: [String; 3]) {
        if self.setup.opds_setup_form.is_none() {
            self.open_opds_setup();
        }
        if let Some(form) = self.setup.opds_setup_form.as_mut() {
            form.fields = fields;
        }
    }

    /// Drop the OPDS form's refusal when it names `field`, as
    /// [`Self::clear_subsonic_setup_refusal`] does for Subsonic.
    pub fn clear_opds_setup_refusal(&mut self, field: &str) {
        if let Some(form) = self.setup.opds_setup_form.as_mut() {
            form.clear_refusal_in(field);
        }
    }

    /// Submit the OPDS setup form (spec `opds-service` *OPDS setup validates
    /// against the OPDS root feed before commit*): the required check
    /// ([`crate::forms::check_required`]) refuses the first empty required
    /// field, then the typed values are validated against the OPDS root feed
    /// off the core thread. An empty password keeps the saved credential while
    /// the committed server URL and username still name that connection, so a
    /// repair of the same account needs no password.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn submit_opds_setup(&mut self) {
        let Some(form) = self.setup.opds_setup_form.as_mut() else {
            return;
        };
        if form.busy {
            return;
        }
        let config = self.config.lock().unwrap().clone();
        let values = forms::normalize_setup_values(&forms::OPDS_SETUP_RULES, &form.fields);
        let server_url = values[0].clone();
        let username = values[1].clone();
        // The saved credential covers the typed connection only while the
        // committed setup still names it (design D11).
        let saved_password = config
            .opds_setup
            .as_ref()
            .filter(|setup| {
                forms::identity_unchanged(
                    &setup.server_url,
                    &setup.username,
                    &server_url,
                    &username,
                )
            })
            .and_then(|_| mbv_config::load_opds_secret());
        let saved = saved_password.is_some();
        if let Err(refusal) = forms::check_required(&forms::OPDS_SETUP_RULES, &values, saved) {
            form.refuse(refusal);
            return;
        }
        form.clear_refusal();
        form.fields[0].clone_from(&server_url);
        form.fields[1].clone_from(&username);
        let password = match saved_password {
            Some(password) if forms::value_is_empty(&values[2]) => password,
            _ => std::mem::take(&mut form.fields[2]),
        };
        // The rollback target is the Service state as of this submit: the
        // always-mounted form outlives the state it was seeded from.
        form.previous_state = self.opds_runtime.gate.state;
        let generation = self.opds_runtime.begin_setup();
        form.generation = Some(generation);
        form.busy = true;
        let progress = form.begin_attempt("Validating OPDS setup…");
        let previous_state = form.previous_state;
        self.setup.opds_setup_rx = Some((self.opds_setup_validation)(OpdsSetupRequest {
            server_url,
            username,
            password,
            generation,
            previous_state,
        }));
        self.flash(progress, ToastSeverity::Neutral);
    }

    /// Test the typed OPDS setup against its server (the Service page's Test
    /// button), as [`Self::test_subsonic_setup`] does for Subsonic: the typed
    /// values are checked against the root feed without saving them, and
    /// nothing of the committed record or the worker changes. The result is the
    /// one toast it raises.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned, as
    /// every core reader of it already does.
    pub fn test_opds_setup(&mut self, server_url: &str, username: &str, password: &str) {
        let Some(form) = self.setup.opds_setup_form.as_mut() else {
            return;
        };
        let values = forms::normalize_setup_values(
            &forms::OPDS_SETUP_RULES,
            &[
                server_url.to_owned(),
                username.to_owned(),
                password.to_owned(),
            ],
        );
        let server_url = values[0].clone();
        let username = values[1].clone();
        let config = self.config.lock().unwrap().clone();
        // An empty password tests the saved credential against the typed
        // connection, as the keep-save does; a typed password tests the typed
        // values (design D11).
        let saved_password = config
            .opds_setup
            .as_ref()
            .filter(|setup| {
                forms::identity_unchanged(
                    &setup.server_url,
                    &setup.username,
                    &server_url,
                    &username,
                )
            })
            .and_then(|_| mbv_config::load_opds_secret());
        let saved = saved_password.is_some();
        if let Err(refusal) = forms::check_required(&forms::OPDS_SETUP_RULES, &values, saved) {
            form.refuse(refusal);
            return;
        }
        form.clear_refusal();
        let password = match saved_password {
            Some(saved) if forms::value_is_empty(&values[2]) => saved,
            _ => values[2].clone(),
        };
        let progress = form.begin_attempt("Testing OPDS connection…");
        self.setup.opds_test_rx = Some((self.opds_setup_test)(server_url, username, password));
        self.flash(progress, ToastSeverity::Neutral);
    }
}

/// The committed OPDS server URL and username, else empty fields: the form
/// seeds from these, and the saved credential covers only a submit whose values
/// still name them.
fn opds_committed_fields(config: &crate::app::config::Config) -> (String, String) {
    config.opds_setup.as_ref().map_or_else(
        || (String::new(), String::new()),
        |setup| (setup.server_url.clone(), setup.username.clone()),
    )
}
