//! The Services section (`replace-tauri-with-blitz` task 8.4, the port of
//! `SettingsServices`; add-gui-settings-screen design D9, D13; `gui-component-
//! architecture` task 4.13's composites): one card for each Service in the
//! canvas's two-column grid. The card's header carries the Service's name and,
//! on the right, its state badge — or, for Feeds, the subscription count the
//! frame projects. The actions the TUI offers for the Service's state paint as
//! the canvas's buttons: Remove destructive, setup primary, Cancel ghost, the
//! rest secondary. The open setup form is a recessed well inside its own
//! Service's card, with labelled mono fields — the Emby three-field form or
//! the Audiobookshelf two-field one — with its progress and its error. The
//! password and API-key fields are password inputs the draft clears on
//! submit, so a secret the user typed leaves the window in the command and
//! never in a frame or a draft (the spec's *Secrets never return*).
//!
//! The form host owns the keyboard hold's focus facts (task 8.4's wiring
//! requirement): its `focusin` re-arms the hold (`focusSettingsField`) and
//! its `focusout` drops it (`blurSettingsField`) — moving between the form's
//! own fields blurs one field and focuses the next, so the hold survives the
//! move and a focus-out of the form ends it. The form's first field mounts
//! with `focus_on_mount`, which arms the hold and focuses the field: the
//! port's stand-in for the former client `focusOnMount` action's first-input query,
//! plus the arm Blitz's focus event does not deliver.
//!
//! A form's submit reads the shown frame from the section store at press
//! time (`submit_settings_frame`), so no repaint clones the content for a
//! press. The card, the action run, the well, and the fields are SETTINGS ROW
//! data; this component keeps the stores and the acts.
//!
//! The Snapcast Service paints its own card after the three closed-entry
//! Services (spec `gui-settings-screen`, `add-snapcast-service`).

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::services::{
    GuiServiceActionIntent, GuiServiceEntry, GuiSettingsService, GuiSettingsSetup,
    GuiSettingsSnapcast, GuiSetupService, GuiSnapcastAction,
};
use crate::bridge::settings::GuiSettingsCommand;
use crate::window::components::control::button::ButtonKind;
use crate::window::components::control::pill::PillTone;
use crate::window::components::settings_row::{
    SettingsActionData, SettingsCard, SettingsCardBlock, SettingsCardCount, SettingsCardData,
    SettingsCardState, SettingsCardTrail, SettingsInk, SettingsNotice, SettingsWellBlock,
    SettingsWellData, SettingsWellField, SettingsWellValue,
};
use crate::window::components::settings_screen::{SettingsPaneScaffold, settings_pane};
use crate::window::sections::Sections;
use crate::window::service_mark::ServiceMark;
use crate::window::settings::entries::entry_id;
use crate::window::settings::focus::focus_on_mount;
use crate::window::settings::state::{
    AudiobookshelfSetupDraft, EmbySetupDraft, SettingsForm, SettingsState, submit_settings_frame,
};

/// The Services stack: the mockup's one column of cards, 18 px apart (the
/// Sources mockup, 2026-12-02).
const SERVICES_STACK_STYLE: &str = "display: flex; flex-direction: column; gap: 18px;";

