//! The Subsonic page's setup well (change `add-subsonic-service`, design D9;
//! change `unify-service-setup-lifecycle`, design D9 adds the Library layout
//! pick): the form's connection fields over the window's field list, and the
//! pick that carries the Library layout under them. The page itself is
//! `settings_service_pages`'s one card, as Emby's and Audiobookshelf's are; the
//! well's contents live here so one module owns the shape one page paints.

use dioxus_native::prelude::*;
use mbv_client_core::forms::{SUBSONIC_LAYOUT_FIELD, SUBSONIC_SETUP_RULES, identity_unchanged};

use crate::bridge::frame::settings::services::GuiSettingsSetup;
use crate::window::components::settings_row::{
    SettingsRowPick, SettingsWellBlock, SettingsWellChoice, SettingsWellField, pick_entries,
};
use crate::window::settings::entries::entry_id;
use crate::window::settings::service_setup::{
    SUBSONIC_LAYOUTS, SetupCard, subsonic_layout_index, subsonic_layout_menu,
};
use crate::window::settings::state::SettingsState;

use super::{disabled_value, field_value, saved_credential_hint};

/// The Subsonic setup form's fields, over the window's field list, in
/// [`SUBSONIC_SETUP_RULES`] order (change `add-subsonic-service`, design D9).
/// The form is Emby's shape: a server URL, an account name, and a password. The
/// password field fills empty: an empty field keeps the saved credential, which
/// the field says with the saved-credential hint while it covers the connection
/// — the fact the core's check reads (change `unify-service-setup-lifecycle`,
/// design D2, D4, D6). `refused` is the field the form's refusal names, whose
/// next keystroke clears it (design D11 *Timing*). The Library layout field is
/// the pick under these fields, so it names no text input here.
pub(in crate::window::components) fn subsonic_setup_fields(
    settings: &SettingsState,
    committed: &GuiSettingsSetup,
    refused: Option<&'static str>,
) -> Vec<SettingsWellField> {
    let url_settings = settings.clone();
    let username_settings = settings.clone();
    let password_settings = settings.clone();
    let values = settings.setup_field_values(SetupCard::Subsonic);
    let server_url = field_value(&values, 0);
    let username = field_value(&values, 1);
    let password = field_value(&values, 2);
    let credential_present = committed.saved_setup.credential_present();
    let saved = credential_present
        && identity_unchanged(
            &committed.committed_server_url,
            &committed.committed_username,
            &server_url,
            &username,
        );
    vec![
        SettingsWellField::new(
            SUBSONIC_SETUP_RULES[0],
            "Server URL",
            "Subsonic server URL",
            server_url,
            Callback::new(move |value: String| {
                url_settings.edit_setup_field(
                    SetupCard::Subsonic,
                    SUBSONIC_SETUP_RULES[0].name,
                    refused,
                    value,
                );
            }),
        )
        .placeholder("https://music.example.com"),
        SettingsWellField::new(
            SUBSONIC_SETUP_RULES[1],
            "Username",
            "Subsonic username",
            username,
            Callback::new(move |value: String| {
                username_settings.edit_setup_field(
                    SetupCard::Subsonic,
                    SUBSONIC_SETUP_RULES[1].name,
                    refused,
                    value,
                );
            }),
        ),
        SettingsWellField::new(
            SUBSONIC_SETUP_RULES[2],
            "Password",
            "Subsonic password",
            password,
            Callback::new(move |typed: String| {
                password_settings.edit_setup_field(
                    SetupCard::Subsonic,
                    SUBSONIC_SETUP_RULES[2].name,
                    refused,
                    typed,
                );
            }),
        )
        .secret(true)
        .saved(saved)
        .hint(saved_credential_hint(saved))
        .reveal(
            settings.secret_shown(SetupCard::Subsonic, SUBSONIC_SETUP_RULES[2].name),
            settings.reveal_secret(SetupCard::Subsonic, SUBSONIC_SETUP_RULES[2].name),
        ),
    ]
}

