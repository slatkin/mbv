//! The Snapcast setup form's fields (the Snapcast page's visible fields, change
//! `add-snapcast-wss`): the host, whose `wss://` prefix selects TLS, the port,
//! and the TLS certificate paths, over the window's field list (change
//! `unify-service-setup-lifecycle`, design D2). The shared setup well
//! (`settings_service_pages::setup_well`) paints them with the attempt's
//! progress line and the focus facts the keyboard hold reads.

use dioxus_native::prelude::*;
use mbv_client_core::forms::SNAPCAST_SETUP_RULES;

use crate::bridge::frame::settings::services::GuiSettingsSnapcast;
use crate::window::components::settings_row::SettingsWellField;
use crate::window::settings::service_setup::SetupCard;
use crate::window::settings::state::SettingsState;

/// The Snapcast setup form's fields, over the window's field list, in
/// [`SNAPCAST_SETUP_RULES`] order. Each field writes its own value through
/// [`SettingsState::edit_setup_field`], and `refused` is the field the form's
/// refusal names, whose next keystroke clears it (design D11 *Timing*).
pub(super) fn snapcast_setup_fields(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
) -> Vec<SettingsWellField> {
    let refused = snapcast.setup.refusal.as_ref().map(|refusal| refusal.field);
    let values = settings.setup_field_values(SetupCard::Snapcast);
    let value = |index: usize| values.get(index).cloned().unwrap_or_default();
    let host_settings = settings.clone();
    let port_settings = settings.clone();
    let ca_settings = settings.clone();
    let cert_settings = settings.clone();
    let key_settings = settings.clone();
    vec![
        SettingsWellField::new(
            SNAPCAST_SETUP_RULES[0],
            "Snapserver Host",
            "Snapcast host",
            value(0),
            Callback::new(move |host: String| {
                host_settings.edit_setup_field(
                    SetupCard::Snapcast,
                    SNAPCAST_SETUP_RULES[0].name,
                    refused,
                    host,
                );
            }),
        )
        .placeholder("music.local or wss://music.local"),
        SettingsWellField::new(
            SNAPCAST_SETUP_RULES[1],
            "Port",
            "Snapcast port",
            value(1),
            Callback::new(move |port: String| {
                port_settings.edit_setup_field(
                    SetupCard::Snapcast,
                    SNAPCAST_SETUP_RULES[1].name,
                    refused,
                    port,
                );
            }),
        )
        .placeholder("1780, or 1788 with wss://"),
        SettingsWellField::new(
            SNAPCAST_SETUP_RULES[2],
            "CA certificate",
            "Snapcast CA certificate file",
            value(2),
            Callback::new(move |path: String| {
                ca_settings.edit_setup_field(
                    SetupCard::Snapcast,
                    SNAPCAST_SETUP_RULES[2].name,
                    refused,
                    path,
                );
            }),
        )
        .placeholder("System certificates"),
        SettingsWellField::new(
            SNAPCAST_SETUP_RULES[3],
            "Client certificate",
            "Snapcast client certificate file",
            value(3),
            Callback::new(move |path: String| {
                cert_settings.edit_setup_field(
                    SetupCard::Snapcast,
                    SNAPCAST_SETUP_RULES[3].name,
                    refused,
                    path,
                );
            }),
        )
        .placeholder("None"),
        SettingsWellField::new(
            SNAPCAST_SETUP_RULES[4],
            "Client key",
            "Snapcast client key file",
            value(4),
            Callback::new(move |path: String| {
                key_settings.edit_setup_field(
                    SetupCard::Snapcast,
                    SNAPCAST_SETUP_RULES[4].name,
                    refused,
                    path,
                );
            }),
        )
        .placeholder("None"),
    ]
}