/// The one Services pane.
#[component]
pub fn SettingsServices() -> Element {
    let Some(SettingsPaneScaffold {
        sections,
        settings,
        frame,
        onpress,
        cursor_id,
        ..
    }) = settings_pane()
    else {
        return rsx! {};
    };
    let GuiSettingsContent::Services {
        services,
        setup,
        snapcast,
    } = &frame.content
    else {
        return rsx! {};
    };

    rsx! {
        div {
            class: "flex flex-col",
            style: SERVICES_STACK_STYLE,
            "data-settings-services": "",
            for service in services {
                {
                    let actions = service
                        .actions
                        .iter()
                        .map(|action| {
                            let id = entry_id::service_action(service.entry, action.intent);
                            let kind = action_kind(action.intent);
                            // The screen's markers, which name the entry and
                            // the action kind.
                            let attrs = vec![
                                Attribute::new("data-settings-entry", id.clone(), None, false),
                                Attribute::new("data-settings-button", kind.name(), None, false),
                            ];
                            SettingsActionData::new(
                                action.label.clone(),
                                kind,
                                Callback::new({
                                    let id = id.clone();
                                    move |()| onpress.call(id.clone())
                                }),
                            )
                            .cursor(cursor_id.as_deref() == Some(id.as_str()))
                            .attrs(attrs)
                        })
                        .collect::<Vec<_>>();
                    // Feeds paints no state and no footer: its one action and
                    // its count sit at the head's end, as the mockup draws them.
                    let (trail, footer) = if service.entry == GuiServiceEntry::Feeds {
                        let mut parts = Vec::new();
                        if !service.context.is_empty() {
                            parts.push(SettingsCardTrail::Count(
                                SettingsCardCount::new(service.context.clone()).attrs(vec![
                                    Attribute::new(
                                        "data-settings-service-context",
                                        "",
                                        None,
                                        false,
                                    ),
                                ]),
                            ));
                        }
                        if let Some(action) = actions.first() {
                            parts.push(SettingsCardTrail::Action(action.clone()));
                        }
                        (SettingsCardTrail::Group(parts), Vec::new())
                    } else {
                        (
                            SettingsCardTrail::State(service_state(service.state.clone())),
                            actions,
                        )
                    };
                    let mut body = Vec::new();
                    if let Some(well) = setup_well(&settings, &sections, setup.as_ref(), service) {
                        body.push(SettingsCardBlock::Well(well));
                    }
                    if !footer.is_empty() {
                        body.push(SettingsCardBlock::Footer(footer));
                    }
                    rsx! {
                        SettingsCard {
                            key: "{service.entry:?}",
                            data: SettingsCardData {
                                title: Some(service.name.clone()),
                                label: Some(service.name.clone()),
                                mark: Some(service_mark(service.entry)),
                                trail: Some(trail),
                                body,
                                attrs: vec![Attribute::new(
                                    "data-settings-service",
                                    service_wire(service.entry),
                                    None,
                                    false,
                                )],
                                ..SettingsCardData::default()
                            },
                        }
                    }
                }
            }
            {
                let data = snapcast_card(
                    &settings,
                    snapcast,
                    &onpress,
                    cursor_id.as_deref(),
                );
                rsx! {
                    SettingsCard { data: data }
                }
            }
        }
    }
}

/// A Service's mark in its card head (the Sources mockup): the closing brace's
/// real Service marks, never the mockup's stand-in squares.
fn service_mark(entry: GuiServiceEntry) -> ServiceMark {
    match entry {
        GuiServiceEntry::Emby => ServiceMark::Emby,
        GuiServiceEntry::Audiobookshelf => ServiceMark::Audiobookshelf,
        GuiServiceEntry::Feeds => ServiceMark::Rss,
    }
}

