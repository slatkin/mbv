//! The settings store's form methods (the port of `state.ts`'s form
//! half): the drafts of the Services setup forms and the feed form, their
//! field updates, the submit and cancel that hold the keyboard (design D9,
//! D11 step 3), and the Services cards' four footer acts — the one path a
//! button's press and the content cursor's Enter share. The drafts live in
//! [`super::SettingsUiState`]; these methods move them.

use dioxus_native::prelude::*;
use mbv_client_core::forms::{self, FormRefusal};

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::feeds::GuiSettingsFeed;
use crate::bridge::frame::settings::services::{GuiServiceActionIntent, GuiSettingsSetup};
use crate::bridge::frame::settings::services::{GuiSettingsSnapcast, GuiSetupService};
use crate::bridge::settings::{GuiSettingsCommand, SnapcastSettingsCommand};

use super::{
    AudiobookshelfSetupDraft, EmbySetupDraft, FEED_URL_RULE, FeedFormDraft, FieldAsk, SettingsForm,
    SettingsState, SubsonicSetupDraft, feed_name_rule,
};
use crate::window::settings::service_setup::{
    self, FooterAction, SetupCard, audiobookshelf_draft, emby_draft, subsonic_draft,
};

impl SettingsState {
    /// A form's text field holds the keyboard (`state.ts`'s
    /// `focusSettingsField`, the field's DOM `focus`): the key router's step
    /// 3 gate. The field's own `focusin` arms it when the user clicks into the
    /// form, and [`Self::ask_settings_field`] arms it on the act that asks for
    /// the keyboard.
    pub fn focus_settings_field(&self, form: SettingsForm) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if ui.text_field != Some(form) {
                ui.text_field = Some(form);
            }
        });
    }

    /// Ask one setup field for the keyboard: the hold arms and the asked
    /// field is painted focus-while-requested, so it takes the DOM focus too.
    /// A setup well is always visible, so it mounts without the keyboard, and
    /// this act is what puts the keyboard in it — a content cursor's field
    /// entry (run by its press or by Enter), and the field's own focus, which
    /// a click into the field or a Tab onto it runs (PR 1091 review,
    /// 2026-12-03). The hold and the asked fact are one fact with the field's
    /// DOM focus: both entry paths arm them together, and
    /// [`Self::blur_settings_field`] drops them together, so the asked field's
    /// `open` fact always changes on the exit and the DOM focus goes with it.
    /// The ask is rewritten only when it changes, so a focus that arrives with
    /// the ask already set reruns nothing.
    pub fn ask_settings_field(&self, form: SettingsForm, field: &str) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            let same_ask = ui
                .focus_request
                .as_ref()
                .is_some_and(|ask| ask.form == form && ask.field == field);
            ui.text_field = Some(form);
            if !same_ask {
                ui.focus_request = Some(FieldAsk::new(form, field));
            }
        });
    }

    /// A form's field lost the keyboard (`state.ts`'s `blurSettingsField`):
    /// the `focusout` whose target leaves the form clears the hold, and the
    /// ask with it, so a later field entry asks for the field again.
    pub fn blur_settings_field(&self, form: SettingsForm) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if ui.text_field == Some(form) {
                ui.text_field = None;
            }
            if ui
                .focus_request
                .as_ref()
                .is_some_and(|ask| ask.form == form)
            {
                ui.focus_request = None;
            }
        });
    }

    /// The feed form's Cancel (`state.ts`'s inline update on the form's
    /// Cancel button): the form closes and the text-field hold drops with it,
    /// so a movement key reaches the screen router again — removing the
    /// focused field fires no usable `focusout` (the U6 review fix).
    pub fn cancel_feed_form(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.feed_form = None;
            ui.text_field = None;
        });
    }

    /// Open the feed form (`state.ts`'s `openFeedForm`): an add (`None`)
    /// starts empty, an edit seeds the subscription's name, URL, and kind
    /// with its URL as the identity.
    pub fn open_feed_form(&self, feed: Option<&GuiSettingsFeed>) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.feed_form = Some(match feed {
                None => FeedFormDraft {
                    identity: None,
                    name: String::new(),
                    url: String::new(),
                    kind: mbv_queue::FeedKind::Audio,
                    kind_menu: None,
                    refusal: None,
                },
                Some(feed) => FeedFormDraft {
                    identity: Some(feed.url.clone()),
                    name: feed.name.clone(),
                    url: feed.url.clone(),
                    kind: feed.kind,
                    kind_menu: None,
                    refusal: None,
                },
            });
        });
    }

    /// Change one feed-form field (the input's own event, `state.ts`'s
    /// `setFeedForm`): the update applies while the form is open.
    pub fn update_feed_form(&self, update: impl FnOnce(&mut FeedFormDraft)) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if let Some(form) = &mut ui.feed_form {
                update(form);
            }
        });
    }

    /// Change one feed-form field with the field's own keystroke: the value
    /// lands, and a refusal the draft holds for that same field clears
    /// (design D11 *Timing*). A keystroke in another field leaves the
    /// refusal standing.
    pub fn edit_feed_form(&self, field: &str, update: impl FnOnce(&mut FeedFormDraft)) {
        self.update_feed_form(|form| {
            update(form);
            form.clear_refusal_in(field);
        });
    }

    /// Open the feed form's kind menu on the kind the draft shows, or close
    /// it when it is open (the port's stand-in for the former client `<select>`'s
    /// drop-down, see `components/settings_feeds.rs`): the control's press
    /// and the router's Enter on it both run this one toggle.
    pub fn toggle_feed_kind_menu(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            let Some(form) = ui.feed_form.as_mut() else {
                return;
            };
            form.kind_menu = match form.kind_menu {
                Some(_) => None,
                None => super::FEED_KINDS
                    .iter()
                    .position(|candidate| *candidate == form.kind),
            };
        });
    }

    /// Close the kind menu with no change (Esc, a press outside, a second
    /// press on the field).
    pub fn close_feed_kind_menu(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if let Some(form) = &mut ui.feed_form {
                form.kind_menu = None;
            }
        });
    }

    /// Move the kind menu's cursor one kind, inside the list's ends.
    pub fn move_feed_kind_menu_cursor(&self, step: isize) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if let Some(form) = &mut ui.feed_form
                && let Some(cursor) = form.kind_menu
            {
                let last = super::FEED_KINDS.len().saturating_sub(1);
                form.kind_menu = Some(cursor.saturating_add_signed(step).min(last));
            }
        });
    }

    /// Choose the kind at `index`: the draft takes it and the menu closes. An
    /// index outside [`super::FEED_KINDS`] changes nothing.
    pub fn choose_feed_kind(&self, index: usize) {
        let Some(kind) = super::feed_kind_at(index) else {
            return;
        };
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if let Some(form) = &mut ui.feed_form {
                form.kind = kind;
                form.kind_menu = None;
            }
        });
    }

    /// Open the Snapclient pick `field` names on the choice it shows now, or
    /// close it when it is open (change `snapclient-local-options`: the mixer
    /// and the player are choices, not free text). `snapcast` is the frame's
    /// card, so the cursor starts on the saved choice; a pick that saves none
    /// opens on its first row, which is the default the field shows.
    pub fn toggle_snapclient_choice_menu(
        &self,
        snapcast: &GuiSettingsSnapcast,
        field: &'static str,
    ) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.snapclient_choice_menu = match ui.snapclient_choice_menu {
                Some(_) => None,
                None => service_setup::snapclient_choice_menu(field, snapcast),
            };
        });
    }

    /// Close the open Snapclient pick menu with no change (Esc, a press
    /// outside it).
    pub fn close_snapclient_choice_menu(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.snapclient_choice_menu = None;
        });
    }

    /// Move the open Snapclient pick menu's cursor one row, inside the list's
    /// ends (Up and Down while the menu holds the keyboard).
    pub fn move_snapclient_choice_menu_cursor(&self, step: isize) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if let Some(menu) = &mut ui.snapclient_choice_menu {
                let last = menu.entries.saturating_sub(1);
                menu.cursor = menu.cursor.saturating_add_signed(step).min(last);
            }
        });
    }

    /// Choose the row `cursor` names in the pick `field` names: the command
    /// carries the choice to the core, which saves it and signals the local
    /// Owner, and the menu closes. A cursor past the pick's rows sends nothing.
    pub fn choose_snapclient_choice(&self, field: &'static str, cursor: usize) {
        let command = service_setup::snapclient_choice_command(field, cursor);
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.snapclient_choice_menu = None;
        });
        if let Some(command) = command {
            self.link.settings(GuiSettingsCommand::Snapcast(command));
        }
    }

    /// Change one Emby setup field (the input's own event, `state.ts`'s
    /// `setEmbySetupDraft`). A draft the section's first frame has not seeded
    /// yet starts empty, so the keystroke is never dropped.
    pub fn update_emby_setup(&self, update: impl FnOnce(&mut EmbySetupDraft)) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            update(ui.emby_setup.get_or_insert_with(EmbySetupDraft::empty));
        });
    }

    /// Change one Emby setup field with the field's own keystroke, as
    /// [`Self::edit_audiobookshelf_setup`] does for Audiobookshelf.
    pub fn edit_emby_setup(
        &self,
        field: &'static str,
        refused: Option<&str>,
        update: impl FnOnce(&mut EmbySetupDraft),
    ) {
        self.update_emby_setup(update);
        clear_refused_setup_field(self, GuiSetupService::Emby, field, refused);
    }

    /// Change one Audiobookshelf setup field (`state.ts`'s
    /// `setAudiobookshelfSetupDraft`), as [`Self::update_emby_setup`] does for
    /// Emby.
    pub fn update_audiobookshelf_setup(&self, update: impl FnOnce(&mut AudiobookshelfSetupDraft)) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            update(
                ui.audiobookshelf_setup
                    .get_or_insert_with(AudiobookshelfSetupDraft::empty),
            );
        });
    }

    /// Change one Audiobookshelf setup field with the field's own keystroke,
    /// as [`Self::edit_emby_setup`] does for Emby.
    pub fn edit_audiobookshelf_setup(
        &self,
        field: &'static str,
        refused: Option<&str>,
        update: impl FnOnce(&mut AudiobookshelfSetupDraft),
    ) {
        self.update_audiobookshelf_setup(update);
        clear_refused_setup_field(self, GuiSetupService::Audiobookshelf, field, refused);
    }

    /// Change one Subsonic setup field (change `add-subsonic-service`, design
    /// D9), as [`Self::update_emby_setup`] does for Emby.
    pub fn update_subsonic_setup(&self, update: impl FnOnce(&mut SubsonicSetupDraft)) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            update(
                ui.subsonic_setup
                    .get_or_insert_with(SubsonicSetupDraft::empty),
            );
        });
    }

    /// Change one Subsonic setup field with the field's own keystroke, as
    /// [`Self::edit_emby_setup`] does for Emby.
    pub fn edit_subsonic_setup(
        &self,
        field: &'static str,
        refused: Option<&str>,
        update: impl FnOnce(&mut SubsonicSetupDraft),
    ) {
        self.update_subsonic_setup(update);
        clear_refused_setup_field(self, GuiSetupService::Subsonic, field, refused);
    }

    /// Drop a setup form's refusal at the refused field's own keystroke (change
    /// `per-source-settings-pages`, design D11 *Timing*). The refusal lives in
    /// the core's form, so only the core can drop it.
    pub fn clear_setup_refusal(&self, service: GuiSetupService, field: &str) {
        self.link.settings(GuiSettingsCommand::ClearSetupRefusal {
            service,
            field: field.to_owned(),
        });
    }

    /// Whether the Emby form's draft differs from the committed values (the
    /// Emby page's dirty rule, [`service_setup::emby_dirty`]): the fact
    /// Save's and Cancel's disabled states read.
    #[must_use]
    pub fn emby_setup_dirty(&self, committed: &GuiSettingsSetup) -> bool {
        service_setup::emby_dirty(&self.ui.peek(), committed)
    }

    /// Whether the Audiobookshelf form's draft differs from the committed
    /// values, as [`Self::emby_setup_dirty`] reads Emby's.
    #[must_use]
    pub fn audiobookshelf_setup_dirty(&self, committed: &GuiSettingsSetup) -> bool {
        service_setup::audiobookshelf_dirty(&self.ui.peek(), committed)
    }

    /// Whether the Subsonic form's draft differs from the committed values, as
    /// [`Self::emby_setup_dirty`] reads Emby's.
    #[must_use]
    pub fn subsonic_setup_dirty(&self, committed: &GuiSettingsSetup) -> bool {
        service_setup::subsonic_dirty(&self.ui.peek(), committed)
    }

    /// Submit the Emby form (the Emby page's Save button): the draft rides
    /// the command and the typed password leaves the draft at once, so no
    /// draft keeps it past the send.
    pub fn submit_emby_setup_form(&self) {
        let draft = self.ui.peek().emby_setup.clone();
        let Some(draft) = draft else {
            return;
        };
        self.link.settings(GuiSettingsCommand::SetupSave {
            service: GuiSetupService::Emby,
            fields: vec![draft.server_url, draft.username, draft.password],
        });
        let mut ui = self.ui;
        ui.with_mut(|state| {
            if let Some(draft) = &mut state.emby_setup {
                draft.password.clear();
            }
        });
    }

    /// Submit the Audiobookshelf form (the Audiobookshelf page's Save button), as
    /// [`Self::submit_emby_setup_form`] does for Emby.
    pub fn submit_audiobookshelf_setup_form(&self) {
        let draft = self.ui.peek().audiobookshelf_setup.clone();
        let Some(draft) = draft else {
            return;
        };
        self.link.settings(GuiSettingsCommand::SetupSave {
            service: GuiSetupService::Audiobookshelf,
            fields: vec![draft.server_url, draft.api_key],
        });
        let mut ui = self.ui;
        ui.with_mut(|state| {
            if let Some(draft) = &mut state.audiobookshelf_setup {
                draft.api_key.clear();
            }
        });
    }

    /// Submit the Subsonic form (the Subsonic page's Save button), as
    /// [`Self::submit_emby_setup_form`] does for Emby.
    pub fn submit_subsonic_setup_form(&self) {
        let draft = self.ui.peek().subsonic_setup.clone();
        let Some(draft) = draft else {
            return;
        };
        self.link.settings(GuiSettingsCommand::SetupSave {
            service: GuiSetupService::Subsonic,
            fields: vec![draft.server_url, draft.username, draft.password],
        });
        let mut ui = self.ui;
        ui.with_mut(|state| {
            if let Some(draft) = &mut state.subsonic_setup {
                draft.password.clear();
            }
        });
    }

    /// Cancel the Emby form (the Emby page's Cancel button and the form's
    /// Esc): the command reverts the core's form, and the draft reverts to the
    /// committed server URL with the typed username and password cleared —
    /// the fields are always visible, so the form closes nowhere to go.
    pub fn cancel_emby_setup_form(&self, committed: &GuiSettingsSetup) {
        self.link.settings(GuiSettingsCommand::CancelSetup {
            service: GuiSetupService::Emby,
        });
        let mut ui = self.ui;
        ui.with_mut(|state| {
            state.emby_setup = Some(emby_draft(committed));
        });
    }

    /// Cancel the Audiobookshelf form, as [`Self::cancel_emby_setup_form`]
    /// does for Emby.
    pub fn cancel_audiobookshelf_setup_form(&self, committed: &GuiSettingsSetup) {
        self.link.settings(GuiSettingsCommand::CancelSetup {
            service: GuiSetupService::Audiobookshelf,
        });
        let mut ui = self.ui;
        ui.with_mut(|state| {
            state.audiobookshelf_setup = Some(audiobookshelf_draft(committed));
        });
    }

    /// Cancel the Subsonic form, as [`Self::cancel_emby_setup_form`] does for
    /// Emby.
    pub fn cancel_subsonic_setup_form(&self, committed: &GuiSettingsSetup) {
        self.link.settings(GuiSettingsCommand::CancelSetup {
            service: GuiSetupService::Subsonic,
        });
        let mut ui = self.ui;
        ui.with_mut(|state| {
            state.subsonic_setup = Some(subsonic_draft(committed));
        });
    }

    /// Empty the Emby form's draft (the Emby page's Clear button, which
    /// also raises the removal confirmation): every field goes empty, the
    /// state a removal leaves the committed setup in.
    pub fn clear_emby_setup_draft(&self) {
        let mut ui = self.ui;
        ui.with_mut(|state| state.emby_setup = Some(EmbySetupDraft::empty()));
    }

    /// Empty the Audiobookshelf form's draft, as
    /// [`Self::clear_emby_setup_draft`] does for Emby.
    pub fn clear_audiobookshelf_setup_draft(&self) {
        let mut ui = self.ui;
        ui.with_mut(|state| {
            state.audiobookshelf_setup = Some(AudiobookshelfSetupDraft::empty());
        });
    }

    /// Empty the Subsonic form's draft, as
    /// [`Self::clear_emby_setup_draft`] does for Emby.
    pub fn clear_subsonic_setup_draft(&self) {
        let mut ui = self.ui;
        ui.with_mut(|state| {
            state.subsonic_setup = Some(SubsonicSetupDraft::empty());
        });
    }

    /// Submit the form that holds the keyboard (`state.ts`'s
    /// `submitSettingsForm`, design D11, step 3): the typed secret rides the
    /// command and its field clears at once, so no draft keeps it past the
    /// send. A setup submit while the form is busy sends nothing.
    pub fn submit_settings_form(&self, content: &GuiSettingsContent) {
        let ui = self.ui.peek().clone();
        match ui.text_field {
            Some(SettingsForm::EmbySetup) => {
                if setup_busy(content, GuiSetupService::Emby) {
                    return;
                }
                self.submit_emby_setup_form();
            }
            Some(SettingsForm::AudiobookshelfSetup) => {
                if setup_busy(content, GuiSetupService::Audiobookshelf) {
                    return;
                }
                self.submit_audiobookshelf_setup_form();
            }
            Some(SettingsForm::SubsonicSetup) => {
                if setup_busy(content, GuiSetupService::Subsonic) {
                    return;
                }
                self.submit_subsonic_setup_form();
            }
            Some(SettingsForm::Feed) => self.submit_feed_form(),
            Some(SettingsForm::SnapcastSetup) => {
                // The core's submit returns early while the validation runs.
                self.link.settings(GuiSettingsCommand::Snapcast(
                    SnapcastSettingsCommand::Submit,
                ));
            }
            // The Snapclient fields save each keystroke, so Enter has nothing
            // left to send; a keyboard that holds no form sends nothing either.
            Some(SettingsForm::SnapcastPreferences) | None => {}
        }
    }

    /// Submit the feed form (the Feeds page's Save and the focused field's
    /// Enter): the core's required check runs first, and a refusal keeps the
    /// refusal in the draft, the form open, and the keyboard in the refused
    /// field (design D11). A submit that passes sends `feedAdd` or `feedEdit`
    /// and closes the form with the text-field hold, so a movement key reaches
    /// the router again.
    pub fn submit_feed_form(&self) {
        let Some(form) = self.ui.peek().feed_form.clone() else {
            return;
        };
        if let Err(refusal) = check_feed_form(&form) {
            let field = refusal.field;
            self.update_feed_form(move |form| form.refuse(refusal));
            self.ask_settings_field(SettingsForm::Feed, field);
            return;
        }
        match &form.identity {
            None => {
                self.link.settings(GuiSettingsCommand::FeedAdd {
                    name: form.name,
                    url: form.url,
                    kind: form.kind,
                });
            }
            Some(identity) => {
                self.link.settings(GuiSettingsCommand::FeedEdit {
                    url: identity.clone(),
                    name: form.name,
                    kind: form.kind,
                });
            }
        }
        let mut ui = self.ui;
        ui.with_mut(|state| {
            state.feed_form = None;
            state.text_field = None;
        });
    }

    /// Cancel the form that holds the keyboard (`state.ts`'s
    /// `cancelSettingsForm`, design D11, step 3): Esc in a focused field. The
    /// setup forms cancel in the core — whose form stays mounted and reverts
    /// — and the front-end draft reverts with them, while the front-end feed
    /// form simply closes. Every arm hands the keyboard back to the screen:
    /// the feed form closes over its field, and a setup field drops the hold,
    /// so Esc does not answer itself a second time (PR 1091 review,
    /// 2026-12-03).
    pub fn cancel_settings_form(&self, content: &GuiSettingsContent) {
        let ui = self.ui.peek().clone();
        match ui.text_field {
            Some(SettingsForm::EmbySetup) => {
                self.cancel_emby_setup_form(content.emby_setup());
                self.blur_settings_field(SettingsForm::EmbySetup);
            }
            Some(SettingsForm::AudiobookshelfSetup) => {
                self.cancel_audiobookshelf_setup_form(content.audiobookshelf_setup());
                self.blur_settings_field(SettingsForm::AudiobookshelfSetup);
            }
            Some(SettingsForm::SubsonicSetup) => {
                self.cancel_subsonic_setup_form(content.subsonic_setup());
                self.blur_settings_field(SettingsForm::SubsonicSetup);
            }
            Some(SettingsForm::Feed) => {
                let mut ui = self.ui;
                ui.with_mut(|state| {
                    state.feed_form = None;
                    state.text_field = None;
                });
            }
            Some(SettingsForm::SnapcastSetup) => {
                self.link.settings(GuiSettingsCommand::Snapcast(
                    SnapcastSettingsCommand::CancelSetup,
                ));
                self.blur_settings_field(SettingsForm::SnapcastSetup);
            }
            Some(SettingsForm::SnapcastPreferences) => {
                // Esc in a field that saves each keystroke only leaves the
                // field, so the keyboard returns to the screen.
                self.blur_settings_field(SettingsForm::SnapcastPreferences);
            }
            None => {}
        }
    }

    /// Run one Services card's footer button (`service_setup`'s four
    /// actions): the one act a button's press and the content cursor's Enter
    /// both call, so the two paths cannot send different commands.
    pub fn run_service_footer(
        &self,
        card: SetupCard,
        action: FooterAction,
        content: &GuiSettingsContent,
    ) {
        match action {
            FooterAction::Save => self.save_service_footer(card),
            FooterAction::Cancel => self.cancel_service_footer(card, content),
            FooterAction::Test => self.test_service_footer(card, content),
            FooterAction::Clear => self.clear_service_footer(card),
        }
    }

    /// The footer's Save: the Emby and Audiobookshelf drafts submit through
    /// their own forms, and the Snapcast form submits through its command.
    fn save_service_footer(&self, card: SetupCard) {
        match card {
            SetupCard::Emby => self.submit_emby_setup_form(),
            SetupCard::Audiobookshelf => self.submit_audiobookshelf_setup_form(),
            SetupCard::Subsonic => self.submit_subsonic_setup_form(),
            SetupCard::Snapcast => self.link.settings(GuiSettingsCommand::Snapcast(
                SnapcastSettingsCommand::Submit,
            )),
        }
    }

    /// The footer's Cancel: the draft reverts to the committed values, where
    /// the frame carries them — the Snapcast form lives in the core, so its
    /// cancel rides its own command.
    fn cancel_service_footer(&self, card: SetupCard, content: &GuiSettingsContent) {
        match card {
            SetupCard::Emby => {
                self.cancel_emby_setup_form(content.emby_setup());
            }
            SetupCard::Audiobookshelf => {
                self.cancel_audiobookshelf_setup_form(content.audiobookshelf_setup());
            }
            SetupCard::Subsonic => {
                self.cancel_subsonic_setup_form(content.subsonic_setup());
            }
            SetupCard::Snapcast => self.link.settings(GuiSettingsCommand::Snapcast(
                SnapcastSettingsCommand::CancelSetup,
            )),
        }
    }

    /// The footer's Test: the typed values ride the command, whose answer
    /// lands in the form's success or error line, and nothing is saved.
    fn test_service_footer(&self, card: SetupCard, content: &GuiSettingsContent) {
        let command = match card {
            SetupCard::Emby => {
                let draft = self
                    .ui
                    .peek()
                    .emby_setup
                    .clone()
                    .unwrap_or_else(EmbySetupDraft::empty);
                GuiSettingsCommand::SetupTest {
                    service: GuiSetupService::Emby,
                    fields: vec![draft.server_url, draft.username, draft.password],
                }
            }
            SetupCard::Audiobookshelf => {
                let draft = self
                    .ui
                    .peek()
                    .audiobookshelf_setup
                    .clone()
                    .unwrap_or_else(AudiobookshelfSetupDraft::empty);
                GuiSettingsCommand::SetupTest {
                    service: GuiSetupService::Audiobookshelf,
                    fields: vec![draft.server_url, draft.api_key],
                }
            }
            SetupCard::Subsonic => {
                let draft = self
                    .ui
                    .peek()
                    .subsonic_setup
                    .clone()
                    .unwrap_or_else(SubsonicSetupDraft::empty);
                GuiSettingsCommand::SetupTest {
                    service: GuiSetupService::Subsonic,
                    fields: vec![draft.server_url, draft.username, draft.password],
                }
            }
            SetupCard::Snapcast => {
                let setup = &content.snapcast().setup;
                GuiSettingsCommand::Snapcast(SnapcastSettingsCommand::Test {
                    host: setup.host.clone(),
                    port: setup.port.clone(),
                })
            }
        };
        self.link.settings(command);
    }

    /// The footer's Clear: the draft empties, the state a removal leaves the
    /// committed setup in, and the removal raises its confirmation — whose
    /// answer removes the committed record. A cancelled confirmation leaves
    /// the empty draft, which Cancel can revert.
    fn clear_service_footer(&self, card: SetupCard) {
        match card {
            SetupCard::Emby => {
                self.clear_emby_setup_draft();
                self.run_service_action(GuiServiceActionIntent::RemoveEmby);
            }
            SetupCard::Audiobookshelf => {
                self.clear_audiobookshelf_setup_draft();
                self.run_service_action(GuiServiceActionIntent::RemoveAudiobookshelf);
            }
            SetupCard::Subsonic => {
                self.clear_subsonic_setup_draft();
                self.run_service_action(GuiServiceActionIntent::RemoveSubsonic);
            }
            SetupCard::Snapcast => {
                // The form's fields empty through the fill command, and the
                // removal raises its own confirmation.
                self.link.settings(GuiSettingsCommand::Snapcast(
                    SnapcastSettingsCommand::SetupForm {
                        host: String::new(),
                        port: String::new(),
                    },
                ));
                self.link.settings(GuiSettingsCommand::Snapcast(
                    SnapcastSettingsCommand::Remove,
                ));
            }
        }
    }
}

