//! The settings store's frame-fold methods (the port of `state.ts`'s
//! `syncSettingsFrame` and `resetSettingsUi`): one arriving frame folds
//! into the interaction state, and a UI reset drops it whole (design D1,
//! D10).

use dioxus_native::prelude::*;
use mbv_client_core::forms::FormRefusal;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::GuiSettingsFrame;

use crate::bridge::frame::settings::services::GuiSettingsSetup;
use crate::window::settings::entries::entry_id;
use crate::window::settings::service_setup::{self, SetupCard};

use super::{
    FieldAsk, SettingsForm, SettingsPane, SettingsState, SettingsUiState, current_settings_entries,
    entry_id_string,
};

impl SettingsState {
    /// Fold one arriving frame's Settings section into the interaction state
    /// (`state.ts`'s `syncSettingsFrame`): the screen's open resets
    /// everything (a reopen starts on the sidebar at the frame's section), a
    /// section change re-anchors the sidebar cursor and moves the keyboard to
    /// the content — opening a section shows it (the spec's *Narrow window*
    /// requirement) — and the frame's answer ends a sent capture. Each setup
    /// page's fields fill from the saved values when the page first shows, when
    /// the screen opens, and when the frame's saved count changes, and a
    /// committed value that arrives with no raised count backfills its empty
    /// field while the keyboard is not in the card's form (change
    /// `unify-service-setup-lifecycle`, design D4). `None` closes the screen's
    /// state whole.
    pub fn sync_settings_frame(&self, settings: Option<&GuiSettingsFrame>) {
        let mut ui = self.ui;
        let Some(settings) = settings else {
            // A closed screen resets the state whole. The write runs only when
            // the state moves: every write notifies its subscribers, even one
            // that stores an equal value, so a peek keeps an idle frame quiet.
            if *ui.peek() != SettingsUiState::initial() {
                ui.set(SettingsUiState::initial());
            }
            return;
        };
        let next = fold_frame(&ui.peek(), settings);
        if next != *ui.peek() {
            ui.set(next);
        }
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
    next = follow_pending_cursor(next, settings);
    next = close_absent_library_icons(next, settings);
    if !hosts_setup_well(&settings.content) {
        // Another page shows: no setup field holds the keyboard.
        if matches!(
            next.text_field,
            Some(
                SettingsForm::EmbySetup
                    | SettingsForm::AudiobookshelfSetup
                    | SettingsForm::SubsonicSetup
                    | SettingsForm::OpdsSetup
                    | SettingsForm::SnapcastSetup
            )
        ) {
            next.text_field = None;
        }
        if !matches!(
            settings.content,
            GuiSettingsContent::ServiceFilesystem { .. }
        ) {
            if next.text_field == Some(SettingsForm::FilesystemName) {
                next.text_field = None;
            }
            next.filesystem_name_draft = None;
        }
        next.focus_request = None;
    }
    let pages = setup_pages(&settings.content);
    if pages.is_empty() {
        // Another page shows: no setup field list rides the screen.
        next.setup_fields.clear();
        return next;
    }
    // The fill: a page that first shows and a screen that opens start from an
    // emptied list above, and a raised saved count refills a page that stays
    // shown. Nothing else fills the fields, so a failed Save, a Test, a
    // cancelled confirmation, and a Play here toggle keep the typed values —
    // except a committed value that arrives with no raised count, which
    // backfills its empty field below.
    for (card, saved, values) in pages {
        if next
            .setup_list(card)
            .is_some_and(|list| list.saved == saved)
        {
            backfill_saved_fields(&mut next, card, &values);
            continue;
        }
        next.fill_setup_fields(card, values, saved);
    }
    next
}

/// Backfill the fields that fill from the frame's committed values (design
/// D4): a committed value that arrives after the fill — Emby's connect reads
/// the account name into the record without raising the saved count — fills
/// its field while that field is empty and the keyboard is not in the card's
/// form, so a Save never refuses a name the client already knows. Only an
/// empty field is filled: a typed value is the user's, and a secret never
/// backfills because no frame carries a credential.
fn backfill_saved_fields(next: &mut SettingsUiState, card: SetupCard, values: &[String]) {
    if next.text_field == Some(card.form()) {
        return;
    }
    for (rule, value) in service_setup::card_rules(card).iter().zip(values) {
        if value.is_empty() || !service_setup::fills_from_saved(rule.name) {
            continue;
        }
        let Some(index) = service_setup::field_index(card, rule.name) else {
            continue;
        };
        if let Some(slot) = next.setup_values_mut(card).get_mut(index)
            && slot.is_empty()
        {
            slot.clone_from(value);
        }
    }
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
    let entries = current_settings_entries(&settings.content, &next);
    if let Some(index) = entries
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

/// Land the content cursor on the row an act moved, once (`output-priority`
/// design D8): the Output priority card's row changes its index when the act
/// that moved it lands, so the cursor follows the row's entry id — the device's
/// identity — and not the index the row had before the move. A row the act's
/// frame no longer lists keeps the cursor where it is.
///
/// The act's frame is the one whose ranked group differs from the group the act
/// was sent over: a frame that arrives first and still paints that group is not
/// the act's, so the follow keeps waiting for the frame that moves the row.
#[must_use]
fn follow_pending_cursor(
    mut next: SettingsUiState,
    settings: &GuiSettingsFrame,
) -> SettingsUiState {
    let Some(pending) = next.pending_cursor.clone() else {
        return next;
    };
    let Some(shown) = crate::window::settings::output_priority::card(&settings.content) else {
        return next;
    };
    if !pending.shows_act(shown) {
        return next;
    }
    next.pending_cursor = None;
    let entries = current_settings_entries(&settings.content, &next);
    if let Some(index) = entries
        .iter()
        .position(|entry| entry_id_string(entry) == pending.id)
    {
        next.content_cursor = index;
    }
    next
}

/// Close the open icon list the frame no longer lists (`add-miniview-navigation-rail`
/// design D6): the Library section's *Hidden libraries* card can take a library
/// away under its open list, and the key would otherwise paint the list open
/// again — with no press — when the library returns, on the cursor of a row the
/// card does not show. A frame of another section lists no library either, so
/// its key is dropped too.
#[must_use]
fn close_absent_library_icons(
    mut next: SettingsUiState,
    settings: &GuiSettingsFrame,
) -> SettingsUiState {
    let open = next.open_library_icons.as_deref();
    let listed = match &settings.content {
        GuiSettingsContent::Library { icons, .. } => {
            icons.iter().any(|icon| Some(icon.library.as_str()) == open)
        }
        _ => false,
    };
    if !listed {
        next.open_library_icons = None;
    }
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
        GuiSettingsContent::ServiceOpds { setup, .. } => setup
            .refusal
            .as_ref()
            .map(|refusal| (SetupCard::Opds, refusal)),
        _ => None,
    }
}

/// Whether `content` paints a setup well, whose text field the keyboard can
/// hold (change `per-source-settings-pages`, design D5): the Emby,
/// Audiobookshelf, and Subsonic setup forms and the Snapcast card's one well,
/// whose form carries the Snapclient fields too. A page keeps the hold across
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
            | GuiSettingsContent::ServiceOpds { .. }
            | GuiSettingsContent::ServiceSnapcast { .. }
    )
}

