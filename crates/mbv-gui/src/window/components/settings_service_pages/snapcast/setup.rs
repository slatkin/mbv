//! The Snapcast setup form's well (the Snapcast page's visible fields, change
//! `add-snapcast-wss`): the host, whose `wss://` prefix selects TLS, the
//! port, and the TLS certificate paths, over the core's draft, with the
//! attempt's error and success. The well mounts with the section, so it takes
//! no keyboard then: its first field holds the DOM focus while the keyboard
//! was asked for it, and a click into any field asks for the keyboard with
//! the hold through the field's own focus (`mark_fields`).

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::services::GuiSettingsSnapcast;
use crate::bridge::settings::{GuiSettingsCommand, SnapcastSettingsCommand};
use crate::window::components::settings_row::{
    SettingsInk, SettingsNotice, SettingsWellBlock, SettingsWellData, SettingsWellField,
};
use crate::window::settings::service_setup::{SNAPCAST_SETUP_FIELDS, SetupCard, mark_fields};
use crate::window::settings::state::{SettingsForm, SettingsState};

/// The Snapcast setup well: the five fields in [`SNAPCAST_SETUP_FIELDS`]
/// order, then the attempt's error and success lines.
pub(super) fn snapcast_setup_well(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
    cursor_id: Option<&str>,
) -> SettingsWellData {
    let setup = &snapcast.setup;
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    // Each field sends only itself (as the preferences well sends each
    // override field), so a keystroke never carries another field's value
    // captured at a stale render — a cross-field keystroke inside one frame
    // window used to revert it (PR 1091 review, 2026-12-03).
    let mut fields: Vec<SettingsWellField> = [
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
    .collect();
    mark_fields(
        settings,
        &mut fields,
        &SNAPCAST_SETUP_FIELDS,
        SetupCard::Snapcast,
        SetupCard::Snapcast.form(),
        cursor_id,
    );
    let mut blocks: Vec<SettingsWellBlock> = vec![SettingsWellBlock::Grid(
        fields.into_iter().map(SettingsWellBlock::Field).collect(),
    )];
    if !setup.error.is_empty() {
        blocks.push(SettingsWellBlock::Notice(
            SettingsNotice::new(setup.error.clone(), SettingsInk::Destructive)
                .alert()
                .attrs(vec![Attribute::new(
                    "data-settings-setup-error",
                    "",
                    None,
                    false,
                )]),
        ));
    }
    if !setup.success.is_empty() {
        blocks.push(SettingsWellBlock::Notice(
            SettingsNotice::new(setup.success.clone(), SettingsInk::Accent).attrs(vec![
                Attribute::new("data-settings-setup-success", "", None, false),
            ]),
        ));
    }
    SettingsWellData {
        blocks,
        on_focus_in: Some(Callback::new(move |()| {
            focus_settings.focus_settings_field(SettingsForm::SnapcastSetup);
        })),
        on_focus_out: Some(Callback::new(move |()| {
            blur_settings.blur_settings_field(SettingsForm::SnapcastSetup);
        })),
        attrs: vec![Attribute::new(
            "data-settings-setup",
            "snapcast",
            None,
            false,
        )],
    }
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