/// Run the core's required check over the fields the feed form paints, in paint
/// order (design D11 *The rules*): an add's Name and URL, where the URL is
/// required and the name is optional because the add fetches the feed's title,
/// and an edit's Name alone, which an edit must hold because it renames the
/// subscription; an edit's URL is the subscription's identity rather than a
/// field.
fn check_feed_form(form: &FeedFormDraft) -> Result<(), FormRefusal> {
    let adding = form.identity.is_none();
    let name = feed_name_rule(!adding);
    if adding {
        return forms::check_required(
            &[name, FEED_URL_RULE],
            &[form.name.clone(), form.url.clone()],
            false,
        );
    }
    let values = [form.name.clone()];
    forms::check_required(&[name], &values, false)
}

/// Drop a setup form's refusal when the keystroke lands in the very field it
/// names (design D11 *Timing*): a keystroke in another field leaves the refusal
/// standing. `refused` is the field the shown frame's refusal names.
fn clear_refused_setup_field(
    settings: &SettingsState,
    service: GuiSetupService,
    field: &str,
    refused: Option<&str>,
) {
    if refused == Some(field) {
        settings.clear_setup_refusal(service, field);
    }
}

/// Whether the named setup form is busy (`state.ts`'s `setupBusy`), so a
/// submit under a running validation sends nothing.
fn setup_busy(content: &GuiSettingsContent, service: GuiSetupService) -> bool {
    match service {
        GuiSetupService::Emby => content.emby_setup().busy,
        GuiSetupService::Audiobookshelf => content.audiobookshelf_setup().busy,
        GuiSetupService::Subsonic => content.subsonic_setup().busy,
    }
}
