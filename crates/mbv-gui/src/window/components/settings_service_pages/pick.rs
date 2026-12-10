//! The pick builder a setup well's choice rows share (change
//! `unify-service-setup-lifecycle`, design D2): the Snapcast player and mixer
//! picks and the Subsonic Library layout pick build their rows here, so one
//! shape paints every pick and one menu path opens and writes it.

use dioxus_native::prelude::*;

use crate::window::components::settings_row::{SettingsRowPick, SettingsWellChoice, pick_entries};
use crate::window::settings::entries::entry_id;
use crate::window::settings::service_setup::{SetupCard, pick_menu};
use crate::window::settings::state::SettingsState;

/// One pick of a setup form: its field name, its caption and help line, the
/// menu's entry labels in menu order, and the row the form's field shows.
pub(super) struct SetupPick {
    pub(super) field: &'static str,
    pub(super) caption: &'static str,
    pub(super) help: Option<&'static str>,
    pub(super) labels: Vec<String>,
    pub(super) chosen: usize,
}

/// One pick of a setup form (spec `snapcast-snapclient` and
/// `subsonic-music-library`): the shown choice's painted label, and the menu's
/// entries — the shown one marked as the chosen one and the entry the open
/// menu's cursor rests on marked as the cursor. A menu row's press runs
/// [`SettingsState::choose_choice`], which writes that row's value into the
/// form's field and sends nothing (change `unify-service-setup-lifecycle`,
/// design D2). A press on the pick and the content cursor's Enter on its entry
/// open the same menu, and the open menu's keys ride the screen router.
pub(super) fn setup_pick_choice(
    settings: &SettingsState,
    card: SetupCard,
    pick: SetupPick,
    cursor_id: Option<&str>,
) -> SettingsWellChoice {
    let SetupPick {
        field,
        caption,
        help,
        labels,
        chosen,
    } = pick;
    let open = settings
        .ui
        .read()
        .choice_menu
        .filter(|menu| menu.field == field)
        .map(|menu| menu.cursor);
    let id = entry_id::service_field(card, field);
    // A pick is a well control that is not a text field, so it reads its own
    // cursor fact here, as `mark_fields` does for the fields.
    let cursor = cursor_id == Some(id.as_str());
    let toggle = settings.clone();
    let choose = settings.clone();
    let inside = settings.clone();
    let value = labels.get(chosen).cloned().unwrap_or_default();
    let entries = pick_entries(labels, Some(chosen), open);
    SettingsWellChoice {
        caption: caption.to_owned(),
        help: help.map(str::to_owned),
        pick: SettingsRowPick {
            setting: field.to_owned(),
            label: caption.to_owned(),
            value,
            menu_label: caption.to_owned(),
            expanded: open.is_some(),
            cursor,
            entries,
            onpress: Callback::new(move |()| {
                // The menu reads the form as it stands at the press, so it opens
                // over the value the field holds now.
                let menu = pick_menu(field, &toggle.setup_field_values(card));
                toggle.toggle_choice_menu(menu);
            }),
            on_select: Callback::new(move |index: usize| {
                choose.choose_choice(field, index);
            }),
            on_inside: Callback::new(move |()| inside.hide_settings_cursor()),
            attrs: vec![
                Attribute::new("data-settings-field", field, None, false),
                // A pick is a control that is not a text field, so it marks its
                // own content-cursor stop (change `snapclient-local-options`).
                Attribute::new("data-settings-entry", id, None, false),
            ],
        },
    }
}
