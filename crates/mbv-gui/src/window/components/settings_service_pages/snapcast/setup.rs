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
    [
        SetupField {
            label: "Snapserver Host",
            aria_label: "Snapcast host",
            placeholder: "music.local or wss://music.local",
            value: &setup.host,
            command: |host| SnapcastSettingsCommand::SetupHost { host },
        },
        SetupField {
            label: "Port",
            aria_label: "Snapcast port",
            placeholder: "1780, or 1788 with wss://",
            value: &setup.port,
            command: |port| SnapcastSettingsCommand::SetupPort { port },
        },
        SetupField {
            label: "CA certificate",
            aria_label: "Snapcast CA certificate file",
            placeholder: "System certificates",
            value: &setup.ca_file,
            command: |path| SnapcastSettingsCommand::SetupCaFile { path },
        },
        SetupField {
            label: "Client certificate",
            aria_label: "Snapcast client certificate file",
            placeholder: "None",
            value: &setup.cert_file,
            command: |path| SnapcastSettingsCommand::SetupCertFile { path },
        },
        SetupField {
            label: "Client key",
            aria_label: "Snapcast client key file",
            placeholder: "None",
            value: &setup.key_file,
            command: |path| SnapcastSettingsCommand::SetupKeyFile { path },
        },
    ]
    .into_iter()
    .zip(SNAPCAST_SETUP_FIELDS)
    .map(|(field, name)| field.paint(settings, name))
    .collect()
}

/// One field of the setup well: its caption, its accessible name, the text
/// an empty field shows, the typed value it paints, and the command its
/// keystroke sends.
struct SetupField<'a> {
    label: &'static str,
    aria_label: &'static str,
    placeholder: &'static str,
    value: &'a str,
    command: fn(String) -> SnapcastSettingsCommand,
}

impl SetupField<'_> {
    /// The field the well paints under its `data-settings-field` `name`.
    /// `mark_fields` adds the cursor, the ask, and the entry id once the well
    /// lists all of its fields.
    fn paint(self, settings: &SettingsState, name: &str) -> SettingsWellField {
        let input_settings = settings.clone();
        let command = self.command;
        SettingsWellField {
            label: self.label.to_owned(),
            aria_label: self.aria_label.to_owned(),
            placeholder: Some(self.placeholder.to_owned()),
            secret: false,
            value: self.value.to_owned(),
            input_attrs: vec![Attribute::new("data-settings-field", name, None, false)],
            on_input: Callback::new(move |value: String| {
                input_settings
                    .link
                    .settings(GuiSettingsCommand::Snapcast(command(value)));
            }),
            open: None,
            on_focus: None,
            on_mounted: None,
            cursor: false,
        }
    }
}
