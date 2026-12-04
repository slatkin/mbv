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
//! Every control the card paints is a content entry, in paint order: each well
//! field carries `entry_id::service_field`, each footer button
//! `entry_id::service_footer`, and the content cursor walks exactly that list
//! (`settings::entries`). Enter on a button sends the command its press sends
//! — both run `SettingsState::run_service_footer` — and a button the card
//! paints unavailable refuses both. Enter on a field puts the keyboard in it,
//! which is how a keyboard reaches an always-visible well at all.
//!
//! The form host owns the keyboard hold's focus facts (task 8.4's wiring
//! requirement): its `focusin` arms the hold (`focusSettingsField`) and
//! its `focusout` drops it (`blurSettingsField`) — moving between the form's
//! own fields blurs one field and focuses the next, so the hold survives the
//! move and a focus-out of the form ends it. A well is always visible, so it
//! mounts with the section and takes no keyboard then: a field takes the DOM
//! focus only once the user puts the keyboard there — a click into the field,
//! or Enter on that field's content entry, which arm the hold and ask for the
//! field together (PR 1091 review, 2026-12-03) — and Esc in a field drops the
//! hold and the ask, so the screen's own keys work again and the field's DOM
//! focus goes with them.
//!
//! The card, the action run, the well, and the fields are SETTINGS ROW data;
//! this component keeps the stores and the acts. The Sources overview paints
//! one card per Service and no form; the Emby and Audiobookshelf pages paint
//! their one Service's card with its form (change
//! `per-source-settings-pages`, design D6). The Snapcast Service paints its
//! own card on its page (`settings_services::snapcast`).

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::services::{GuiServiceEntry, GuiSettingsService};
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame};
use crate::window::components::control::button::ButtonKind;
use crate::window::components::control::pill::PillTone;
use crate::window::components::settings_row::{
    SettingsActionData, SettingsCard, SettingsCardBlock, SettingsCardCount, SettingsCardData,
    SettingsCardState, SettingsCardTrail, SettingsInk, SettingsNotice, SettingsWellBlock,
    SettingsWellData, SettingsWellField,
};
use crate::window::components::settings_screen::{SettingsPaneScaffold, settings_pane};
use crate::window::sections::SectionRef;
use crate::window::service_mark::ServiceMark;
use crate::window::settings::entries::entry_id;
use crate::window::settings::service_setup::{
    AUDIOBOOKSHELF_SETUP_FIELDS, EMBY_SETUP_FIELDS, FOOTER_ACTIONS, FooterAction, SetupCard,
    SetupFacts, mark_fields, setup_facts,
};
use crate::window::settings::state::{AudiobookshelfSetupDraft, EmbySetupDraft, SettingsState};

pub(crate) mod snapcast;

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
        cursor_id,
        ..
    }) = settings_pane()
    else {
        return rsx! {};
    };
    let Some((services, forms)) = frame.content.service_page() else {
        return rsx! {};
    };
    let cards: Vec<SettingsCardData> = services
        .iter()
        .map(|service| {
            service_card(
                &settings,
                &frame,
                service,
                &onpress,
                cursor_id.as_deref(),
                forms,
            )
        })
        .collect();

    rsx! {
        div {
            class: "flex flex-col",
            style: SERVICES_STACK_STYLE,
            "data-settings-services": "",
            for data in cards {
                SettingsCard { key: "{data.label:?}", data }
            }
        }
    }
}

/// One Service's card, in the head-band and body the mockup draws: Feeds' one
/// action and its count at the head's end, or the Service's state badge — and,
/// where `forms` says the page paints it, the Service's always-visible form
/// with its four actions. The Sources overview paints no form (change
/// `per-source-settings-pages`, design D6).
fn service_card(
    settings: &SettingsState,
    frame: &SectionRef<GuiSettingsFrame>,
    service: &GuiSettingsService,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
    forms: bool,
) -> SettingsCardData {
    // Each setup card names its own `SetupCard`, not one derived through
    // `SetupCard::of`'s `None` arm: that arm is Feeds' — impossible inside
    // these arms — and an `.unwrap_or(SetupCard::Emby)` there would give a
    // Service added to an arm Emby's wire name and dirty rule silently (PR
    // 1091 review, 2026-12-03).
    let (trail, body) = match service.entry {
        GuiServiceEntry::Feeds => (feeds_trail(service, onpress), Vec::new()),
        GuiServiceEntry::Emby => {
            service_setup_card(settings, frame, service, SetupCard::Emby, cursor_id, forms)
        }
        GuiServiceEntry::Audiobookshelf => service_setup_card(
            settings,
            frame,
            service,
            SetupCard::Audiobookshelf,
            cursor_id,
            forms,
        ),
    };
    SettingsCardData {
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
    }
}