/// The Subsonic form's Library layout pick (change
/// `unify-service-setup-lifecycle`, design D9; spec `subsonic-music-library`):
/// the two layouts the spec names, showing the one the form holds, with the
/// menu a press on the pick and Enter on its content entry both open. A choice
/// writes the form's field and sends nothing (design D2), so the pick changes
/// only the form until a Save carries it.
pub(in crate::window::components) fn subsonic_layout_choice(
    settings: &SettingsState,
    cursor_id: Option<&str>,
) -> SettingsWellChoice {
    let values = settings.setup_field_values(SetupCard::Subsonic);
    let chosen = subsonic_layout_index(&values);
    let open = settings
        .ui
        .read()
        .choice_menu
        .filter(|menu| menu.field == SUBSONIC_LAYOUT_FIELD)
        .map(|menu| menu.cursor);
    let id = entry_id::service_field(SetupCard::Subsonic, SUBSONIC_LAYOUT_FIELD);
    // A pick is a well control that is not a text field, so it reads its own
    // cursor fact here, as `mark_fields` does for the fields.
    let cursor = cursor_id == Some(id.as_str());
    let toggle = settings.clone();
    let choose = settings.clone();
    let inside = settings.clone();
    let value = SUBSONIC_LAYOUTS
        .get(chosen)
        .map_or_else(String::new, |(_, label)| (*label).to_owned());
    SettingsWellChoice {
        caption: SUBSONIC_LAYOUT_CAPTION.to_owned(),
        help: Some(SUBSONIC_LAYOUT_HELP.to_owned()),
        pick: SettingsRowPick {
            setting: SUBSONIC_LAYOUT_FIELD.to_owned(),
            label: SUBSONIC_LAYOUT_CAPTION.to_owned(),
            value,
            menu_label: SUBSONIC_LAYOUT_CAPTION.to_owned(),
            expanded: open.is_some(),
            cursor,
            entries: pick_entries(
                SUBSONIC_LAYOUTS
                    .iter()
                    .map(|(_, label)| (*label).to_owned())
                    .collect::<Vec<String>>(),
                Some(chosen),
                open,
            ),
            onpress: Callback::new(move |()| {
                let menu = subsonic_layout_menu(&toggle.setup_field_values(SetupCard::Subsonic));
                toggle.toggle_choice_menu(Some(menu));
            }),
            on_select: Callback::new(move |index: usize| {
                choose.choose_choice(SUBSONIC_LAYOUT_FIELD, index);
            }),
            on_inside: Callback::new(move |()| inside.hide_settings_cursor()),
            attrs: vec![
                Attribute::new("data-settings-field", SUBSONIC_LAYOUT_FIELD, None, false),
                Attribute::new("data-settings-entry", id, None, false),
            ],
        },
    }
}

/// The Library layout a disabled Subsonic page shows as a read-only value
/// (change `unify-service-setup-lifecycle`, design D9; spec
/// `subsonic-music-library` *A disabled Subsonic page shows the layout*): the
/// layout in force under the caption the pick carries, with the label the
/// pick's own row shows, in the shared disabled view's shape.
pub(in crate::window::components) fn subsonic_layout_readout(layout: &str) -> SettingsWellBlock {
    disabled_value(
        SUBSONIC_LAYOUT_CAPTION,
        layout_label(layout),
        SUBSONIC_LAYOUT_FIELD,
    )
}

/// The label [`SUBSONIC_LAYOUTS`] gives the layout value `layout`, empty for a
/// value it names none of — the answer the pick paints for the same value.
fn layout_label(layout: &str) -> &'static str {
    SUBSONIC_LAYOUTS
        .iter()
        .find(|(value, _)| *value == layout)
        .map_or("", |(_, label)| *label)
}

/// The Library layout pick's caption, as the well paints it and the menu names
/// itself.
const SUBSONIC_LAYOUT_CAPTION: &str = "Library layout";

/// The Library layout pick's help line: the two shapes in one sentence.
const SUBSONIC_LAYOUT_HELP: &str =
    "Groups browse by artist; albums only lists every album of a folder.";
