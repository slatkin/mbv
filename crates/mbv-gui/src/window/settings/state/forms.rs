//! The settings store's form methods (the port of `state.ts`'s form
//! half): the drafts of the Services setup forms and the feed form, their
//! field updates, the submit and cancel that hold the keyboard (design D9,
//! D11 step 3), and the Services cards' four footer acts — the one path a
//! button's press and the content cursor's Enter share. The drafts live in
//! [`super::SettingsUiState`]; these methods move them.

use dioxus_native::prelude::*;
use mbv_config::Mixer;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::feeds::GuiSettingsFeed;
use crate::bridge::frame::settings::services::GuiServiceActionIntent;
use crate::bridge::frame::settings::services::GuiSetupService;
use crate::bridge::settings::{GuiSettingsCommand, SnapcastSettingsCommand};

use super::{
    AudiobookshelfSetupDraft, EmbySetupDraft, FeedFormDraft, FieldAsk, SettingsForm, SettingsState,
};
use crate::window::settings::service_setup::{
    self, FooterAction, SetupCard, audiobookshelf_draft, emby_draft,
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
                },
                Some(feed) => FeedFormDraft {
                    identity: Some(feed.url.clone()),
                    name: feed.name.clone(),
                    url: feed.url.clone(),
                    kind: feed.kind,
                    kind_menu: None,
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

    /// Open the Snapclient mixer field's menu on the mixer it shows now, or
    /// close it when it is open (change `snapclient-local-options`: the field
    /// is a choice, not free text). `current` is the frame's saved mixer, and
    /// the menu's cursor starts on it; `None` opens on the first value, because
    /// no value is saved and the field shows the default.
    pub fn toggle_snapclient_mixer_menu(&self, current: Option<Mixer>) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.snapclient_mixer_menu = match ui.snapclient_mixer_menu {
                Some(_) => None,
                None => Some(
                    current
                        .and_then(|mixer| {
                            super::SNAPCLIENT_MIXERS
                                .iter()
                                .position(|candidate| *candidate == mixer)
                        })
                        .unwrap_or(0),
                ),
            };
        });
    }

    /// Close the Snapclient mixer menu with no change (Esc, a press outside
    /// it).
    pub fn close_snapclient_mixer_menu(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.snapclient_mixer_menu = None;
        });
    }

    /// Move the Snapclient mixer menu's cursor one mixer, inside the list's
    /// ends (Up and Down while the menu holds the keyboard).
    pub fn move_snapclient_mixer_menu_cursor(&self, step: isize) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if let Some(cursor) = ui.snapclient_mixer_menu {
                let last = super::SNAPCLIENT_MIXERS.len().saturating_sub(1);
                ui.snapclient_mixer_menu = Some(cursor.saturating_add_signed(step).min(last));
            }
        });
    }

    /// Choose the mixer at `index`: the command carries it to the core, which
    /// saves it and signals the local Owner, and the menu closes. An index
    /// outside [`super::SNAPCLIENT_MIXERS`] sends nothing.
    pub fn choose_snapclient_mixer(&self, index: usize) {
        let Some(mixer) = super::SNAPCLIENT_MIXERS.get(index).copied() else {
            return;
        };
        self.link.settings(GuiSettingsCommand::Snapcast(
            SnapcastSettingsCommand::SnapclientMixer { mixer: Some(mixer) },
        ));
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            ui.snapclient_mixer_menu = None;
        });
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

    /// Whether the Emby form's draft differs from the committed values (the
    /// Sources pane's dirty rule, [`service_setup::emby_dirty`]): the fact
    /// Save's and Cancel's disabled states read.
    #[must_use]
    pub fn emby_setup_dirty(&self, committed_server_url: &str) -> bool {
        service_setup::emby_dirty(&self.ui.peek(), committed_server_url)
    }

    /// Whether the Audiobookshelf form's draft differs from the committed
    /// values, as [`Self::emby_setup_dirty`] reads Emby's.
    #[must_use]
    pub fn audiobookshelf_setup_dirty(&self, committed_server_url: &str) -> bool {
        service_setup::audiobookshelf_dirty(&self.ui.peek(), committed_server_url)
    }

    /// Submit the Emby form (the Sources pane's Save button): the draft rides
    /// the command and the typed password leaves the draft at once, so no
    /// draft keeps it past the send.
    pub fn submit_emby_setup_form(&self) {
        let draft = self.ui.peek().emby_setup.clone();
        let Some(draft) = draft else {
            return;
        };
        self.link.settings(GuiSettingsCommand::EmbySetup {
            server_url: draft.server_url,
            username: draft.username,
            password: draft.password,
        });
        let mut ui = self.ui;
        ui.with_mut(|state| {
            if let Some(draft) = &mut state.emby_setup {
                draft.password.clear();
            }
        });
    }

    /// Submit the Audiobookshelf form (the Sources pane's Save button), as
    /// [`Self::submit_emby_setup_form`] does for Emby.
    pub fn submit_audiobookshelf_setup_form(&self) {
        let draft = self.ui.peek().audiobookshelf_setup.clone();
        let Some(draft) = draft else {
            return;
        };
        self.link.settings(GuiSettingsCommand::AudiobookshelfSetup {
            server_url: draft.server_url,
            api_key: draft.api_key,
        });
        let mut ui = self.ui;
        ui.with_mut(|state| {
            if let Some(draft) = &mut state.audiobookshelf_setup {
                draft.api_key.clear();
            }
        });
    }

    /// Cancel the Emby form (the Sources pane's Cancel button and the form's
    /// Esc): the command reverts the core's form, and the draft reverts to the
    /// committed server URL with the typed username and password cleared —
    /// the fields are always visible, so the form closes nowhere to go.
    pub fn cancel_emby_setup_form(&self, committed_server_url: &str) {
        self.link.settings(GuiSettingsCommand::CancelSetup {
            service: GuiSetupService::Emby,
        });
        let mut ui = self.ui;
        ui.with_mut(|state| {
            state.emby_setup = Some(emby_draft(committed_server_url));
        });
    }

    /// Cancel the Audiobookshelf form, as [`Self::cancel_emby_setup_form`]
    /// does for Emby.
    pub fn cancel_audiobookshelf_setup_form(&self, committed_server_url: &str) {
        self.link.settings(GuiSettingsCommand::CancelSetup {
            service: GuiSetupService::Audiobookshelf,
        });
        let mut ui = self.ui;
        ui.with_mut(|state| {
            state.audiobookshelf_setup = Some(audiobookshelf_draft(committed_server_url));
        });
    }

    /// Empty the Emby form's draft (the Sources pane's Clear button, which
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

    /// Submit the feed form (the Sources pane's Save and the focused field's
    /// Enter): an add sends `feedAdd`, an edit `feedEdit`, and the form closes
    /// with the text-field hold, so a movement key reaches the router again.
    pub fn submit_feed_form(&self) {
        let Some(form) = self.ui.peek().feed_form.clone() else {
            return;
        };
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
                self.cancel_emby_setup_form(&content.emby_setup().committed_server_url);
                self.blur_settings_field(SettingsForm::EmbySetup);
            }
            Some(SettingsForm::AudiobookshelfSetup) => {
                self.cancel_audiobookshelf_setup_form(
                    &content.audiobookshelf_setup().committed_server_url,
                );
                self.blur_settings_field(SettingsForm::AudiobookshelfSetup);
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
                self.cancel_emby_setup_form(&content.emby_setup().committed_server_url);
            }
            SetupCard::Audiobookshelf => {
                self.cancel_audiobookshelf_setup_form(
                    &content.audiobookshelf_setup().committed_server_url,
                );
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
                GuiSettingsCommand::EmbySetupTest {
                    server_url: draft.server_url,
                    username: draft.username,
                    password: draft.password,
                }
            }
            SetupCard::Audiobookshelf => {
                let draft = self
                    .ui
                    .peek()
                    .audiobookshelf_setup
                    .clone()
                    .unwrap_or_else(AudiobookshelfSetupDraft::empty);
                GuiSettingsCommand::AudiobookshelfSetupTest {
                    server_url: draft.server_url,
                    api_key: draft.api_key,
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

/// Whether the named setup form is busy (`state.ts`'s `setupBusy`), so a
/// submit under a running validation sends nothing.
fn setup_busy(content: &GuiSettingsContent, service: GuiSetupService) -> bool {
    match service {
        GuiSetupService::Emby => content.emby_setup().busy,
        GuiSetupService::Audiobookshelf => content.audiobookshelf_setup().busy,
    }
}