/// The setup pages the frame shows, each with the count its fields refill on and
/// the values they fill with (change `unify-service-setup-lifecycle`, design
/// D4): the Emby, Audiobookshelf, Subsonic, and Snapcast cards, which are the
/// pages that carry a window-held list.
#[must_use]
fn setup_pages(content: &GuiSettingsContent) -> Vec<(SetupCard, u64, Vec<String>)> {
    match content {
        GuiSettingsContent::ServiceEmby { setup, .. } => {
            vec![connection_page(SetupCard::Emby, setup)]
        }
        GuiSettingsContent::ServiceAudiobookshelf { setup, .. } => {
            vec![connection_page(SetupCard::Audiobookshelf, setup)]
        }
        GuiSettingsContent::ServiceSubsonic { setup, .. } => {
            vec![connection_page(SetupCard::Subsonic, setup)]
        }
        GuiSettingsContent::ServiceOpds { setup, .. } => {
            vec![connection_page(SetupCard::Opds, setup)]
        }
        GuiSettingsContent::ServiceSnapcast { snapcast } => vec![(
            SetupCard::Snapcast,
            snapcast.saved,
            service_setup::snapcast_values(snapcast),
        )],
        _ => Vec::new(),
    }
}

/// One connection page's setup card, its saved count, and the values its
/// fields fill with (change `unify-service-setup-lifecycle`, design D4).
#[must_use]
fn connection_page(card: SetupCard, setup: &GuiSettingsSetup) -> (SetupCard, u64, Vec<String>) {
    (card, setup.saved, service_setup::filled_values(card, setup))
}