/// A Service's wire name, as the card's `data-settings-service` marks it.
fn service_wire(entry: GuiServiceEntry) -> &'static str {
    match entry {
        GuiServiceEntry::Emby => "emby",
        GuiServiceEntry::Audiobookshelf => "audiobookshelf",
        GuiServiceEntry::Feeds => "feeds",
    }
}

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
fn snapcast_card(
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

/// Each Service action's button kind (design D13): Remove is destructive,
/// setup is primary, and every other action is secondary.
fn action_kind(intent: GuiServiceActionIntent) -> ButtonKind {
    match intent {
        GuiServiceActionIntent::SetupEmby | GuiServiceActionIntent::SetupAudiobookshelf => {
            ButtonKind::Primary
        }
        GuiServiceActionIntent::RemoveEmby | GuiServiceActionIntent::RemoveAudiobookshelf => {
            ButtonKind::Destructive
        }
        _ => ButtonKind::Secondary,
    }
}

/// A Service's state badge (the canvas state pill): a dot and the state's label
/// in a 24 px badge. Ready paints the success fill and the accent tone; Not
/// configured, Connecting, Needs authentication, and Unavailable paint the
/// muted, source, partial, and destructive tones as text, so one label grammar
/// serves every state.
fn service_state(state: String) -> SettingsCardState {
    let tone = match state.to_lowercase().as_str() {
        "ready" => PillTone::Success,
        "connecting" => PillTone::Source,
        "needs authentication" => PillTone::Partial,
        "unavailable" => PillTone::Destructive,
        _ => PillTone::Neutral,
    };
    SettingsCardState::new(state.clone(), tone)
        .dot(false)
        .attrs(vec![Attribute::new(
            "data-settings-state-pill",
            state,
            None,
            false,
        )])
}

/// The open setup form's well, where the Service's own form is the open one.
fn setup_well(
    settings: &SettingsState,
    sections: &Sections,
    setup: Option<&GuiSettingsSetup>,
    service: &GuiSettingsService,
) -> Option<SettingsWellData> {
    let open = setup_form_service(service.entry)?;
    let setup = setup.filter(|setup| setup.service == open)?;
    let ui = settings.ui.cloned();
    let fields = match setup.service {
        GuiSetupService::Emby => {
            let draft = ui.emby_setup.as_ref()?;
            emby_setup_fields(settings, draft)
        }
        GuiSetupService::Audiobookshelf => {
            let draft = ui.audiobookshelf_setup.as_ref()?;
            audiobookshelf_setup_fields(settings, draft)
        }
    };
    Some(setup_form(
        settings,
        setup_form_kind(setup.service),
        setup_wire(setup.service),
        setup.error.clone(),
        fields,
        form_actions(settings, sections, setup.service, setup.busy),
    ))
}

/// A Service's setup service, `None` for a Service with no setup form.
fn setup_form_service(entry: GuiServiceEntry) -> Option<GuiSetupService> {
    match entry {
        GuiServiceEntry::Emby => Some(GuiSetupService::Emby),
        GuiServiceEntry::Audiobookshelf => Some(GuiSetupService::Audiobookshelf),
        GuiServiceEntry::Feeds => None,
    }
}

/// One Service's setup form (design D13): the field list over the draft, the
/// error, and the form's actions — each Service's own, so the Snapcast form's
/// submit is its own command. The first field mounts focused and arms the
/// keyboard hold.
fn setup_form(
    settings: &SettingsState,
    form: SettingsForm,
    wire: &'static str,
    error: String,
    mut fields: Vec<SettingsWellField>,
    actions: Vec<SettingsActionData>,
) -> SettingsWellData {
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    let arm_settings = settings.clone();
    let first_mounted = Callback::new(move |event: Event<MountedData>| {
        focus_on_mount(event, &arm_settings, form);
    });
    if let Some(first) = fields.first_mut() {
        first.on_mounted = Some(first_mounted);
    }
    let mut blocks: Vec<SettingsWellBlock> = vec![SettingsWellBlock::Grid(
        fields.into_iter().map(SettingsWellBlock::Field).collect(),
    )];
    if !error.is_empty() {
        blocks.push(SettingsWellBlock::Notice(
            SettingsNotice::new(error, SettingsInk::Destructive)
                .alert()
                .attrs(vec![Attribute::new(
                    "data-settings-setup-error",
                    "",
                    None,
                    false,
                )]),
        ));
    }
    blocks.push(SettingsWellBlock::Actions(actions));
    SettingsWellData {
        blocks,
        on_focus_in: Some(Callback::new(move |()| {
            focus_settings.focus_settings_field(form);
        })),
        on_focus_out: Some(Callback::new(move |()| {
            blur_settings.blur_settings_field(form);
        })),
        attrs: vec![Attribute::new("data-settings-setup", wire, None, false)],
    }
}

/// The Emby setup form's fields, over its draft.
fn emby_setup_fields(settings: &SettingsState, draft: &EmbySetupDraft) -> Vec<SettingsWellField> {
    let url_settings = settings.clone();
    let username_settings = settings.clone();
    let password_settings = settings.clone();
    vec![
        SettingsWellField {
            label: "Server URL".to_owned(),
            aria_label: "Emby server URL".to_owned(),
            placeholder: Some("http://emby:8096".to_owned()),
            secret: false,
            value: draft.server_url.clone(),
            input_attrs: vec![Attribute::new(
                "data-settings-field",
                "serverUrl",
                None,
                false,
            )],
            on_input: Callback::new(move |server_url: String| {
                url_settings.update_emby_setup(move |draft| draft.server_url = server_url);
            }),
            on_mounted: None,
        },
        SettingsWellField {
            label: "Username".to_owned(),
            aria_label: "Emby username".to_owned(),
            placeholder: None,
            secret: false,
            value: draft.username.clone(),
            input_attrs: vec![Attribute::new(
                "data-settings-field",
                "username",
                None,
                false,
            )],
            on_input: Callback::new(move |username: String| {
                username_settings.update_emby_setup(move |draft| draft.username = username);
            }),
            on_mounted: None,
        },
        SettingsWellField {
            label: "Password".to_owned(),
            aria_label: "Emby password".to_owned(),
            placeholder: None,
            secret: true,
            value: draft.password.clone(),
            input_attrs: vec![Attribute::new(
                "data-settings-field",
                "password",
                None,
                false,
            )],
            on_input: Callback::new(move |password: String| {
                password_settings.update_emby_setup(move |draft| draft.password = password);
            }),
            on_mounted: None,
        },
    ]
}

/// The Audiobookshelf setup form's fields, over its draft.
fn audiobookshelf_setup_fields(
    settings: &SettingsState,
    draft: &AudiobookshelfSetupDraft,
) -> Vec<SettingsWellField> {
    let url_settings = settings.clone();
    let key_settings = settings.clone();
    vec![
        SettingsWellField {
            label: "Server URL".to_owned(),
            aria_label: "Audiobookshelf server URL".to_owned(),
            placeholder: Some("http://audiobookshelf:13378".to_owned()),
            secret: false,
            value: draft.server_url.clone(),
            input_attrs: vec![Attribute::new(
                "data-settings-field",
                "serverUrl",
                None,
                false,
            )],
            on_input: Callback::new(move |server_url: String| {
                url_settings
                    .update_audiobookshelf_setup(move |draft| draft.server_url = server_url);
            }),
            on_mounted: None,
        },
        SettingsWellField {
            label: "API key".to_owned(),
            aria_label: "Audiobookshelf API key".to_owned(),
            placeholder: None,
            secret: true,
            value: draft.api_key.clone(),
            input_attrs: vec![Attribute::new("data-settings-field", "apiKey", None, false)],
            on_input: Callback::new(move |api_key: String| {
                key_settings.update_audiobookshelf_setup(move |draft| draft.api_key = api_key);
            }),
            on_mounted: None,
        },
    ]
}

/// The setup form's painted `data-settings-setup` name: the Service's wire
/// spelling.
fn setup_wire(service: GuiSetupService) -> &'static str {
    match service {
        GuiSetupService::Emby => "emby",
        GuiSetupService::Audiobookshelf => "audiobookshelf",
    }
}

