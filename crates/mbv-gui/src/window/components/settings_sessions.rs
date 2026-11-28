//! The Sessions section (`replace-tauri-with-blitz` task 8.4, the port of
//! `SettingsSessions`; add-gui-settings-screen design D9, D13;
//! `gui-component-architecture` task 4.13's composites): the same playback
//! targets the header's chooser lists, each marked while it is the Owner's
//! attached output, in a card of 36 px rows. Selecting one sends `selectTarget`
//! — the chooser's own path — and the screen stays open.
//!
//! The rows are SETTINGS ROW entry data; this component keeps the frame and the
//! press.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::settings_row::{
    SettingsCard, SettingsCardBlock, SettingsCardData, SettingsEntryAction, SettingsEntryData,
    SettingsEntryLead,
};
use crate::window::components::settings_screen::{
    SETTINGS_PANES_GRID_STYLE, SettingsPaneScaffold, settings_pane,
};
use crate::window::settings::entries::entry_id;

/// The one Sessions pane.
#[component]
pub fn SettingsSessions() -> Element {
    let Some(SettingsPaneScaffold {
        frame,
        onpress,
        cursor_id,
        ..
    }) = settings_pane()
    else {
        return rsx! {};
    };
    let GuiSettingsContent::Sessions {
        targets,
        refreshing,
    } = &frame.content
    else {
        return rsx! {};
    };
    let refreshing = *refreshing;

    let mut body: Vec<SettingsCardBlock> = targets
        .iter()
        .enumerate()
        .map(|(index, target)| {
            let id = entry_id::target(index);
            let entry = SettingsEntryData::new(id.clone(), target.label.clone(), onpress)
                .cursor(cursor_id.as_deref() == Some(id.as_str()));
            let entry = if target.is_active {
                entry.trailing("● Active")
            } else {
                entry
            };
            SettingsCardBlock::Entry(SettingsEntryAction {
                entry,
                action: None,
            })
        })
        .collect();
    // The Refresh control: the Sessions section's own row, below the targets.
    // It sends the header chooser's Refresh command, so a press starts one
    // discovery; while one runs the label says so and the glyph spins.
    let refresh_id = entry_id::targets_refresh();
    body.push(SettingsCardBlock::Entry(SettingsEntryAction {
        entry: SettingsEntryData::new(
            refresh_id.clone(),
            if refreshing {
                "Refreshing…"
            } else {
                "Refresh"
            },
            onpress,
        )
        .leading(SettingsEntryLead {
            glyph: ControlGlyph::RefreshTargets,
            spin: refreshing,
        })
        .cursor(cursor_id.as_deref() == Some(refresh_id.as_str())),
        action: None,
    }));

    rsx! {
        div {
            class: "grid",
            style: SETTINGS_PANES_GRID_STYLE,
            "data-settings-sessions": "",
            SettingsCard {
                data: SettingsCardData {
                    title: Some("Playback targets".to_owned()),
                    rows: true,
                    body,
                    ..SettingsCardData::default()
                },
            }
        }
    }
}
