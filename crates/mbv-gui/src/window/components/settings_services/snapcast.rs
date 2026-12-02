//! The Snapcast Service's card in the Services section (spec
//! `gui-settings-screen`, `add-snapcast-service`): its state, its saved server,
//! its Snapclient fields, its setup form, and its footer actions. The card is
//! SETTINGS ROW data built here, while the parent owns the pane and the other
//! three Services.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::services::{GuiSettingsSnapcast, GuiSnapcastAction};
use crate::bridge::settings::GuiSettingsCommand;
use crate::window::components::control::button::ButtonKind;
use crate::window::components::settings_row::{
    SettingsActionData, SettingsCardBlock, SettingsCardData, SettingsCardTrail, SettingsWellBlock,
    SettingsWellData, SettingsWellField, SettingsWellValue,
};
use crate::window::service_mark::ServiceMark;
use crate::window::settings::entries::entry_id;
use crate::window::settings::state::{SettingsForm, SettingsState};

use super::{service_state, setup_form};

/// The Snapcast Service's card (spec `gui-settings-screen`,
/// `add-snapcast-service`), painted after the three closed-entry Services: its
/// state badge, and — while it is configured and its setup form is closed — the
/// saved server as the mockup's read-only Host and Port pair, and the
/// Snapclient host and port fields, whose empty fields name the values they
/// default to. Its setup form paints while it is open, and the card paints ONLY
/// the form then: the saved server and the preferences would otherwise paint
/// beside the form that is still editing them (user requirement 2026-12-02).
/// Its actions are Set up while Not configured, Replace and Remove while
/// configured.
pub(super) fn snapcast_card(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
) -> SettingsCardData {
    let mut body = Vec::new();
    if snapcast.configured() && snapcast.setup.is_none() {
        body.push(SettingsCardBlock::Well(snapcast_server_well(snapcast)));
        body.push(SettingsCardBlock::Well(snapcast_preferences_well(
            settings, snapcast,
        )));
    }
    if let Some(well) = snapcast_setup_well(settings, snapcast) {
        body.push(SettingsCardBlock::Well(well));
    }
    body.push(SettingsCardBlock::Footer(snapcast_actions(
        snapcast, onpress, cursor_id,
    )));
    SettingsCardData {
        title: Some("Snapcast".to_owned()),
        label: Some("Snapcast".to_owned()),
        mark: Some(ServiceMark::Snapcast),
        trail: Some(SettingsCardTrail::State(service_state(
            snapcast.state.clone(),
        ))),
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

/// The saved Snapserver, as the mockup's read-only Host and Port pair. Replace
/// stays the way to change it: neither value is editable here.
fn snapcast_server_well(snapcast: &GuiSettingsSnapcast) -> SettingsWellData {
    let host =
        SettingsWellValue::new("Host", snapcast.host.clone().unwrap_or_default()).attrs(vec![
            Attribute::new("data-settings-snapcast-server-host", "", None, false),
        ]);
    let port = SettingsWellValue::new(
        "Port",
        snapcast
            .port
            .map(|port| port.to_string())
            .unwrap_or_default(),
    )
    .mono(true)
    .attrs(vec![Attribute::new(
        "data-settings-snapcast-server-port",
        "",
        None,
        false,
    )]);
    SettingsWellData {
        blocks: vec![SettingsWellBlock::Grid(vec![
            SettingsWellBlock::Value(host),
            SettingsWellBlock::Value(port),
        ])],
        attrs: vec![Attribute::new(
            "data-settings-snapcast-server",
            "",
            None,
            false,
        )],
        ..SettingsWellData::default()
    }
}

/// The play-here and Snapclient fields' well (spec `gui-settings-screen`): each
/// field shows its saved value, and its empty state names the value it defaults
/// to — the Snapcast host, and the streaming port 1704. A keystroke saves its
/// field and sends it to the local Owner process at once.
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

/// The Snapcast setup form's well while it is open (spec
/// `gui-settings-screen`): the host and the port over the core's draft, the
/// validation's error, and the form's own Cancel and submit — its label the
/// validation's progress while it runs.
fn snapcast_setup_well(
    settings: &SettingsState,
    snapcast: &GuiSettingsSnapcast,
) -> Option<SettingsWellData> {
    let setup = snapcast.setup.as_ref()?;
    let host_settings = settings.clone();
    let port_settings = settings.clone();
    let host_form = setup.clone();
    let port_form = setup.clone();
    let fields = vec![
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
            on_input: Callback::new(move |host: String| {
                host_settings
                    .link
                    .settings(GuiSettingsCommand::SnapcastSetupForm {
                        host,
                        port: host_form.port.clone(),
                    });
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
                    .settings(GuiSettingsCommand::SnapcastSetupForm {
                        host: port_form.host.clone(),
                        port,
                    });
            }),
            on_mounted: None,
        },
    ];
    Some(setup_form(
        settings,
        SettingsForm::SnapcastSetup,
        "snapcast",
        setup.error.clone(),
        fields,
        snapcast_form_actions(settings, setup.busy),
    ))
}

/// The Snapcast setup form's actions: a ghost Cancel and the primary submit,
/// its label the validation's progress while it runs, and disabled with it.
fn snapcast_form_actions(settings: &SettingsState, busy: bool) -> Vec<SettingsActionData> {
    let cancel_settings = settings.clone();
    let submit_settings = settings.clone();
    vec![
        SettingsActionData::word(
            "Cancel",
            Callback::new(move |()| {
                cancel_settings
                    .link
                    .settings(GuiSettingsCommand::SnapcastCancelSetup);
            }),
        ),
        SettingsActionData::new(
            if busy { "Checking…" } else { "Set up" },
            ButtonKind::Primary,
            Callback::new(move |()| {
                submit_settings
                    .link
                    .settings(GuiSettingsCommand::SnapcastSubmit);
            }),
        )
        .disabled(busy),
    ]
}

/// The Snapcast card's actions (spec `gui-settings-screen`): Remove and
/// Replace while it is configured, and Set up while it is Not configured.
fn snapcast_actions(
    snapcast: &GuiSettingsSnapcast,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
) -> Vec<SettingsActionData> {
    if snapcast.configured() {
        vec![
            snapcast_action(
                onpress,
                GuiSnapcastAction::Remove,
                "Remove",
                ButtonKind::Destructive,
                cursor_id,
            ),
            snapcast_action(
                onpress,
                GuiSnapcastAction::Replace,
                "Replace",
                ButtonKind::Primary,
                cursor_id,
            ),
        ]
    } else {
        vec![snapcast_action(
            onpress,
            GuiSnapcastAction::Setup,
            "Set up",
            ButtonKind::Primary,
            cursor_id,
        )]
    }
}

/// One Snapcast action button: the press reports the action's entry id, which
/// the screen resolves to the command the action runs.
fn snapcast_action(
    onpress: &Callback<String>,
    action: GuiSnapcastAction,
    label: &str,
    kind: ButtonKind,
    cursor_id: Option<&str>,
) -> SettingsActionData {
    let id = entry_id::snapcast(action);
    let press = *onpress;
    let press_id = id.clone();
    SettingsActionData::new(
        label,
        kind,
        Callback::new(move |()| press.call(press_id.clone())),
    )
    .cursor(cursor_id == Some(id.as_str()))
    .attrs(vec![
        Attribute::new("data-settings-entry", id, None, false),
        Attribute::new("data-settings-button", kind.name(), None, false),
    ])
}
