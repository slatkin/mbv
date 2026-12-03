//! The settings store's form methods (the port of `state.ts`'s form
//! half): the drafts of the Services setup forms and the feed form, their
//! field updates, and the submit and cancel that hold the keyboard (design
//! D9, D11 step 3). The drafts live in [`super::SettingsUiState`]; these
//! methods move them.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::feeds::GuiSettingsFeed;
use crate::bridge::frame::settings::services::GuiSetupService;
use crate::bridge::settings::GuiSettingsCommand;

use super::{AudiobookshelfSetupDraft, EmbySetupDraft, FeedFormDraft, SettingsForm, SettingsState};

impl SettingsState {
    /// A form's text field holds the keyboard (`state.ts`'s
    /// `focusSettingsField`, the field's DOM `focus`): the key router's step
    /// 3 gate.
    pub fn focus_settings_field(&self, form: SettingsForm) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if ui.text_field != Some(form) {
                ui.text_field = Some(form);
            }
        });
    }

    /// A form's field lost the keyboard (`state.ts`'s `blurSettingsField`):
    /// the `focusout` whose target leaves the form clears the hold.
    pub fn blur_settings_field(&self, form: SettingsForm) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            if ui.text_field == Some(form) {
                ui.text_field = None;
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
    /// Sources pane's dirty rule): the server URL differs, or the username or
    /// password the user typed is non-empty — the committed username is not
    /// stored and the committed secret is never in a frame, so a typed secret
    /// is the change.
    #[must_use]
    pub fn emby_setup_dirty(&self, committed_server_url: &str) -> bool {
        match &self.ui.peek().emby_setup {
            Some(draft) => {
                draft.server_url != committed_server_url
                    || !draft.username.is_empty()
                    || !draft.password.is_empty()
            }
            None => false,
        }
    }

    /// Whether the Audiobookshelf form's draft differs from the committed
    /// values, as [`Self::emby_setup_dirty`] reads Emby's.
    #[must_use]
    pub fn audiobookshelf_setup_dirty(&self, committed_server_url: &str) -> bool {
        match &self.ui.peek().audiobookshelf_setup {
            Some(draft) => draft.server_url != committed_server_url || !draft.api_key.is_empty(),
            None => false,
        }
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
            state.emby_setup = Some(EmbySetupDraft {
                server_url: committed_server_url.to_owned(),
                username: String::new(),
                password: String::new(),
            });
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
            state.audiobookshelf_setup = Some(AudiobookshelfSetupDraft {
                server_url: committed_server_url.to_owned(),
                api_key: String::new(),
            });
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
                self.link.settings(GuiSettingsCommand::SnapcastSubmit);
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
    /// — and the front-end draft reverts with them; the front-end feed form
    /// simply closes.
    pub fn cancel_settings_form(&self, content: &GuiSettingsContent) {
        let ui = self.ui.peek().clone();
        match ui.text_field {
            Some(SettingsForm::EmbySetup) => {
                self.cancel_emby_setup_form(&content.emby_setup().committed_server_url);
            }
            Some(SettingsForm::AudiobookshelfSetup) => {
                self.cancel_audiobookshelf_setup_form(
                    &content.audiobookshelf_setup().committed_server_url,
                );
            }
            Some(SettingsForm::Feed) => {
                let mut ui = self.ui;
                ui.with_mut(|state| {
                    state.feed_form = None;
                    state.text_field = None;
                });
            }
            Some(SettingsForm::SnapcastSetup) => {
                self.link.settings(GuiSettingsCommand::SnapcastCancelSetup);
            }
            Some(SettingsForm::SnapcastPreferences) => {
                // Esc in a field that saves each keystroke only leaves the
                // field, so the keyboard returns to the screen.
                self.blur_settings_field(SettingsForm::SnapcastPreferences);
            }
            None => {}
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
