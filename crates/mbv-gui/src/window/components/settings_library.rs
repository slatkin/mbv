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
//! The icon card follows (`add-miniview-navigation-rail` design D6): each
//! presented library with its icon before its label, and, while its row's list
//! is open, Automatic and then every icon choice in place — the card opens a
//! library's choices as the routes card opens a library's devices, and the
//! open row is window state.
//!
//! The rows are SETTINGS ROW entry data and the choice rows its grid; this
//! component keeps the frame and the press. The rows items come from
//! `settings_rows::rows_items` — the same function the Playback and Display
//! panes paint — so this page paints no second copy of them, and the routes
//! card takes a row of its own under them (change `per-source-settings-pages`,
//! design D10).

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::library::GuiSettingsLibraryIcon;
use crate::gui_core::GuiLibraryIcon;
use crate::window::components::control::glyph::ControlGlyph;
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
        icons,
    } = &frame.content
    else {
        return rsx! {};
    };
    let open_icons = settings.ui.cloned().open_library_icons;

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

    // The icon card (`add-miniview-navigation-rail` design D6): every presented
    // library with its icon before its label, then — while its own list is open
    // — Automatic and every icon choice in place, the current one marked.
    let mut icon_body: Vec<SettingsCardBlock> = Vec::new();
    for entry in icons {
        let id = entry_id::library_icon(&entry.library);
        let row = SettingsEntryData::new(id.clone(), entry.label.clone(), onpress)
            .glyph(ControlGlyph::Library(entry.icon))
            .cursor(cursor_id.as_deref() == Some(id.as_str()));
        icon_body.push(SettingsCardBlock::Entry(SettingsEntryAction {
            entry: row,
            action: None,
        }));
        if open_icons.as_deref() != Some(entry.library.as_str()) {
            continue;
        }
        icon_body.push(icon_choice_row(None, entry, onpress, cursor_id.as_deref()));
        icon_body.extend(
            GuiLibraryIcon::ALL
                .iter()
                .map(|icon| icon_choice_row(Some(*icon), entry, onpress, cursor_id.as_deref())),
        );
    }

    if !icons.is_empty() {
        items.push(
            SettingsPageItem::card(
                "icons",
                SettingsCardData {
                    title: Some("Library icons".to_owned()),
                    rows: true,
                    body: icon_body,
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

/// One choice of `library`'s open icon list (`add-miniview-navigation-rail`
/// design D6): the icon's glyph and its name — the key text Settings saves,
/// which the row also names itself with, as the window's icon buttons do — or
/// Automatic's text alone, marked while the library shows that choice.
fn icon_choice_row(
    icon: Option<GuiLibraryIcon>,
    library: &GuiSettingsLibraryIcon,
    onpress: Callback<String>,
    cursor_id: Option<&str>,
) -> SettingsCardBlock {
    let id = entry_id::library_icon_choice(&library.library, icon.map(GuiLibraryIcon::key));
    let current = if library.saved {
        Some(library.icon) == icon
    } else {
        icon.is_none()
    };
    let label = icon.map_or_else(|| "Automatic".to_owned(), |icon| icon.key().to_owned());
    let mut row = SettingsEntryData::new(id.clone(), label, onpress)
        .indent(true)
        .marked(current)
        .cursor(cursor_id == Some(id.as_str()));
    if let Some(icon) = icon {
        row = row.glyph(ControlGlyph::Library(icon)).attrs(vec![
            Attribute::new("aria-label", icon.key(), None, false),
            Attribute::new("data-tooltip", icon.key(), None, false),
        ]);
    }
    SettingsCardBlock::Entry(SettingsEntryAction {
        entry: row,
        action: None,
    })
}
