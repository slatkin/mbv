//! The settings store's form methods (the port of `state.ts`'s form
//! half): the field values of the Services setup forms and the feed form's
//! draft, their field updates, the submit and the field exit that hold the
//! keyboard (design D9, D11 step 3), and the Services cards' four footer acts —
//! the one path a button's press and the content cursor's Enter share. The
//! setup field values live in [`super::SettingsUiState`]; these methods move
//! them.

use dioxus_native::prelude::*;
use mbv_client_core::forms::{self, FormRefusal};

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::feeds::GuiSettingsFeed;
use crate::bridge::frame::settings::services::GuiServiceActionIntent;
use crate::bridge::frame::settings::services::GuiSetupService;
use crate::bridge::settings::{GuiSettingsCommand, SnapcastSettingsCommand};

use super::{
    ChoiceMenu, FEED_URL_RULE, FeedFormDraft, FieldAsk, SettingsForm, SettingsState, feed_name_rule,
};
use crate::window::settings::service_setup::{self, FooterAction, PickChoice, SetupCard};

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

    /// Open the pick menu `menu` names on the choice it shows now, or close the
    /// open one (change `snapclient-local-options`: the mixer and the player
    /// are choices, not free text; change `unify-service-setup-lifecycle`,
    /// design D9 adds the Subsonic form's Library layout pick to the one menu).
    /// The menu's own builder puts the cursor on the value the pick shows, and
    /// `None` for a field that names no pick opens nothing.
    pub fn toggle_choice_menu(&self, menu: Option<ChoiceMenu>) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.choice_menu = match ui.choice_menu {
                Some(_) => None,
                None => menu,
            };
        });
    }

    /// Close the open pick menu with no change (Esc, a press outside it).
    pub fn close_choice_menu(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.choice_menu = None;
        });
    }

    /// Move the open pick menu's cursor one row, inside the list's ends (Up and
    /// Down while the menu holds the keyboard).
    pub fn move_choice_menu_cursor(&self, step: isize) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if let Some(menu) = &mut ui.choice_menu {
                let last = menu.entries.saturating_sub(1);
                menu.cursor = menu.cursor.saturating_add_signed(step).min(last);
            }
        });
    }

    /// Choose the row `cursor` names in the pick `field` names. Every pick but
    /// the Filesystem page's Library layout is a field of its form (change
    /// `unify-service-setup-lifecycle`, design D2, D9): the choice writes the
    /// card's field and sends nothing, so it saves only when the user presses
    /// the form's Save. That page carries no Save, so its layout choice is the
    /// write (change `add-filesystem-service`, task 7.5): the row sends the
    /// layout at once. The menu closes either way, and a cursor past the pick's
    /// rows changes nothing.
    pub fn choose_choice(&self, field: &'static str, cursor: usize) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.choice_menu = None;
        });
        match service_setup::pick_choice(field, cursor) {
            Some(PickChoice::FormField { card, value }) => {
                self.edit_setup_field(card, field, None, value);
            }
            Some(PickChoice::Command(command)) => {
                self.link.settings(command);
            }
            None => {}
        }
    }

    /// One card's field values, in its rules' order, as its page paints them
    /// (change `unify-service-setup-lifecycle`, design D2); a card the fill has
    /// not reached yet holds empty fields.
    #[must_use]
    pub fn setup_field_values(&self, card: SetupCard) -> Vec<String> {
        let ui = self.ui.peek();
        ui.setup_list(card).map_or_else(
            || service_setup::empty_values(card),
            |list| list.values.clone(),
        )
    }

    /// Whether the secret field `field` of `card` shows its typed text now
    /// (change `unify-service-setup-lifecycle`, design D6): the fact the field
    /// paints its input's type and face from. The read subscribes, so the flip
    /// below repaints the field.
    #[must_use]
    pub fn secret_shown(&self, card: SetupCard, field: &str) -> bool {
        self.ui.read().secret_shown(card, field)
    }

    /// Flip one secret field's shown fact (design D6): the field's show/hide
    /// control and its content entry both land here, so the pointer and the
    /// keyboard flip the one fact.
    pub fn toggle_secret_shown(&self, card: SetupCard, field: &str) {
        let mut ui = self.ui;
        ui.with_mut(|ui| ui.toggle_secret_shown(card, field));
    }

    /// One secret field's show/hide press, for its well's paint (design D6).
    #[must_use]
    pub fn reveal_secret(&self, card: SetupCard, field: &'static str) -> Callback<()> {
        let settings = self.clone();
        Callback::new(move |()| settings.toggle_secret_shown(card, field))
    }

    /// A setup field's own keystroke (design D2): the value lands in the card's
    /// list, and a refusal the shown frame holds for that same field clears
    /// (design D11 *Timing*). The fill and a keystroke are the only writers, so
    /// a repeated frame never drops a typed value.
    pub fn edit_setup_field(
        &self,
        card: SetupCard,
        field: &str,
        refused: Option<&str>,
        value: String,
    ) {
        let index = service_setup::field_index(card, field);
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if let Some(index) = index
                && let Some(slot) = ui.setup_values_mut(card).get_mut(index)
            {
                *slot = value;
            }
        });
        clear_refused_setup_field(self, card.setup_service(), field, refused);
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

    /// Submit one card's setup form (its Save): every field rides the command
    /// in the card's rule order, and the typed secret stays in the window's own
    /// field — the submit does not clear it (design D2).
    pub fn submit_setup_form(&self, card: SetupCard) {
        self.link.settings(GuiSettingsCommand::SetupSave {
            service: card.setup_service(),
            fields: self.setup_field_values(card),
        });
    }

    /// Submit the form that holds the keyboard (`state.ts`'s
    /// `submitSettingsForm`, design D11, step 3): every field rides the command
    /// and the typed secret stays in its field (design D2). A setup submit
    /// while the form is busy sends nothing.
    pub fn submit_settings_form(&self, content: &GuiSettingsContent) {
        let Some(form) = self.ui.peek().text_field else {
            return;
        };
        match form {
            SettingsForm::EmbySetup => self.submit_setup_card(SetupCard::Emby, content),
            SettingsForm::AudiobookshelfSetup => {
                self.submit_setup_card(SetupCard::Audiobookshelf, content);
            }
            SettingsForm::SubsonicSetup => self.submit_setup_card(SetupCard::Subsonic, content),
            SettingsForm::OpdsSetup => self.submit_setup_card(SetupCard::Opds, content),
            SettingsForm::SnapcastSetup => self.submit_setup_card(SetupCard::Snapcast, content),
            SettingsForm::Feed => self.submit_feed_form(),
            SettingsForm::FilesystemName => self.submit_filesystem_name(content),
        }
    }

    /// Update the Filesystem page's Library name draft.
    pub fn edit_filesystem_name(&self, name: String) {
        let mut ui = self.ui;
        ui.with_mut(|state| {
            state.filesystem_name_draft = Some(name);
        });
    }

    /// Commit the Filesystem page's Library name override to the core.
    pub fn submit_filesystem_name(&self, content: &GuiSettingsContent) {
        let saved = match content {
            GuiSettingsContent::ServiceFilesystem { name, .. } => name.as_deref().unwrap_or(""),
            _ => "",
        };
        let draft = self
            .ui
            .peek()
            .filesystem_name_draft
            .clone()
            .unwrap_or_else(|| saved.to_owned());
        self.link
            .settings(crate::bridge::settings::GuiSettingsCommand::FilesystemName { name: draft });
        let mut ui = self.ui;
        ui.with_mut(|state| {
            state.filesystem_name_draft = None;
        });
        self.blur_settings_field(SettingsForm::FilesystemName);
    }

    /// Submit one connection page's form for the keyboard's Enter: a form whose
    /// attempt runs — a Save or a Test — sends nothing.
    fn submit_setup_card(&self, card: SetupCard, content: &GuiSettingsContent) {
        if !service_setup::setup_facts(card, content).attempt_running() {
            self.submit_setup_form(card);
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

    /// Esc in the field that holds the keyboard (`state.ts`'s
    /// `cancelSettingsForm`, design D11 step 3): a setup field only leaves its
    /// field, so the keyboard returns to the page with every typed value kept
    /// (change `unify-service-setup-lifecycle`, design D8), and the front-end
    /// feed form closes over its field. Every arm hands the keyboard back to
    /// the screen, so Esc does not answer itself a second time (PR 1091 review,
    /// 2026-12-03).
    pub fn escape_settings_field(&self) {
        let Some(form) = self.ui.peek().text_field else {
            return;
        };
        match form {
            SettingsForm::EmbySetup
            | SettingsForm::AudiobookshelfSetup
            | SettingsForm::SubsonicSetup
            | SettingsForm::OpdsSetup
            | SettingsForm::SnapcastSetup
            | SettingsForm::FilesystemName => self.blur_settings_field(form),
            SettingsForm::Feed => {
                let mut ui = self.ui;
                ui.with_mut(|state| {
                    state.feed_form = None;
                    state.text_field = None;
                });
            }
        }
    }

    /// Run one Services card's footer button (`service_setup`'s three
    /// actions): the one act a button's press and the content cursor's Enter
    /// both call, so the two paths cannot send different commands.
    pub fn run_service_footer(&self, card: SetupCard, action: FooterAction) {
        match action {
            FooterAction::Save => self.save_service_footer(card),
            FooterAction::Test => self.test_service_footer(card),
            FooterAction::Remove => self.remove_service_footer(card),
        }
    }

    /// The footer's Save: the card submits its own field list.
    fn save_service_footer(&self, card: SetupCard) {
        self.submit_setup_form(card);
    }

    /// The footer's Test: the typed values ride the command and nothing is
    /// saved, so the fields keep them.
    fn test_service_footer(&self, card: SetupCard) {
        self.link.settings(GuiSettingsCommand::SetupTest {
            service: card.setup_service(),
            fields: self.setup_field_values(card),
        });
    }

    /// The footer's Remove: the removal raises its confirmation, whose answer
    /// removes the committed record and raises the saved count — the fill that
    /// follows is what empties the fields (design D4), so a cancelled
    /// confirmation keeps them.
    fn remove_service_footer(&self, card: SetupCard) {
        match card {
            SetupCard::Emby => self.run_service_action(GuiServiceActionIntent::RemoveEmby),
            SetupCard::Audiobookshelf => {
                self.run_service_action(GuiServiceActionIntent::RemoveAudiobookshelf);
            }
            SetupCard::Subsonic => self.run_service_action(GuiServiceActionIntent::RemoveSubsonic),
            SetupCard::Opds => self.link.settings(GuiSettingsCommand::RemoveOpds),
            SetupCard::Snapcast => self.link.settings(GuiSettingsCommand::Snapcast(
                SnapcastSettingsCommand::Remove,
            )),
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
