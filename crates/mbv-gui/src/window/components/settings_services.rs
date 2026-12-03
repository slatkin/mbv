//! The Services section (`replace-tauri-with-blitz` task 8.4, the port of
//! `SettingsServices`; `add-snapcast-service`'s visible-fields requirement):
//! one card for each Service in the mockup's one column (the Sources mockup,
//! 2026-12-02). The card's head band carries the Service's mark and name and,
//! on the right, its state capsule — or, for Feeds, the subscription count and
//! the Manage feeds button. Each Service's setup fields paint in the card's
//! well at all times, bound to the Service's draft: no entry button opens a
//! form, so the definitions are just visible fields. The card's ruled footer
//! carries the form's four actions — Save, Cancel, Test, and Clear — where
//! Save and Cancel answer the draft (they grey out while it matches the
//! committed values), and Test and Clear answer the saved setup (they grey
//! out while none exists). The password and API-key fields are password
//! inputs the draft clears on submit, so a secret the user typed leaves the
//! window in the command and never in a frame or a draft (the spec's *Secrets
//! never return*).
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
//! The card, the action run, the well, and the fields are SETTINGS ROW data;
//! this component keeps the stores and the acts. The Snapcast Service paints
//! its own card after the other Services (spec `gui-settings-screen`,
//! `add-snapcast-service`).

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::services::{
    GuiServiceActionIntent, GuiServiceEntry, GuiSettingsService, GuiSettingsSetup,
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
use crate::window::service_mark::ServiceMark;
use crate::window::settings::entries::entry_id;
use crate::window::settings::focus::focus_on_mount;
use crate::window::settings::state::{
    AudiobookshelfSetupDraft, EmbySetupDraft, SettingsForm, SettingsState,
};

mod snapcast;

use snapcast::snapcast_card;

/// The one Services stack: the mockup's one column of cards, 18 px apart (the
/// Sources mockup, 2026-12-02).
const SERVICES_STACK_STYLE: &str = "display: flex; flex-direction: column; gap: 18px;";

/// The one Services pane.
#[component]
pub fn SettingsServices() -> Element {
    let Some(SettingsPaneScaffold {
        settings,
        frame,
        onpress,
        ..
    }) = settings_pane()
    else {
        return rsx! {};
    };
    let GuiSettingsContent::Services {
        services,
        emby_setup,
        audiobookshelf_setup,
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
                    // Feeds paints no state and no footer: its one action and
                    // its count sit at the head's end, as the mockup draws
                    // them. Every other Service paints its always-visible
                    // form and the form's four actions.
                    let (trail, body) = if service.entry == GuiServiceEntry::Feeds {
                        (feeds_trail(service, &onpress), Vec::new())
                    } else {
                        let form = match service.entry {
                            GuiServiceEntry::Emby => emby_setup,
                            _ => audiobookshelf_setup,
                        };
                        (
                            SettingsCardTrail::State(service_state(&service.state)),
                            vec![
                                SettingsCardBlock::Well(setup_well(&settings, service.entry, form)),
                                SettingsCardBlock::Footer(form_actions(&settings, service.entry, form)),
                            ],
                        )
                    };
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
                let data = snapcast_card(&settings, snapcast.as_ref());
                rsx! {
                    SettingsCard { data }
                }
            }
        }
    }
}

