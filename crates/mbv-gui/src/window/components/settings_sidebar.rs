//! The Settings screen's sidebar (`replace-tauri-with-blitz` task 8.3, the
//! port of `SettingsSidebar`; add-gui-settings-screen design D11,
//! D13's canvas `nav`): the fixed section list at the left window edge.
//! It paints the frame's `sections` in order — a section whose every row the
//! GUI hides never arrives — each with its name, the cursor the window content
//! owns, and the open section's row in the selected fill with the heading ink.
//! The names are text only (the Sources mockup, 2026-12-02): a section paints no
//! icon. A press selects the section, as Enter on the cursor row does; in Mini
//! the sidebar is the pane it replaces. The Back control above the list closes
//! the screen (design D11 *Mouse-centric*), so a user can leave without a key,
//! as Esc from the sidebar does.
//!
//! the former client sidebar's `scrollIntoView` effect ports as the cursor row's own
//! reveal, which CONTROL BASE's row control runs: Blitz exposes no descendant
//! query, so the row that paints the cursor keeps itself in view (D15).
//!
//! The Services heading is a group header (change `per-source-settings-pages`,
//! design D3, D6): a non-selectable heading the sidebar paints over the four
//! Service pages, which follow it in the frame's slot list and paint indented
//! under it (`data-settings-section-parent` names the group). The heading
//! takes no press and carries no cursor: selection and the cursor walk one
//! flat list of the selectable rows, and the child rows read as the heading's
//! children. The Feeds and Snapcast pages are children only: no top-level row
//! names either.
//!
//! The two pressable rows — Back and a section — are CONTROL BASE's row control
//! (`gui-component-architecture` task 4.13): one press, one hover, and one
//! cursor look serve them, and the section's icon is the row's leading glyph.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsSection;
use crate::bridge::settings::GuiSettingsCommand;
use crate::window::components::control::row::{Row, RowLook, RowState};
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
                label: "‹ Back".to_owned(),
                look: RowLook::Word,
                onpress: Some(Callback::new(move |()| back(&back_settings))),
                attrs: vec![Attribute::new("data-settings-back", "", None, false)],
            }
            div { style: "height: 12px;" }
            div {
                class: "min-h-0 flex-1 overflow-y-auto",
                // The Services heading paints before the group's child rows,
                // which the frame lists first: it is not a slot, so the cursor
                // and the press never reach it (design D3).
                if view
                    .frame
                    .sections
                    .first()
                    .is_some_and(|slot| slot.parent == Some(GuiSettingsSection::Services))
                {
                    div {
                        class: "settings-sidebar-header",
                        style: "padding: 10px 8px 4px; font-size: 12px; font-weight: 600; letter-spacing: 0.08em; text-transform: uppercase; color: var(--muted-foreground); user-select: none;",
                        "data-settings-group-header": "services",
                        {section_label(GuiSettingsSection::Services)}
                    }
                }
                for (index, slot) in view.frame.sections.iter().enumerate() {
                    {
                        let current = slot.section == view.frame.section;
                        let cursor = index == ui.sidebar_cursor
                            && ui.pane == SettingsPane::Sidebar
                            && ui.keyboard;
                        let row_settings = press_settings.clone();
                        let pressed_section = slot.section;
                        let enabled = slot.enabled;
                        let parent = slot.parent;
                        rsx! {
                            SidebarRow {
                                key: "{section_wire(pressed_section)}",
                                section: pressed_section,
                                current,
                                cursor,
                                enabled,
                                parent,
                                onpress: Callback::new(move |()| press_section(&row_settings, index, pressed_section, enabled)),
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
    /// Whether the section's content exists: a section the app has not set
    /// up paints greyed and takes no press (design D3).
    enabled: bool,
    /// The section this row nests under, `None` for a top-level row: a child
    /// row paints indented under its group's row (change
    /// `per-source-settings-pages`, design D3, D6).
    parent: Option<GuiSettingsSection>,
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
    if let Some(parent) = parent {
        attrs.push(Attribute::new(
            "data-settings-section-parent",
            section_wire(parent),
            None,
            false,
        ));
    }
    rsx! {
        Row {
            label: section_label(section),
            look: RowLook::Nav,
            state: RowState { current, cursor },
            disabled: !enabled,
            indent: parent.is_some(),
            onpress: enabled.then_some(onpress),
            attrs,
        }
    }
}

/// A press on a section row: the cursor
/// takes the row and the keyboard takes the sidebar, then the open command
/// the Enter key sends moves the keyboard to the content — in Mini the
/// content is what then shows (the spec's *Narrow window* requirement). A
/// disabled section takes no press: its content does not exist yet.
fn press_section(
    settings: &SettingsState,
    index: usize,
    section: GuiSettingsSection,
    enabled: bool,
) {
    if !enabled {
        return;
    }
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
