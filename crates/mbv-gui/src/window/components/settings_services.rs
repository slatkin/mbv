//! The Sources overview (`replace-tauri-with-blitz` task 8.4, the port of
//! `SettingsServices`; change `per-source-settings-pages`, design D6): one card
//! for each Service in the mockup's one column (the Sources mockup,
//! 2026-12-02). The card's head band carries the Service's mark and name and,
//! on the right, its state capsule — and, for Feeds, the subscription count and
//! the Manage feeds button. Each card's one row is the Service's Enable toggle,
//! bound to the Service's `[services]` flag: the overview is the way to turn a
//! Service on and off, and it paints no connection or subscription form. The
//! forms live on the Service pages (`settings_service_pages`), and the Snapcast
//! Service paints its own card on its page (`settings_services::snapcast`).
//!
//! Every control the overview paints is a content entry, in paint order: Feeds'
//! Manage feeds action, then each card's Enable toggle
//! (`entry_id::service_toggle`), and the content cursor walks exactly that list
//! (`settings::entries`). A press on a toggle runs the same activation Enter on
//! its entry runs (`SettingsState::set_service_enabled`), so the pointer and the
//! keyboard cannot send different commands.
//!
//! The card, the state badge, the row, and the switch are SETTINGS ROW data;
//! this component keeps the stores and the acts.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::services::{GuiServiceEntry, GuiSettingsService};
use crate::window::components::control::button::ButtonKind;
use crate::window::components::control::pill::PillTone;
use crate::window::components::settings_row::{
    SettingsActionData, SettingsCard, SettingsCardBlock, SettingsCardCount, SettingsCardData,
    SettingsCardState, SettingsCardTrail, SettingsRowData, SettingsRowSlot, SettingsRowSwitch,
};
use crate::window::components::settings_screen::{SettingsPaneScaffold, settings_pane};
use crate::window::service_mark::ServiceMark;
use crate::window::settings::entries::entry_id;

pub(crate) mod snapcast;

/// The one Services stack: the mockup's one column of cards, 18 px apart (the
/// Sources mockup, 2026-12-02).
const SERVICES_STACK_STYLE: &str = "display: flex; flex-direction: column; gap: 18px;";

/// The one Sources overview pane: one card per Service, each row's Enable
/// toggle the pane's activatable control.
#[component]
pub fn SettingsServices() -> Element {
    let Some(SettingsPaneScaffold {
        frame,
        onpress,
        cursor_id,
        ..
    }) = settings_pane()
    else {
        return rsx! {};
    };
    let Some(services) = frame.content.service_rows() else {
        return rsx! {};
    };
    let cards: Vec<SettingsCardData> = services
        .iter()
        .map(|service| overview_card(service, &onpress, cursor_id.as_deref()))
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

/// One Service's overview card, in the head-band and one-row body the mockup
/// draws: the Service's mark and name over its state badge, its count and its
/// one head action where the Service paints them, and the Enable toggle as the
/// card's single row. No setup form and no footer paint here (design D6).
fn overview_card(
    service: &GuiSettingsService,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
) -> SettingsCardData {
    SettingsCardData {
        title: Some(service.name.clone()),
        label: Some(service.name.clone()),
        mark: Some(service_mark(service.entry)),
        trail: Some(overview_trail(service, onpress)),
        rows: true,
        body: vec![SettingsCardBlock::Row(toggle_row(
            service, onpress, cursor_id,
        ))],
        attrs: vec![Attribute::new(
            "data-settings-service",
            service_wire(service.entry),
            None,
            false,
        )],
    }
}

/// A Service's head trail, in paint order: the subscription count a Service
/// carries, its state badge, and the one action its head offers (Feeds' Manage
/// feeds). The action's press resolves through the section's entry list, as
/// every entry press does.
fn overview_trail(service: &GuiSettingsService, onpress: &Callback<String>) -> SettingsCardTrail {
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
    parts.push(SettingsCardTrail::State(service_state(&service.state)));
    if let Some(action) = service.overview_action() {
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

/// One Service row's Enable toggle: the row's label, the switch that shows the
/// Service's `[services]` flag, and the row's cursor fact. The switch's press
/// runs the row's entry activation, so a press and Enter send the same command.
fn toggle_row(
    service: &GuiSettingsService,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
) -> SettingsRowData {
    let id = entry_id::service_toggle(service.entry);
    let press_id = id.clone();
    let press = *onpress;
    SettingsRowData::new("Enable")
        .cursor(cursor_id == Some(id.as_str()))
        .divider(false)
        .slot(SettingsRowSlot::Switch(SettingsRowSwitch {
            label: format!("Enable {}", service.name),
            checked: service.enabled,
            onpress: Callback::new(move |()| press.call(press_id.clone())),
            attrs: vec![
                Attribute::new("data-settings-switch", "", None, false),
                Attribute::new("data-settings-entry", id, None, false),
            ],
        }))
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
        GuiServiceEntry::Snapcast => ServiceMark::Snapcast,
    }
}

/// A Service's wire name, as the card's `data-settings-service` marks it.
fn service_wire(entry: GuiServiceEntry) -> &'static str {
    match entry {
        GuiServiceEntry::Emby => "emby",
        GuiServiceEntry::Audiobookshelf => "audiobookshelf",
        GuiServiceEntry::Feeds => "feeds",
        GuiServiceEntry::Snapcast => "snapcast",
    }
}

#[cfg(test)]
mod tests;
