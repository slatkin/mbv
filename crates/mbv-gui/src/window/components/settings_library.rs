//! The Library section (`replace-tauri-with-blitz` task 8.4, the port of
//! `SettingsLibrary`; add-gui-settings-screen design D9, D13;
//! `gui-component-architecture` task 4.13's composites): the section's choice
//! rows (the hidden and the feed-view libraries) as checkbox-grid cards, then
//! the routes list in a card of its own — each routable library with its
//! assigned device, and, once a `routeDevices` load lands, the selected
//! library's candidates with the automatic entry that clears the route. A
//! device with no direct-connect endpoint paints disabled: it is not currently
//! routable, so a press on it assigns nothing.
//!
//! The rows are SETTINGS ROW entry data and the choice rows its grid; this
//! component keeps the frame and the press. The rows items come from
//! `settings_rows::rows_items` — the same function the Playback and Display
//! panes paint — so this page paints no second copy of them, and the routes
//! card takes a row of its own under them (change `per-source-settings-pages`,
//! design D10).

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::window::components::settings_row::{
    SettingsCardBlock, SettingsCardData, SettingsEntryAction, SettingsEntryData,
};
use crate::window::components::settings_rows::rows_items;
use crate::window::components::settings_screen::{
    SettingsPage, SettingsPageColumns, SettingsPageItem, SettingsPaneScaffold, section_label,
    settings_pane,
};
use crate::window::settings::entries::entry_id;

/// The one Library pane.
#[component]
pub fn SettingsLibrary() -> Element {
    let Some(SettingsPaneScaffold {
        settings,
        frame,
        onpress,
        onpress_shifted,
        cursor_id,
        ..
    }) = settings_pane()
    else {
        return rsx! {};
    };
    let GuiSettingsContent::Library {
        rows,
        routes,
        selected,
        devices,
        ..
    } = &frame.content
    else {
        return rsx! {};
    };

    let mut items = rows_items(
        rows,
        &settings,
        onpress,
        onpress_shifted,
        cursor_id.as_deref(),
        section_label(frame.section),
    );

    let mut body: Vec<SettingsCardBlock> = Vec::new();
    if let Some(routes) = routes.as_ref() {
        for route in routes {
            let id = entry_id::route(&route.library);
            let entry = SettingsEntryData::new(id.clone(), route.name.clone(), onpress)
                .trailing(
                    route
                        .endpoint
                        .clone()
                        .unwrap_or_else(|| "Automatic".to_owned()),
                )
                .cursor(cursor_id.as_deref() == Some(id.as_str()));
            body.push(SettingsCardBlock::Entry(SettingsEntryAction {
                entry,
                action: None,
            }));
        }
        if let Some(library) = selected.as_ref() {
            let clear_id = entry_id::route_clear(library);
            body.push(SettingsCardBlock::Entry(SettingsEntryAction {
                entry: SettingsEntryData::new(clear_id.clone(), "Automatic", onpress)
                    .indent(true)
                    .cursor(cursor_id.as_deref() == Some(clear_id.as_str())),
                action: None,
            }));
            for device in devices.iter().flatten() {
                let device_id = entry_id::route_device(library, &device.name);
                let entry = SettingsEntryData::new(device_id.clone(), device.name.clone(), onpress)
                    .indent(true)
                    .disabled(device.endpoint.is_none())
                    .cursor(cursor_id.as_deref() == Some(device_id.as_str()));
                let entry = if device.endpoint.is_none() {
                    entry.trailing("Not routable")
                } else {
                    entry
                };
                body.push(SettingsCardBlock::Entry(SettingsEntryAction {
                    entry,
                    action: None,
                }));
            }
        }
    }

    if routes.is_some() {
        items.push(
            SettingsPageItem::card(
                "routes",
                SettingsCardData {
                    title: Some("Library routes".to_owned()),
                    rows: true,
                    body,
                    ..SettingsCardData::default()
                },
            )
            .full_row(),
        );
    }

    rsx! {
        SettingsPage {
            items,
            columns: SettingsPageColumns::Two,
            attrs: vec![Attribute::new("data-settings-library", "", None, false)],
        }
    }
}
