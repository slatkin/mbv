//! The pick builder a setup well's choice rows share (change
//! `unify-service-setup-lifecycle`, design D2): the Snapcast player and mixer
//! picks and the Emby and Subsonic Library layout picks build their rows here,
//! so one shape paints every pick and one menu path opens and writes it.

use dioxus_native::prelude::*;

use crate::window::components::settings_row::{
    SettingsRowPick, SettingsWellBlock, SettingsWellChoice, pick_entries,
};
use crate::window::settings::entries::entry_id;
use crate::window::settings::service_setup::{
    LAYOUTS, SetupCard, layout_field, layout_index, pick_menu,
};
use crate::window::settings::state::SettingsState;

use super::disabled_value;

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

/// One setup form's Library layout pick (change
/// `unify-service-setup-lifecycle`, design D9; spec
/// `subsonic-music-library`): the two layouts the Emby and Subsonic forms
/// offer, showing the one the form holds, with the menu a press on the pick and
/// Enter on its content entry both open. A choice writes the form's field and
/// sends nothing (design D2), so the pick changes only the form until a Save
/// carries it. A card whose form carries no pick names none.
pub(in crate::window::components) fn layout_pick(
    settings: &SettingsState,
    card: SetupCard,
    cursor_id: Option<&str>,
) -> Option<SettingsWellChoice> {
    let field = layout_field(card)?;
    let values = settings.setup_field_values(card);
    Some(setup_pick_choice(
        settings,
        card,
        SetupPick {
            field,
            caption: LAYOUT_CAPTION,
            help: Some(layout_help(card)),
            labels: LAYOUTS
                .iter()
                .map(|(_, label)| (*label).to_owned())
                .collect(),
            chosen: layout_index(card, &values),
        },
        cursor_id,
    ))
}

/// The Library layout a disabled page shows as a read-only value (change
/// `unify-service-setup-lifecycle`, design D9; spec `subsonic-music-library` *A
/// disabled Subsonic page shows the layout*): the layout in force under the
/// caption the pick carries, with the label the pick's own row shows, in the
/// shared disabled view's shape.
pub(in crate::window::components) fn layout_readout(
    field: &str,
    layout: &str,
) -> SettingsWellBlock {
    disabled_value(LAYOUT_CAPTION, layout_label(layout), field)
}

/// The label [`LAYOUTS`] gives the layout value `layout`, empty for a value it
/// names none of — the answer the pick paints for the same value.
fn layout_label(layout: &str) -> &'static str {
    LAYOUTS
        .iter()
        .find(|(value, _)| *value == layout)
        .map_or("", |(_, label)| *label)
}

/// The Library layout pick's caption, as the well paints it and the menu names
/// itself.
const LAYOUT_CAPTION: &str = "Library layout";

/// The help line under the Library layout pick: the two shapes in one sentence,
/// in the words each Service's rows take. Only a card whose form carries a pick
/// asks for it.
fn layout_help(card: SetupCard) -> &'static str {
    match card {
        SetupCard::Emby => {
            "Groups shows the library's own children as groups; albums only lists every album."
        }
        // The cards whose forms carry no pick read this line nowhere.
        SetupCard::Subsonic | SetupCard::Audiobookshelf | SetupCard::Opds | SetupCard::Snapcast => {
            "Groups shows each top-level folder as a group; albums only shows each as an album."
        }
    }
}
