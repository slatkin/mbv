//! The Services section (`replace-tauri-with-blitz` task 8.4, the port of
//! `SettingsServices`; add-gui-settings-screen design D9, D13; `gui-component-
//! architecture` task 4.13's composites): one card for each Service in the
//! mockup's one column (the Sources mockup, 2026-12-02). The card's head band
//! carries the Service's mark and name and, on the right, its state capsule —
//! or, for Feeds, the subscription count and the Manage feeds button. The
//! actions the TUI offers for the Service's state paint in the card's ruled
//! footer: Remove destructive, setup primary, Cancel ghost, the rest
//! secondary. The open setup form paints between the head and the footer in the
//! same two-column field grid — the Emby three-field form or the Audiobookshelf
//! two-field one — with its progress and its error. The password and API-key
//! fields are password inputs the draft clears on submit, so a secret the user
//! typed leaves the window in the command and never in a frame or a draft (the
//! spec's *Secrets never return*).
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
    GuiServiceActionIntent, GuiServiceEntry, GuiSettingsService, GuiSettingsSetup, GuiSetupService,
};
use crate::bridge::settings::GuiSettingsCommand;
use crate::window::components::control::button::ButtonKind;
use crate::window::components::control::pill::PillTone;
use crate::window::components::settings_row::{
    SettingsActionData, SettingsCard, SettingsCardBlock, SettingsCardCount, SettingsCardData,
    SettingsCardState, SettingsCardTrail, SettingsInk, SettingsNotice, SettingsWellBlock,
    SettingsWellData, SettingsWellField,
};
use crate::window::components::settings_screen::{SettingsPaneScaffold, settings_pane};
use crate::window::sections::Sections;
use crate::window::service_mark::ServiceMark;
use crate::window::settings::entries::entry_id;
use crate::window::settings::focus::focus_on_mount;
use crate::window::settings::state::{
    AudiobookshelfSetupDraft, EmbySetupDraft, SettingsForm, SettingsState, submit_settings_frame,
};

mod snapcast;

use snapcast::snapcast_card;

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

/// A Service's state badge (the canvas state pill): a dot and the state's label
/// in a 24 px badge. Ready paints the success fill and the accent tone; Not
/// configured, Connecting, Needs authentication, and Unavailable paint the
/// muted, source, partial, and destructive tones as text, so one label grammar
/// serves every state.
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

pub(super) fn service_state(state: String) -> SettingsCardState {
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
pub(super) fn setup_form(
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
