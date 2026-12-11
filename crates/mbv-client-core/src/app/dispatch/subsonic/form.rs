//! The Subsonic setup form's intents (change `add-subsonic-service`, task
//! 8.1, and its Test action in task 8.3): the fields it mounts, the Save and
//! Test attempts it arms, and the cancel that reverts them. The shape is the
//! Audiobookshelf form's (`dispatch/session/services_settings.rs`), extended as
//! Emby's is by the password the form keeps instead of demanding (design D8
//! *repair*).
//!
//! The submit validates off the core thread; [`super::service_completion`]
//! owns what the answer commits.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::session::service_startup::SubsonicSetupRequest;
use crate::app::dispatch::session::services_forms::{SetupForm, SubsonicSetupForm};
use crate::forms;

impl App {
    fn open_subsonic_setup(&mut self) {
        let config = self.config.lock().unwrap().clone();
        self.open_subsonic_setup_from(&config);
    }

    fn open_subsonic_setup_from(&mut self, config: &crate::app::config::Config) {
        let (server_url, username) = subsonic_committed_fields(config);
        // The layout in force seeds the pick, so the form shows the shape the
        // committed configuration names (change `unify-service-setup-lifecycle`,
        // design D9).
        let layout = forms::layout_for_levels(&config.subsonic_music.levels).to_owned();
        self.setup.subsonic_setup_form = Some(SubsonicSetupForm::fresh(
            [server_url, username, String::new(), layout],
            self.subsonic_runtime.gate.state,
        ));
    }

    /// Mount the Subsonic setup form unless a mounted one still holds its
    /// fields: a running attempt or a refusal keeps them, and an idle form
    /// re-seeds from `config`.
    pub(in crate::app) fn ensure_subsonic_setup_form(
        &mut self,
        config: &crate::app::config::Config,
    ) {
        if self
            .setup
            .subsonic_setup_form
            .as_ref()
            .is_some_and(SetupForm::holds)
        {
            return;
        }
        self.open_subsonic_setup_from(config);
    }

    /// Fill the Subsonic setup form with a submitted command's fields, as
    /// [`Self::fill_emby_setup_form`] does for Emby. The four fields are the
    /// form's own order: the server URL, the username, the password, and the
    /// Library layout pick's value.
    pub fn fill_subsonic_setup_form(&mut self, fields: [String; 4]) {
        if self.setup.subsonic_setup_form.is_none() {
            self.open_subsonic_setup();
        }
        if let Some(form) = self.setup.subsonic_setup_form.as_mut() {
            form.fields = fields;
        }
    }

    /// Drop the Subsonic form's refusal when it names `field`, as
    /// [`Self::clear_emby_setup_refusal`] does for Emby.
    pub fn clear_subsonic_setup_refusal(&mut self, field: &str) {
        if let Some(form) = self.setup.subsonic_setup_form.as_mut() {
            form.clear_refusal_in(field);
        }
    }

    /// Submit the Subsonic setup form (spec `subsonic-service` *Setup validates
    /// before commit*): the required check
    /// ([`crate::forms::check_required`]) refuses the first empty required
    /// field, then the typed values are validated with one bounded `ping` off
    /// the core thread. An empty password keeps the saved credential while the
    /// committed server URL and username still name that connection, so a
    /// repair of the same account needs no password.
    ///
    /// The typed values reach the worker through
    /// [`crate::forms::normalize_setup_values`], which the Test runs over its
    /// values too, so both actions send the password exactly as typed.
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned.
    pub fn submit_subsonic_setup(&mut self) {
        let Some(form) = self.setup.subsonic_setup_form.as_mut() else {
            return;
        };
        if form.busy {
            return;
        }
        let config = self.config.lock().unwrap().clone();
        let values = forms::normalize_setup_values(&forms::SUBSONIC_SETUP_RULES, &form.fields);
        let server_url = values[0].clone();
        let username = values[1].clone();
        // The pick's value is the layout the commit writes (change
        // `unify-service-setup-lifecycle`, design D9), so it rides the attempt
        // with the values the server is checked against.
        let levels = forms::levels_for_layout(&values[3]);
        // The saved credential covers the typed connection only while the
        // committed setup still names it (design D11).
        let saved_password = config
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
        if let Err(refusal) = forms::check_required(&forms::SUBSONIC_SETUP_RULES, &values, saved) {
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
        form.previous_state = self.subsonic_runtime.gate.state;
        let generation = self.subsonic_runtime.begin_setup();
        form.generation = Some(generation);
        form.busy = true;
        let progress = form.begin_attempt("Validating Subsonic setup…");
        let previous_state = form.previous_state;
        self.setup.subsonic_setup_rx =
            Some((self.subsonic_setup_validation)(SubsonicSetupRequest {
                server_url,
                username,
                password,
                levels,
                generation,
                previous_state,
            }));
        self.flash(progress, ToastSeverity::Neutral);
    }

    /// Test the typed Subsonic setup against its server (the Service page's
    /// Test button, task 8.3), as [`Self::test_audiobookshelf_setup`] does for
    /// Audiobookshelf: the typed values are pinged without saving them, and
    /// nothing of the committed record, the worker, or the Owner signal
    /// changes. The result is the one toast it raises (design D5 of
    /// `unify-service-setup-lifecycle`).
    ///
    /// # Panics
    ///
    /// Panics while reading the configuration when its lock is poisoned, as
    /// every core reader of it already does.
    pub fn test_subsonic_setup(&mut self, server_url: &str, username: &str, password: &str) {
        let Some(form) = self.setup.subsonic_setup_form.as_mut() else {
            return;
        };
        let values = forms::normalize_setup_values(
            &forms::SUBSONIC_SETUP_RULES,
            &[
                server_url.to_owned(),
                username.to_owned(),
                password.to_owned(),
                // The Test checks the connection alone, so the layout field
                // rides empty: it saves nothing (change
                // `unify-service-setup-lifecycle`, design D9).
                String::new(),
            ],
        );
        let server_url = values[0].clone();
        let username = values[1].clone();
        let config = self.config.lock().unwrap().clone();
        // An empty password tests the saved credential against the typed
        // connection, as the keep-save does; a typed password tests the typed
        // values. The saved credential cannot cover another connection, so the
        // check refuses an empty field over a changed identity (design D11).
        let saved_password = config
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
        if let Err(refusal) = forms::check_required(&forms::SUBSONIC_SETUP_RULES, &values, saved) {
            form.refuse(refusal);
            return;
        }
        form.clear_refusal();
        let password = match saved_password {
            Some(saved) if forms::value_is_empty(&values[2]) => saved,
            _ => values[2].clone(),
        };
        let progress = form.begin_attempt("Testing Subsonic connection…");
        self.setup.subsonic_test_rx =
            Some((self.subsonic_setup_test)(server_url, username, password));
        self.flash(progress, ToastSeverity::Neutral);
    }
}

/// The committed Subsonic server URL and username, else empty fields: the form
/// seeds from these, and the saved credential covers only a submit whose values
/// still name them.
fn subsonic_committed_fields(config: &crate::app::config::Config) -> (String, String) {
    config.subsonic_setup.as_ref().map_or_else(
        || (String::new(), String::new()),
        |setup| (setup.server_url.clone(), setup.username.clone()),
    )
}
