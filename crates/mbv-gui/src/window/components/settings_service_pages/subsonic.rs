//! The Subsonic page's setup well (change `add-subsonic-service`, design D9;
//! change `unify-service-setup-lifecycle`, design D9 adds the Library layout
//! pick): the form's connection fields over the window's field list. The pick
//! that carries the Library layout under them is the shared
//! [`super::pick::layout_pick`], as Emby's is. The page itself is
//! `settings_service_pages`'s one card, as Emby's and Audiobookshelf's are; the
//! well's contents live here so one module owns the shape one page paints.

use dioxus_native::prelude::*;
use mbv_client_core::forms::{SUBSONIC_SETUP_RULES, identity_unchanged};

use crate::bridge::frame::settings::services::GuiSettingsSetup;
use crate::window::components::settings_row::SettingsWellField;
use crate::window::settings::service_setup::SetupCard;
use crate::window::settings::state::SettingsState;

use super::field_value;

/// The Subsonic setup form's fields, over the window's field list, in
/// [`SUBSONIC_SETUP_RULES`] order (change `add-subsonic-service`, design D9).
/// The form is Emby's shape: a server URL, an account name, and a password. The
/// password field fills empty: an empty field keeps the saved credential, which
/// the field paints as its mask while it covers the connection — the fact the
/// core's check reads (change `unify-service-setup-lifecycle`, design D2, D4,
/// D6). `refused` is the field the form's refusal names, whose next keystroke
/// clears it (design D11 *Timing*). The Library layout field is the pick under
/// these fields, so it names no text input here.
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
        .reveal(
            settings.secret_shown(SetupCard::Subsonic, SUBSONIC_SETUP_RULES[2].name),
            settings.reveal_secret(SetupCard::Subsonic, SUBSONIC_SETUP_RULES[2].name),
        ),
    ]
}
