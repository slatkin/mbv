//! The Snapcast Service's card in the Services section (spec
//! `gui-settings-screen`, `add-snapcast-service`): its state, its Snapclient
//! fields, its always-visible setup form, and the form's four footer actions.
//! The card is SETTINGS ROW data built here, while the parent owns the pane
//! and the other three Services.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::services::GuiSettingsSnapcast;
use crate::bridge::settings::GuiSettingsCommand;
use crate::window::components::control::button::ButtonKind;
use crate::window::components::settings_row::{
    SettingsActionData, SettingsCardBlock, SettingsCardData, SettingsCardTrail, SettingsInk,
    SettingsNotice, SettingsWellBlock, SettingsWellData, SettingsWellField,
};
use crate::window::service_mark::ServiceMark;
use crate::window::settings::focus::focus_on_mount;
use crate::window::settings::state::{SettingsForm, SettingsState};

use super::{button_attrs, service_state};

/// The Snapcast Service's card (spec `gui-settings-screen`,
/// `add-snapcast-service`), painted after the other Services: its state badge,
/// and — while it is configured — the Snapclient host and port fields, whose
/// empty fields name the values they default to, and its always-visible setup
/// fields, which carry the saved setup (the Sources pane's visible fields, so
/// no entry button opens a form). Its footer carries the form's four actions.
pub(super) fn snapcast_card(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
) -> SettingsCardData {
    let mut body = Vec::new();
    if snapcast.configured() {
        body.push(SettingsCardBlock::Well(snapcast_preferences_well(
            settings, snapcast,
        )));
    }
    body.push(SettingsCardBlock::Well(snapcast_setup_well(
        settings, snapcast,
    )));
    body.push(SettingsCardBlock::Footer(snapcast_form_actions(
        settings, snapcast,
    )));
    SettingsCardData {
        title: Some("Snapcast".to_owned()),
        label: Some("Snapcast".to_owned()),
        mark: Some(ServiceMark::Snapcast),
        trail: Some(SettingsCardTrail::State(service_state(&snapcast.state))),
        body,
        attrs: vec![Attribute::new(
            "data-settings-service",
            "snapcast",
            None,
            false,
        )],
        ..SettingsCardData::default()
    }
}

/// Whether the Snapcast form's fields differ from the committed setup (the
/// Sources pane's dirty rule): the draft host or port differs from the saved
/// one, where no saved setup commits empty values.
fn snapcast_dirty(snapcast: &GuiSettingsSnapcast) -> bool {
    let setup = &snapcast.setup;
    setup.host != snapcast.host.clone().unwrap_or_default()
        || setup.port
            != snapcast
                .port
                .map_or_else(String::new, |port| port.to_string())
}

/// The Snapclient host and port fields' well (spec `gui-settings-screen`): each
/// field shows its saved value, and its empty state names the value it
/// defaults to — the Snapcast host, and the streaming port 1704. A keystroke
/// saves its field and sends it to the local Owner process at once.
fn snapcast_preferences_well(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
) -> SettingsWellData {
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    let host_settings = settings.clone();
    let port_settings = settings.clone();
    let host_default = snapcast
        .host
        .clone()
        .unwrap_or_else(|| "Snapcast host".to_owned());
    let fields = vec![
        SettingsWellField {
            label: "Snapclient host".to_owned(),
            aria_label: "Snapclient host".to_owned(),
            placeholder: Some(format!("{host_default} (default)")),
            secret: false,
            value: snapcast.snapclient_host.clone().unwrap_or_default(),
            input_attrs: vec![Attribute::new(
                "data-settings-field",
                "snapclientHost",
                None,
                false,
            )],
            on_input: Callback::new(move |host: String| {
                host_settings
                    .link
                    .settings(GuiSettingsCommand::SnapcastSnapclientHost { host });
            }),
            on_mounted: None,
        },
        SettingsWellField {
            label: "Snapclient port".to_owned(),
            aria_label: "Snapclient port".to_owned(),
            placeholder: Some("1704 (default)".to_owned()),
            secret: false,
            value: snapcast
                .snapclient_port
                .map(|port| port.to_string())
                .unwrap_or_default(),
            input_attrs: vec![Attribute::new(
                "data-settings-field",
                "snapclientPort",
                None,
                false,
            )],
            on_input: Callback::new(move |port: String| {
                port_settings
                    .link
                    .settings(GuiSettingsCommand::SnapcastSnapclientPort {
                        port: snapcast_port(&port),
                    });
            }),
            on_mounted: None,
        },
    ];
    SettingsWellData {
        blocks: vec![SettingsWellBlock::Grid(
            fields.into_iter().map(SettingsWellBlock::Field).collect(),
        )],
        on_focus_in: Some(Callback::new(move |()| {
            focus_settings.focus_settings_field(SettingsForm::SnapcastPreferences);
        })),
        on_focus_out: Some(Callback::new(move |()| {
            blur_settings.blur_settings_field(SettingsForm::SnapcastPreferences);
        })),
        attrs: vec![Attribute::new(
            "data-settings-snapcast-preferences",
            "",
            None,
            false,
        )],
    }
}

