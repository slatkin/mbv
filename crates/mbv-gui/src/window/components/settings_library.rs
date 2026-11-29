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
//! component keeps the frame and the press.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::window::components::settings_row::{
    SettingsCard, SettingsCardBlock, SettingsCardData, SettingsEntryAction, SettingsEntryData,
};
use crate::window::components::settings_rows::SettingsRows;
use crate::window::components::settings_screen::{SettingsPaneScaffold, settings_pane};
use crate::window::settings::entries::entry_id;

/// The one Library pane.
#[component]
pub fn SettingsLibrary() -> Element {
    let Some(SettingsPaneScaffold {
        frame,
        onpress,
        cursor_id,
        ..
    }) = settings_pane()
    else {
        return rsx! {};
    };
    let GuiSettingsContent::Library {
        routes,
        selected,
        devices,
        ..
    } = &frame.content
    else {
        return rsx! {};
    };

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

    rsx! {
        div {
            class: "flex flex-col",
            style: "gap: 20px;",
            "data-settings-library": "",
            SettingsRows {}
            if routes.is_some() {
                SettingsCard {
                    data: SettingsCardData {
                        title: Some("Library routes".to_owned()),
                        rows: true,
                        body,
                        ..SettingsCardData::default()
                    },
                }
            }
        }
    }
}