/// One Service's setup card, as the Emby and Audiobookshelf arms build it:
/// the state badge over its always-visible form and the form's four actions,
/// or the badge alone on the Sources overview, which paints no form.
fn service_setup_card(
    settings: &SettingsState,
    frame: &SectionRef<GuiSettingsFrame>,
    service: &GuiSettingsService,
    card: SetupCard,
    cursor_id: Option<&str>,
    forms: bool,
) -> (SettingsCardTrail, Vec<SettingsCardBlock>) {
    let trail = SettingsCardTrail::State(service_state(&service.state));
    if !forms {
        return (trail, Vec::new());
    }
    (
        trail,
        vec![
            SettingsCardBlock::Well(setup_well(
                settings,
                &frame.content,
                service.entry,
                cursor_id,
            )),
            SettingsCardBlock::Footer(form_actions(settings, frame, card, cursor_id)),
        ],
    )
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
/// hold reads. The well mounts with the section, so it takes no keyboard on
/// mount: the asked field takes the DOM focus while the content cursor's field
/// entry has asked for it (`focus_request`), and the field's own focus — a
/// click into it or a Tab onto it — asks for the keyboard with the hold
/// (`mark_fields`).
fn setup_well(
    settings: &SettingsState,
    content: &GuiSettingsContent,
    entry: GuiServiceEntry,
    cursor_id: Option<&str>,
) -> SettingsWellData {
    let (card, setup, names, mut fields) = match entry {
        GuiServiceEntry::Emby => (
            SetupCard::Emby,
            content.emby_setup(),
            &EMBY_SETUP_FIELDS[..],
            emby_setup_fields(settings),
        ),
        GuiServiceEntry::Audiobookshelf => (
            SetupCard::Audiobookshelf,
            content.audiobookshelf_setup(),
            &AUDIOBOOKSHELF_SETUP_FIELDS[..],
            audiobookshelf_setup_fields(settings),
        ),
        // Feeds paints no well: its card is the head's action and count.
        GuiServiceEntry::Feeds => return SettingsWellData::default(),
    };
    let form = card.form();
    mark_fields(settings, &mut fields, names, card, form, cursor_id);
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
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
        attrs: vec![Attribute::new(
            "data-settings-setup",
            card.wire(),
            None,
            false,
        )],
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
            open: None,
            on_focus: None,
            on_mounted: None,
            cursor: false,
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
            open: None,
            on_focus: None,
            on_mounted: None,
            cursor: false,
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
            open: None,
            on_focus: None,
            on_mounted: None,
            cursor: false,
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
            open: None,
            on_focus: None,
            on_mounted: None,
            cursor: false,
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
            open: None,
            on_focus: None,
            on_mounted: None,
            cursor: false,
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
///
/// The button set and its enabled facts are `service_setup`'s, the same ones
/// the content cursor's entries read, and each button's press runs the act
/// Enter on its entry runs (`SettingsState::run_service_footer`), so the
/// pointer and the keyboard cannot send different commands.
fn form_actions(
    settings: &SettingsState,
    frame: &SectionRef<GuiSettingsFrame>,
    card: SetupCard,
    cursor_id: Option<&str>,
) -> Vec<SettingsActionData> {
    let facts = setup_facts(card, &frame.content, &settings.ui.peek());
    FOOTER_ACTIONS
        .iter()
        .map(|action| footer_action(settings, frame, card, *action, facts, cursor_id))
        .collect()
}

/// One footer button: its label, kind, enabled and cursor facts, and the act
/// its press runs.
fn footer_action(
    settings: &SettingsState,
    frame: &SectionRef<GuiSettingsFrame>,
    card: SetupCard,
    action: FooterAction,
    facts: SetupFacts,
    cursor_id: Option<&str>,
) -> SettingsActionData {
    let id = entry_id::service_footer(card, action);
    let kind = action.kind();
    let press_settings = settings.clone();
    let press_frame = frame.clone();
    SettingsActionData::new(
        action.label(facts.busy),
        kind,
        Callback::new(move |()| {
            press_settings.run_service_footer(card, action, &press_frame.content);
        }),
    )
    .disabled(!facts.enables(action))
    .cursor(cursor_id == Some(id.as_str()))
    .attrs(vec![
        Attribute::new("data-settings-entry", id, None, false),
        Attribute::new("data-settings-button", kind.name(), None, false),
    ])
}

#[cfg(test)]
mod tests;
