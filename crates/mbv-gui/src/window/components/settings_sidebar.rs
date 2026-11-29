//! The Settings screen's sidebar (`replace-tauri-with-blitz` task 8.3, the
//! port of `SettingsSidebar`; add-gui-settings-screen design D11,
//! D13's canvas `nav`): the fixed section list at the left window edge.
//! It paints the frame's `sections` in order — a section whose every row the
//! GUI hides never arrives — each with its Lucide icon and its name, the
//! cursor the window content owns, and the open section's row in the accent
//! fill with ink text. A press selects the section, as Enter on the cursor
//! row does; in Mini the sidebar is the pane it replaces. The Back control
//! above the title closes the screen (design D11 *Mouse-centric*), so a user
//! can leave without a key, as Esc from the sidebar does.
//!
//! the former client sidebar's `scrollIntoView` effect ports as the cursor row's own
//! reveal, which CONTROL BASE's row control runs: Blitz exposes no descendant
//! query, so the row that paints the cursor keeps itself in view (D15).
//!
//! The two pressable rows — Back and a section — are CONTROL BASE's row control
//! (`gui-component-architecture` task 4.13): one press, one hover, and one
//! cursor look serve them, and the section's icon is the row's leading glyph.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsSection;
use crate::bridge::settings::GuiSettingsCommand;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::row::{Row, RowLead, RowLook, RowState};
use crate::window::components::settings_screen::{
    section_label, section_wire, settings_section_view,
};
use crate::window::sections::Sections;
use crate::window::settings::state::{SettingsPane, SettingsState};

/// The one sidebar.
#[component]
pub fn SettingsSidebar() -> Element {
    let sections = consume_context::<Sections>();
    let settings = consume_context::<SettingsState>();
    let Some(view) = settings_section_view(&sections, &settings) else {
        return rsx! {};
    };
    let ui = settings.ui.cloned();
    let press_settings = settings.clone();
    let back_settings = settings;
    rsx! {
        nav {
            class: "flex h-full min-h-0 flex-col",
            style: "background: var(--canvas-queue-column); border-right: 1px solid var(--canvas-border); padding: 20px 12px; gap: 2px;",
            "aria-label": "Settings sections",
            "data-settings-sidebar": "",
            Row {
                label: "Back".to_owned(),
                look: RowLook::Word,
                lead: Some(RowLead::Glyph {
                    glyph: ControlGlyph::Back,
                    spin: false,
                }),
                onpress: Some(Callback::new(move |()| back(&back_settings))),
                attrs: vec![Attribute::new("data-settings-back", "", None, false)],
            }
            div {
                class: "flex flex-none items-baseline",
                style: "padding: 0 12px 14px; font-size: 20px; font-weight: 600; color: var(--canvas-heading);",
                "data-settings-sidebar-title": "",
                "Settings"
            }
            div {
                class: "min-h-0 flex-1 overflow-y-auto",
                for (index, section) in view.frame.sections.iter().enumerate() {
                    {
                        let current = *section == view.frame.section;
                        let cursor = index == ui.sidebar_cursor
                            && ui.pane == SettingsPane::Sidebar
                            && ui.keyboard;
                        let row_settings = press_settings.clone();
                        let pressed_section = *section;
                        rsx! {
                            SidebarRow {
                                key: "{section_wire(pressed_section)}",
                                section: pressed_section,
                                current,
                                cursor,
                                onpress: Callback::new(move |()| press_section(&row_settings, index, pressed_section)),
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One sidebar row.
/// The listing renders one component per row, so the cursor reveal's hooks
/// stay per row: a hook in the loop itself would change the listing
/// component's hook count with the section count.
#[component]
fn SidebarRow(
    section: GuiSettingsSection,
    current: bool,
    cursor: bool,
    onpress: Callback<()>,
) -> Element {
    let mut attrs = vec![Attribute::new(
        "data-settings-section",
        section_wire(section),
        None,
        false,
    )];
    if current {
        attrs.push(Attribute::new("aria-current", "page", None, false));
    }
    if cursor {
        attrs.push(Attribute::new("data-settings-cursor", "", None, false));
    }
    rsx! {
        Row {
            label: section_label(section),
            look: RowLook::Nav,
            lead: Some(RowLead::Glyph {
                glyph: ControlGlyph::SettingsSection(section),
                spin: false,
            }),
            state: RowState { current, cursor },
            onpress: Some(onpress),
            attrs,
        }
    }
}

/// A press on a section row: the cursor
/// takes the row and the keyboard takes the sidebar, then the open command
/// the Enter key sends moves the keyboard to the content — in Mini the
/// content is what then shows (the spec's *Narrow window* requirement).
fn press_section(settings: &SettingsState, index: usize, section: GuiSettingsSection) {
    let mut ui = settings.ui;
    ui.with_mut(|ui| {
        ui.pane = SettingsPane::Sidebar;
        ui.sidebar_cursor = index;
    });
    settings.select_settings_section(section);
}

/// Back closes the screen, as Esc from the sidebar does (the spec's *A Back
/// control in the sidebar closes the screen*).
fn back(settings: &SettingsState) {
    settings.link.settings(GuiSettingsCommand::Close);
}

#[cfg(test)]
mod tests;