/// A typed Snapclient port: the number it names, and `None` for an empty or
/// unparsable field, which clears the override so the default 1704 applies.
fn snapcast_port(text: &str) -> Option<u16> {
    text.trim().parse().ok()
}

/// The Snapcast setup form's well (the Sources pane's visible fields): the
/// host and the port over the core's draft, and the attempt's error and
/// success. The first field mounts focused and arms the keyboard hold.
fn snapcast_setup_well(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
) -> SettingsWellData {
    let setup = &snapcast.setup;
    let host_settings = settings.clone();
    let port_settings = settings.clone();
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    let arm_settings = settings.clone();
    let mut fields = vec![
        SettingsWellField {
            label: "Host".to_owned(),
            aria_label: "Snapcast host".to_owned(),
            placeholder: Some("music.local".to_owned()),
            secret: false,
            value: setup.host.clone(),
            input_attrs: vec![Attribute::new(
                "data-settings-field",
                "snapcastHost",
                None,
                false,
            )],
            // Each field sends only itself (as the preferences well above
            // sends each override field), so a keystroke never carries the
            // other field's value captured at a stale render — a cross-field
            // keystroke inside one frame window used to revert it (PR 1091
            // review, 2026-12-03).
            on_input: Callback::new(move |host: String| {
                host_settings
                    .link
                    .settings(GuiSettingsCommand::SnapcastSetupHost { host });
            }),
            on_mounted: None,
        },
        SettingsWellField {
            label: "Port".to_owned(),
            aria_label: "Snapcast port".to_owned(),
            placeholder: Some("1780 (default)".to_owned()),
            secret: false,
            value: setup.port.clone(),
            input_attrs: vec![Attribute::new(
                "data-settings-field",
                "snapcastPort",
                None,
                false,
            )],
            on_input: Callback::new(move |port: String| {
                port_settings
                    .link
                    .settings(GuiSettingsCommand::SnapcastSetupPort { port });
            }),
            on_mounted: None,
        },
    ];
    let first_mounted = Callback::new(move |event: Event<MountedData>| {
        focus_on_mount(event, &arm_settings, SettingsForm::SnapcastSetup);
    });
    if let Some(first) = fields.first_mut() {
        first.on_mounted = Some(first_mounted);
    }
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

/// The setup form's four actions (the Sources pane's footer): Save submits the
/// form, Cancel reverts it to the committed setup, Test checks the typed host
/// and port against the Snapserver without saving them, and Clear removes the
/// saved setup after its confirmation and empties the form. Save and Cancel
/// grey out while the form matches the committed setup; Test and Clear grey
/// out while no setup is saved. Save keeps its progress label and disabled
/// state while the validation runs.
fn snapcast_form_actions(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
) -> Vec<SettingsActionData> {
    let setup = &snapcast.setup;
    let dirty = snapcast_dirty(snapcast);
    let configured = snapcast.configured();
    let busy = setup.busy;
    let save_settings = settings.clone();
    let cancel_settings = settings.clone();
    let test_settings = settings.clone();
    let clear_settings = settings.clone();
    let save_kind = ButtonKind::Primary;
    let test_kind = ButtonKind::Secondary;
    let clear_kind = ButtonKind::Destructive;
    vec![
        SettingsActionData::new(
            if busy { "Checking…" } else { "Save" },
            save_kind,
            Callback::new(move |()| {
                // The core's submit returns early while the validation runs.
                save_settings
                    .link
                    .settings(GuiSettingsCommand::SnapcastSubmit);
            }),
        )
        .disabled(busy || !dirty)
        .attrs(button_attrs(save_kind)),
        SettingsActionData::word(
            "Cancel",
            Callback::new(move |()| {
                cancel_settings
                    .link
                    .settings(GuiSettingsCommand::SnapcastCancelSetup);
            }),
        )
        .disabled(!dirty)
        .attrs(button_attrs(ButtonKind::Secondary)),
        SettingsActionData::new(
            "Test",
            test_kind,
            Callback::new({
                let host = setup.host.clone();
                let port = setup.port.clone();
                move |()| {
                    test_settings
                        .link
                        .settings(GuiSettingsCommand::SnapcastTest {
                            host: host.clone(),
                            port: port.clone(),
                        });
                }
            }),
        )
        .disabled(!configured)
        .attrs(button_attrs(test_kind)),
        SettingsActionData::new(
            "Clear",
            clear_kind,
            Callback::new(move |()| {
                // The form's draft empties through the fill command, and the
                // removal raises its confirmation, whose answer removes the
                // committed record. A cancelled confirmation leaves the empty
                // form, which Cancel can revert.
                clear_settings
                    .link
                    .settings(GuiSettingsCommand::SnapcastSetupForm {
                        host: String::new(),
                        port: String::new(),
                    });
                clear_settings
                    .link
                    .settings(GuiSettingsCommand::SnapcastRemove);
            }),
        )
        .disabled(!configured)
        .attrs(button_attrs(clear_kind)),
    ]
}