/// A Service's state badge (the canvas state pill): the state's label in a 24 px
/// badge, with its tone as text, so one label grammar serves every state.
pub(super) fn service_state(state: &str) -> SettingsCardState {
    let tone = match state.to_lowercase().as_str() {
        "ready" => PillTone::Success,
        "connecting" => PillTone::Source,
        "needs authentication" => PillTone::Partial,
        "unavailable" => PillTone::Destructive,
        _ => PillTone::Neutral,
    };
    SettingsCardState::new(state, tone)
        .dot(false)
        .attrs(vec![Attribute::new(
            "data-settings-state-pill",
            state,
            None,
            false,
        )])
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

/// Feeds' head trail: the subscription count and the Manage feeds action, as
/// the mockup draws them. The action's press resolves through the section's
/// entry list, as every entry press does.
fn feeds_trail(service: &GuiSettingsService, onpress: &Callback<String>) -> SettingsCardTrail {
    let mut parts = Vec::new();
    if !service.context.is_empty() {
        parts.push(SettingsCardTrail::Count(
            SettingsCardCount::new(service.context.clone()).attrs(vec![Attribute::new(
                "data-settings-service-context",
                "",
                None,
                false,
            )]),
        ));
    }
    if let Some(action) = service.actions.first() {
        let id = entry_id::service_action(service.entry, action.intent);
        let kind = ButtonKind::Secondary;
        parts.push(SettingsCardTrail::Action(
            SettingsActionData::new(
                action.label.clone(),
                kind,
                Callback::new({
                    let id = id.clone();
                    let press = *onpress;
                    move |()| press.call(id.clone())
                }),
            )
            .attrs(vec![
                Attribute::new("data-settings-entry", id, None, false),
                Attribute::new("data-settings-button", kind.name(), None, false),
            ]),
        ));
    }
    SettingsCardTrail::Group(parts)
}

/// One Service's always-visible setup form: the field list over the Service's
/// draft, the attempt's error and success, and the focus facts the keyboard
/// hold reads. The first field mounts focused and arms the hold.
fn setup_well(
    settings: &SettingsState,
    entry: GuiServiceEntry,
    setup: &GuiSettingsSetup,
) -> SettingsWellData {
    let (form, wire, fields) = match entry {
        GuiServiceEntry::Emby => (SettingsForm::EmbySetup, "emby", emby_setup_fields(settings)),
        _ => (
            SettingsForm::AudiobookshelfSetup,
            "audiobookshelf",
            audiobookshelf_setup_fields(settings),
        ),
    };
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    let arm_settings = settings.clone();
    let first_mounted = Callback::new(move |event: Event<MountedData>| {
        focus_on_mount(event, &arm_settings, form);
    });
    let mut fields = fields;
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
            focus_settings.focus_settings_field(form);
        })),
        on_focus_out: Some(Callback::new(move |()| {
            blur_settings.blur_settings_field(form);
        })),
        attrs: vec![Attribute::new("data-settings-setup", wire, None, false)],
    }
}

/// The Emby setup form's fields, over its draft.
fn emby_setup_fields(settings: &SettingsState) -> Vec<SettingsWellField> {
    let url_settings = settings.clone();
    let username_settings = settings.clone();
    let password_settings = settings.clone();
    let draft = settings
        .ui
        .peek()
        .emby_setup
        .clone()
        .unwrap_or_else(EmbySetupDraft::empty);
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
fn audiobookshelf_setup_fields(settings: &SettingsState) -> Vec<SettingsWellField> {
    let url_settings = settings.clone();
    let key_settings = settings.clone();
    let draft = settings
        .ui
        .peek()
        .audiobookshelf_setup
        .clone()
        .unwrap_or_else(AudiobookshelfSetupDraft::empty);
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

/// The setup form's four actions (the Sources pane's footer): Save submits the
/// draft, Cancel reverts it to the committed values, Test checks the typed
/// values against the Service without saving them, and Clear removes the
/// saved setup after its confirmation and empties the draft. Save and Cancel
/// grey out while the draft matches the committed values; Test and Clear grey
/// out while no setup is saved. Save keeps its progress label and disabled
/// state while the validation runs.
fn form_actions(
    settings: &SettingsState,
    entry: GuiServiceEntry,
    setup: &GuiSettingsSetup,
) -> Vec<SettingsActionData> {
    let dirty = setup_dirty(settings, entry, setup);
    let busy = setup.busy;
    let configured = setup.configured;
    let committed = setup.committed_server_url.clone();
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
                if !busy {
                    submit_draft(&save_settings, entry);
                }
            }),
        )
        .disabled(busy || !dirty)
        .attrs(button_attrs(save_kind)),
        SettingsActionData::word(
            "Cancel",
            Callback::new({
                let committed = committed.clone();
                move |()| cancel_setup(&cancel_settings, entry, &committed)
            }),
        )
        .disabled(!dirty)
        .attrs(button_attrs(ButtonKind::Secondary)),
        SettingsActionData::new(
            "Test",
            test_kind,
            Callback::new(move |()| test_draft(&test_settings, entry)),
        )
        .disabled(!configured)
        .attrs(button_attrs(test_kind)),
        SettingsActionData::new(
            "Clear",
            clear_kind,
            Callback::new(move |()| clear_setup(&clear_settings, entry)),
        )
        .disabled(!configured)
        .attrs(button_attrs(clear_kind)),
    ]
}