/// The keyboard hold's form fact for a Service's setup form.
fn setup_form_kind(service: GuiSetupService) -> SettingsForm {
    match service {
        GuiSetupService::Emby => SettingsForm::EmbySetup,
        GuiSetupService::Audiobookshelf => SettingsForm::AudiobookshelfSetup,
    }
}

/// The form's actions: a ghost Cancel that cancels the form's setup, and the
/// primary submit — its label the validation's progress while the form is busy,
/// and disabled with it.
fn form_actions(
    settings: &SettingsState,
    sections: &Sections,
    service: GuiSetupService,
    busy: bool,
) -> Vec<SettingsActionData> {
    let submit_settings = settings.clone();
    let cancel_settings = settings.clone();
    let submit_sections = sections.clone();
    vec![
        SettingsActionData::word(
            "Cancel",
            Callback::new(move |()| cancel_setup(&cancel_settings, service)),
        ),
        SettingsActionData::new(
            if busy { "Checking…" } else { "Set up" },
            ButtonKind::Primary,
            Callback::new(move |()| {
                submit_settings_frame(&submit_settings, &submit_sections);
            }),
        )
        .disabled(busy),
    ]
}

/// The form's Cancel (`state.ts`'s `sendSettingsCommand`): cancel the named
/// setup form.
fn cancel_setup(settings: &SettingsState, service: GuiSetupService) {
    settings
        .link
        .settings(GuiSettingsCommand::CancelSetup { service });
}

#[cfg(test)]
mod tests;
