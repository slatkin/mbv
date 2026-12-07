//! The settings store's frame-fold methods (the port of `state.ts`'s
//! `syncSettingsFrame` and `resetSettingsUi`): one arriving frame folds
//! into the interaction state, and a UI reset drops it whole (design D1,
//! D10).

use dioxus_native::prelude::*;
use mbv_client_core::forms::FormRefusal;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::GuiSettingsFrame;

use crate::window::settings::entries::{entry_id, settings_entries};
use crate::window::settings::service_setup::{
    SetupCard, audiobookshelf_draft, emby_draft, subsonic_draft,
};

use super::{
    FieldAsk, SettingsForm, SettingsPane, SettingsState, SettingsUiState, entry_id_string,
};

impl SettingsState {
    /// Fold one arriving frame's Settings section into the interaction state
    /// (`state.ts`'s `syncSettingsFrame`): the screen's open resets
    /// everything (a reopen starts on the sidebar at the frame's section), a
    /// section change re-anchors the sidebar cursor and moves the keyboard to
    /// the content — opening a section shows it (the spec's *Narrow window*
    /// requirement) — and the frame's answer ends a sent capture. Each setup
    /// draft seeds from the frame's committed server URL while it is unset —
    /// a section change resets it, so arriving at a Service page shows the
    /// saved values. `None` closes the screen's state whole.
    pub fn sync_settings_frame(&self, settings: Option<&GuiSettingsFrame>) {
        let mut ui = self.ui;
        let Some(settings) = settings else {
            // A closed screen resets the state whole; an already-closed one
            // keeps its value, so the write marks no subscriber.
            ui.with_mut(|ui| {
                if *ui != SettingsUiState::initial() {
                    *ui = SettingsUiState::initial();
                }
            });
            return;
        };
        ui.with_mut(|ui| {
            let next = fold_frame(ui, settings);
            if *ui != next {
                *ui = next;
            }
        });
    }

    /// Reset the interaction state whole (`state.ts`'s `resetSettingsUi`,
    /// design D10): a new `uiResetEpoch` drops the cursors, the drafts, the
    /// marks, and the capture while the core keeps the open section.
    pub fn reset_settings_ui(&self) {
        let mut ui = self.ui;
        ui.with_mut(|ui| {
            *ui = SettingsUiState {
                section: ui.section,
                ..SettingsUiState::initial()
            };
        });
    }
}

/// One arriving frame folded into the interaction state (`state.ts`'s
/// `syncSettingsFrame` update body).
#[must_use]
fn fold_frame(ui: &SettingsUiState, settings: &GuiSettingsFrame) -> SettingsUiState {
    let mut next = ui.clone();
    if ui.section != Some(settings.section) {
        let sidebar_cursor = settings
            .sections
            .iter()
            .position(|slot| slot.section == settings.section)
            .unwrap_or(0);
        let opened = ui.section.is_none();
        next = SettingsUiState {
            // A fresh open lands the keyboard on the sidebar; a section
            // change while the screen is open shows the new section.
            pane: if opened {
                SettingsPane::Sidebar
            } else {
                SettingsPane::Content
            },
            sidebar_cursor,
            section: Some(settings.section),
            ..SettingsUiState::initial()
        };
    }
    // The frame answered the sent capture: the new chord or the refusal
    // paints where the prompt was.
    if next.capture.as_ref().is_some_and(|capture| capture.sent) {
        next.capture = None;
    }
    // A refusal the form reports moves the content cursor and the keyboard to
    // the field it names, once per refusal (design D11 *Timing*).
    next = move_to_refusal(next, settings);
    if !hosts_setup_well(&settings.content) {
        // Another page shows: no setup field holds the keyboard.
        if matches!(
            next.text_field,
            Some(
                SettingsForm::EmbySetup
                    | SettingsForm::AudiobookshelfSetup
                    | SettingsForm::SubsonicSetup
                    | SettingsForm::SnapcastSetup
                    | SettingsForm::SnapcastPreferences
            )
        ) {
            next.text_field = None;
        }
        next.focus_request = None;
    }
    if !carries_setup_draft(&settings.content) {
        // Another page shows: no setup draft rides the screen.
        next.emby_setup = None;
        next.audiobookshelf_setup = None;
        next.subsonic_setup = None;
        return next;
    }
    if next.emby_setup.is_none() {
        next.emby_setup = Some(emby_draft(settings.content.emby_setup()));
    }
    // A saved username that arrives after the draft was seeded (Emby's
    // connect reads it) fills the empty field while the keyboard is not in it.
    if next.text_field != Some(SettingsForm::EmbySetup)
        && let Some(draft) = &mut next.emby_setup
        && draft.username.is_empty()
    {
        draft
            .username
            .clone_from(&settings.content.emby_setup().committed_username);
    }
    if next.audiobookshelf_setup.is_none() {
        next.audiobookshelf_setup = Some(audiobookshelf_draft(
            settings.content.audiobookshelf_setup(),
        ));
    }
    if next.subsonic_setup.is_none() {
        next.subsonic_setup = Some(subsonic_draft(settings.content.subsonic_setup()));
    }
    next
}