/// The markers one footer button paints: its button kind, which the paint's
/// contract tests read.
fn button_attrs(kind: ButtonKind) -> Vec<Attribute> {
    vec![Attribute::new(
        "data-settings-button",
        kind.name(),
        None,
        false,
    )]
}

/// Whether the Service's draft differs from its committed values (the Sources
/// pane's dirty rule), the fact Save's and Cancel's disabled states read.
fn setup_dirty(settings: &SettingsState, entry: GuiServiceEntry, setup: &GuiSettingsSetup) -> bool {
    match entry {
        GuiServiceEntry::Emby => settings.emby_setup_dirty(&setup.committed_server_url),
        GuiServiceEntry::Audiobookshelf => {
            settings.audiobookshelf_setup_dirty(&setup.committed_server_url)
        }
        GuiServiceEntry::Feeds => false,
    }
}

/// Submit the Service's draft (the Sources pane's Save). The validation runs
/// in the core, which owns the frame the save addresses.
fn submit_draft(settings: &SettingsState, entry: GuiServiceEntry) {
    match entry {
        GuiServiceEntry::Emby => settings.submit_emby_setup_form(),
        GuiServiceEntry::Audiobookshelf => settings.submit_audiobookshelf_setup_form(),
        GuiServiceEntry::Feeds => {}
    }
}

/// Test the Service's typed values against its Service without saving them:
/// the values ride the command, whose answer lands in the form's success or
/// error line.
fn test_draft(settings: &SettingsState, entry: GuiServiceEntry) {
    let command = match entry {
        GuiServiceEntry::Emby => {
            let draft = settings
                .ui
                .peek()
                .emby_setup
                .clone()
                .unwrap_or_else(EmbySetupDraft::empty);
            GuiSettingsCommand::EmbySetupTest {
                server_url: draft.server_url,
                username: draft.username,
                password: draft.password,
            }
        }
        GuiServiceEntry::Audiobookshelf => {
            let draft = settings
                .ui
                .peek()
                .audiobookshelf_setup
                .clone()
                .unwrap_or_else(AudiobookshelfSetupDraft::empty);
            GuiSettingsCommand::AudiobookshelfSetupTest {
                server_url: draft.server_url,
                api_key: draft.api_key,
            }
        }
        GuiServiceEntry::Feeds => return,
    };
    settings.link.settings(command);
}

/// Cancel the Service's form: the command reverts the core's form, and the
/// draft reverts to the committed server URL with the typed secrets cleared.
fn cancel_setup(settings: &SettingsState, entry: GuiServiceEntry, committed: &str) {
    match entry {
        GuiServiceEntry::Emby => settings.cancel_emby_setup_form(committed),
        GuiServiceEntry::Audiobookshelf => settings.cancel_audiobookshelf_setup_form(committed),
        GuiServiceEntry::Feeds => {}
    }
}

/// Clear the Service's saved setup (the Replace in Remove's place): the draft
/// empties and the removal raises its confirmation, whose answer removes the
/// committed record. A cancelled confirmation leaves the empty draft, which
/// Cancel can revert.
fn clear_setup(settings: &SettingsState, entry: GuiServiceEntry) {
    match entry {
        GuiServiceEntry::Emby => {
            settings.clear_emby_setup_draft();
            settings.run_service_action(GuiServiceActionIntent::RemoveEmby);
        }
        GuiServiceEntry::Audiobookshelf => {
            settings.clear_audiobookshelf_setup_draft();
            settings.run_service_action(GuiServiceActionIntent::RemoveAudiobookshelf);
        }
        GuiServiceEntry::Feeds => {}
    }
}

#[cfg(test)]
mod tests;
