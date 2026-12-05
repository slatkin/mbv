//! The Snapcast setup form's fields (the Snapcast page's visible fields, change
//! `add-snapcast-wss`): the host, whose `wss://` prefix selects TLS, the port,
//! and the TLS certificate paths, over the core's draft. The shared setup well
//! (`settings_service_pages::setup_well`) paints them with the attempt's error
//! and success lines and the focus facts the keyboard hold reads.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::services::GuiSettingsSnapcast;
use crate::bridge::settings::{GuiSettingsCommand, SnapcastSettingsCommand};
use crate::window::components::settings_row::SettingsWellField;
use crate::window::settings::service_setup::SNAPCAST_SETUP_FIELDS;
use crate::window::settings::state::SettingsState;

/// The Snapcast setup form's fields, in [`SNAPCAST_SETUP_FIELDS`] order. Each
/// field sends only itself (as the preferences well sends each override
/// field), so a keystroke never carries another field's value captured at a
/// stale render — a cross-field keystroke inside one frame window used to
/// revert it (PR 1091 review, 2026-12-03).
pub(super) fn snapcast_setup_fields(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
) -> Vec<SettingsWellField> {
    let setup = &snapcast.setup;
    let host_settings = settings.clone();
    let port_settings = settings.clone();
    let ca_settings = settings.clone();
    let cert_settings = settings.clone();
    let key_settings = settings.clone();
    vec![
        SettingsWellField::new(
            "Snapserver Host",
            "Snapcast host",
            SNAPCAST_SETUP_FIELDS[0],
            setup.host.as_str(),
            Callback::new(move |host: String| {
                send(&host_settings, SnapcastSettingsCommand::SetupHost { host });
            }),
        )
        .placeholder("music.local or wss://music.local"),
        SettingsWellField::new(
            "Port",
            "Snapcast port",
            SNAPCAST_SETUP_FIELDS[1],
            setup.port.as_str(),
            Callback::new(move |port: String| {
                send(&port_settings, SnapcastSettingsCommand::SetupPort { port });
            }),
        )
        .placeholder("1780, or 1788 with wss://"),
        SettingsWellField::new(
            "CA certificate",
            "Snapcast CA certificate file",
            SNAPCAST_SETUP_FIELDS[2],
            setup.ca_file.as_str(),
            Callback::new(move |path: String| {
                send(&ca_settings, SnapcastSettingsCommand::SetupCaFile { path });
            }),
        )
        .placeholder("System certificates"),
        SettingsWellField::new(
            "Client certificate",
            "Snapcast client certificate file",
            SNAPCAST_SETUP_FIELDS[3],
            setup.cert_file.as_str(),
            Callback::new(move |path: String| {
                send(
                    &cert_settings,
                    SnapcastSettingsCommand::SetupCertFile { path },
                );
            }),
        )
        .placeholder("None"),
        SettingsWellField::new(
            "Client key",
            "Snapcast client key file",
            SNAPCAST_SETUP_FIELDS[4],
            setup.key_file.as_str(),
            Callback::new(move |path: String| {
                send(
                    &key_settings,
                    SnapcastSettingsCommand::SetupKeyFile { path },
                );
            }),
        )
        .placeholder("None"),
    ]
}

/// Send one Snapcast setup command through the card's link: the one path every
/// field's keystroke takes.
fn send(settings: &SettingsState, command: SnapcastSettingsCommand) {
    settings
        .link
        .settings(GuiSettingsCommand::Snapcast(command));
}