/// Move the content cursor and the keyboard to the first refused field, once per
/// refusal (design D11 *Timing*): the content cursor rests on the field's entry,
/// and the DOM focus follows the ask the cursor's own field entry sets. A frame
/// that carries the refusal again leaves both where the user put them, and a
/// form that reports no refusal clears the fact for the next one.
#[must_use]
fn move_to_refusal(mut next: SettingsUiState, settings: &GuiSettingsFrame) -> SettingsUiState {
    let Some((card, refusal)) = frame_refusal(&settings.content) else {
        next.focused_refusal = None;
        return next;
    };
    if next.focused_refusal.as_ref() == Some(refusal) {
        return next;
    }
    let wanted = entry_id::service_field(card, refusal.field);
    if let Some(index) = settings_entries(&settings.content, &next.choice_marks)
        .iter()
        .position(|entry| entry_id_string(entry) == wanted)
    {
        next.content_cursor = index;
    }
    next.text_field = Some(card.form());
    next.focus_request = Some(FieldAsk::new(card.form(), refusal.field));
    next.focused_refusal = Some(refusal.clone());
    next
}

/// The refusal a setup form reports, with the card whose well paints it: the
/// field the content cursor and the keyboard move to (design D11 *Timing*).
fn frame_refusal(content: &GuiSettingsContent) -> Option<(SetupCard, &FormRefusal)> {
    match content {
        GuiSettingsContent::ServiceEmby { setup, .. } => setup
            .refusal
            .as_ref()
            .map(|refusal| (SetupCard::Emby, refusal)),
        GuiSettingsContent::ServiceAudiobookshelf { setup, .. } => setup
            .refusal
            .as_ref()
            .map(|refusal| (SetupCard::Audiobookshelf, refusal)),
        GuiSettingsContent::ServiceSnapcast { snapcast } => snapcast
            .setup
            .refusal
            .as_ref()
            .map(|refusal| (SetupCard::Snapcast, refusal)),
        GuiSettingsContent::ServiceSubsonic { setup, .. } => setup
            .refusal
            .as_ref()
            .map(|refusal| (SetupCard::Subsonic, refusal)),
        _ => None,
    }
}

/// Whether `content` paints a setup well, whose text field the keyboard can
/// hold (change `per-source-settings-pages`, design D5): the Emby,
/// Audiobookshelf, and Subsonic setup forms and the Snapcast card's two wells —
/// its setup form and its Snapclient preferences. A page keeps the hold across
/// an arriving frame, because its painter echoes the typed values back into the
/// frame and a dropped hold would take the keyboard out of the field
/// mid-edit.
#[must_use]
fn hosts_setup_well(content: &GuiSettingsContent) -> bool {
    matches!(
        content,
        GuiSettingsContent::ServiceEmby { .. }
            | GuiSettingsContent::ServiceAudiobookshelf { .. }
            | GuiSettingsContent::ServiceSubsonic { .. }
            | GuiSettingsContent::ServiceSnapcast { .. }
    )
}

/// Whether `content` seeds a setup draft (change `per-source-settings-pages`,
/// design D5): only the Emby, Audiobookshelf, and Subsonic pages carry the
/// committed values a draft starts from, so no other page keeps one.
#[must_use]
fn carries_setup_draft(content: &GuiSettingsContent) -> bool {
    matches!(
        content,
        GuiSettingsContent::ServiceEmby { .. }
            | GuiSettingsContent::ServiceAudiobookshelf { .. }
            | GuiSettingsContent::ServiceSubsonic { .. }
    )
}
