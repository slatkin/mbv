//! The OPDS page's setup well (change `add-opds-ebook-reader`, design D3): the
//! form's connection fields over the window's field list. The page itself is
//! `settings_service_pages`'s one card, as Emby's, Audiobookshelf's, and
//! Subsonic's are; the well's contents live here so one module owns the shape
//! one page paints.
//!
//! The catalog has no Library layout — its browse shape is the server's — so
//! the form paints no pick. Its password field fills empty and never fills from
//! a frame: an empty field keeps the saved credential, and the typed value
//! rides the Save or Test and stays in the window's own list.

use dioxus_native::prelude::*;
use mbv_client_core::forms::{OPDS_SETUP_RULES, identity_unchanged};

use crate::bridge::frame::settings::services::GuiSettingsSetup;
use crate::window::components::settings_row::SettingsWellField;
use crate::window::settings::service_setup::SetupCard;
use crate::window::settings::state::SettingsState;

use super::field_value;

/// The OPDS setup form's fields, over the window's field list, in
/// [`OPDS_SETUP_RULES`] order (change `add-opds-ebook-reader`, design D3): the
/// server URL, the username, and the password. The password field fills empty:
/// an empty field keeps the saved credential, which the field paints as its mask
/// while the fields still name the committed connection — the fact the core's
/// check reads (change `unify-service-setup-lifecycle`, design D2, D4, D6).
/// `refused` is the field the form's refusal names, whose next keystroke clears
/// it (design D11 *Timing*).
pub(in crate::window::components) fn opds_setup_fields(
    settings: &SettingsState,
    committed: &GuiSettingsSetup,
    refused: Option<&'static str>,
) -> Vec<SettingsWellField> {
    let url_settings = settings.clone();
    let username_settings = settings.clone();
    let password_settings = settings.clone();
    let values = settings.setup_field_values(SetupCard::Opds);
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
            OPDS_SETUP_RULES[0],
            "Server URL",
            "OPDS server URL",
            server_url,
            Callback::new(move |value: String| {
                url_settings.edit_setup_field(
                    SetupCard::Opds,
                    OPDS_SETUP_RULES[0].name,
                    refused,
                    value,
                );
            }),
        )
        .placeholder("https://catalog.example.com/opds"),
        SettingsWellField::new(
            OPDS_SETUP_RULES[1],
            "Username",
            "OPDS username",
            username,
            Callback::new(move |value: String| {
                username_settings.edit_setup_field(
                    SetupCard::Opds,
                    OPDS_SETUP_RULES[1].name,
                    refused,
                    value,
                );
            }),
        ),
        SettingsWellField::new(
            OPDS_SETUP_RULES[2],
            "Password",
            "OPDS password",
            password,
            Callback::new(move |typed: String| {
                password_settings.edit_setup_field(
                    SetupCard::Opds,
                    OPDS_SETUP_RULES[2].name,
                    refused,
                    typed,
                );
            }),
        )
        .secret(true)
        .saved(saved)
        .reveal(
            settings.secret_shown(SetupCard::Opds, OPDS_SETUP_RULES[2].name),
            settings.reveal_secret(SetupCard::Opds, OPDS_SETUP_RULES[2].name),
        ),
    ]
}
