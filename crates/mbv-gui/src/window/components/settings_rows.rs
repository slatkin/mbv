//! The F2-row sections (`replace-tauri-with-blitz` task 8.3, the port of
//! `SettingsRows`; add-gui-settings-screen design D9, D13): Playback,
//! Display, Session, Queue, Mpv, and Actions — each row's label, its value,
//! and the way it is edited, painted with the shared Settings parts.
//!
//! A toggle row is a switch, a pick row is a pick button with its value
//! menu, a cycle row is a button carrying the value it steps, an action row
//! is a button, and an info row is its value text with no control. A choice
//! list is a checkbox-grid card whose Apply runs the row's own Apply entry,
//! so the grid and the keyboard share one effect. The cards sit in the
//! canvas's two-column grid, which leaves a single-card section (mpv) inside
//! the canvas's 560 px.
//!
//! The Library section reuses this component for its choice rows: the
//! content's rows paint whichever kind the frame carried, and the section's
//! full entry list keeps the cursor index the screen's own.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::rows::{GuiSettingRow, GuiSettingRowKind};
use crate::window::components::control::button::Button;
use crate::window::components::control::pick_button::PickButton;
use crate::window::components::control::switch::Switch;
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::components::settings_card::SettingsCard;
use crate::window::components::settings_checkbox_grid::{CheckboxOption, SettingsCheckboxGrid};
use crate::window::components::settings_row::SettingsRow;
use crate::window::components::settings_screen::{
    SETTINGS_PANES_GRID_STYLE, SettingsPaneScaffold, section_label, settings_pane,
};
use crate::window::settings::entries::entry_id;
use crate::window::settings::pick_menu::pick_value_label;
use crate::window::settings::state::SettingsState;

/// The one rows pane.
#[component]
pub fn SettingsRows() -> Element {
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
    let rows = content_rows(&frame.content);
    let label = section_label(frame.section);

    // The rows one card holds as setting rows: a toggle, a cycle, a pick, or
    // an info row; the action rows, which the canvas paints as buttons; and
    // the choice-list rows, one checkbox-grid card each.
    let setting_rows: Vec<&GuiSettingRow> = rows
        .iter()
        .filter(|row| {
            matches!(
                row.kind,
                GuiSettingRowKind::Toggle
                    | GuiSettingRowKind::Cycle
                    | GuiSettingRowKind::Pick
                    | GuiSettingRowKind::Info
            )
        })
        .collect();
    let action_rows: Vec<&GuiSettingRow> = rows
        .iter()
        .filter(|row| row.kind == GuiSettingRowKind::Action)
        .collect();
    let choice_rows: Vec<&GuiSettingRow> = rows
        .iter()
        .filter(|row| row.kind == GuiSettingRowKind::ChoiceList)
        .collect();

    rsx! {
        div {
            class: "grid",
            style: SETTINGS_PANES_GRID_STYLE,
            "data-settings-rows": "",
            if !setting_rows.is_empty() {
                SettingsCard {
                    label: Some(label.to_owned()),
                    rows: true,
                    for (index, row) in setting_rows.iter().enumerate() {
                        {
                            let id = entry_id::setting(&row.key);
                            let row_cursor = cursor_id.as_deref() == Some(id.as_str());
                            let switch_press = onpress;
                            let pick_press = onpress;
                            let cycle_press = onpress;
                            let switch_id = id.clone();
                            let pick_id = id.clone();
                            let cycle_id = id.clone();
                            rsx! {
                                SettingsRow {
                                    label: row.label.clone(),
                                    divider: index < setting_rows.len() - 1,
                                    cursor: row_cursor,
                                    if row.kind == GuiSettingRowKind::Toggle {
                                        Switch {
                                            label: row.label.clone(),
                                            checked: row.flag.unwrap_or(false),
                                            onpress: Callback::new(move |()| switch_press.call(switch_id.clone())),
                                            // The row's own marker: the markup the
                                            // screen's tests read the toggle by.
                                            attrs: vec![Attribute::new(
                                                "data-settings-switch",
                                                "",
                                                None,
                                                false,
                                            )],
                                        }
                                    } else if row.kind == GuiSettingRowKind::Info {
                                        span {
                                            "data-settings-info": "{row.key}",
                                            style: "color: var(--canvas-dim);",
                                            "{row.value}"
                                        }
                                    } else if row.kind == GuiSettingRowKind::Pick {
                                        PickRow {
                                            setting: row.key.clone(),
                                            label: row.label.clone(),
                                            value: row.value.clone(),
                                            onpress: Callback::new(move |()| pick_press.call(pick_id.clone())),
                                        }
                                    } else {
                                        Button {
                                            label: row.value.clone(),
                                            onpress: Some(Callback::new(move |()| cycle_press.call(cycle_id.clone()))),
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if !action_rows.is_empty() {
                SettingsCard {
                    label: Some(label.to_owned()),
                    div {
                        class: "flex flex-wrap",
                        style: "gap: 8px;",
                        for row in &action_rows {
                            {
                                let action_press = onpress;
                                let action_id = entry_id::setting(&row.key);
                                rsx! {
                                    Button {
                                        label: row.label.clone(),
                                        onpress: Some(Callback::new(move |()| action_press.call(action_id.clone()))),
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for row in &choice_rows {
                {
                    let options = row
                        .choices
                        .iter()
                        .flatten()
                        .map(|choice| CheckboxOption {
                            id: choice.id.clone(),
                            label: choice.label.clone(),
                        })
                        .collect();
                    let selected = settings.marked_choices(&row.key, row.choices.as_deref());
                    rsx! {
                        SettingsCheckboxGrid {
                            key: "{row.key}",
                            title: row.label.clone(),
                            row_key: row.key.clone(),
                            options,
                            selected,
                            cursor_id: cursor_id.clone(),
                            onpress: onpress,
                        }
                    }
                }
            }
        }
    }
}

/// The props of a pick row's control.
#[derive(Props, Debug, Clone, PartialEq)]
struct PickRowProps {
    /// The row's setting name, which `setValue` carries back.
    setting: String,
    /// The row's accessible name.
    label: String,
    /// The value the row shows now; the empty value paints as Any.
    value: String,
    /// A press on the control: the row's activation.
    onpress: Callback<()>,
}

/// A pick row: CONTROL BASE's pick button, and the values menu it opens.
///
/// The open menu is this row's, from the Settings pick store: the Settings key
/// router takes its Up, Down, Enter, and Esc while it is open, and one press
/// outside closes it with no send. A press on the control or inside the menu is
/// not an outside press, so both stop it at their own `pointerdown` — the
/// control's stop is its own (it takes the handler as a prop), and the menu
/// wraps its rows in one. Stopping alone would also swallow the screen root's
/// cursor hide, so each handler hides the cursor first (`press_inside`): the
/// behavior is "not an outside press", never "not a press at all".
#[component]
fn PickRow(props: PickRowProps) -> Element {
    let settings = consume_context::<SettingsState>();
    // The open menu, while it is this row's. A read (not a peek), so the
    // control repaints when the router opens or closes the menu; the menu
    // state is one row's values, never a frame.
    let menu = settings
        .pick_menu
        .cloned()
        .filter(|menu| menu.setting == props.setting);
    let cursor = menu.as_ref().map(|menu| menu.cursor);
    let entries: Vec<MenuEntry> = menu
        .as_ref()
        .map(|menu| {
            menu.values
                .iter()
                .enumerate()
                .map(|(index, candidate)| MenuEntry {
                    label: pick_value_label(candidate).to_owned(),
                    flags: cursor_flags(Some(index) == cursor),
                    ..MenuEntry::default()
                })
                .collect()
        })
        .unwrap_or_default();
    let aria = format!("{}: {}", props.label, pick_value_label(&props.value));
    let select = settings.clone();
    let button_press = settings.clone();
    let menu_press = settings.clone();
    let onpress = props.onpress;
    rsx! {
        div {
            class: "relative flex-none",
            "data-settings-pick": "{props.setting}",
            PickButton {
                value: pick_value_label(&props.value).to_owned(),
                label: aria,
                expanded: menu.is_some(),
                onpress,
                onpointerdown: Some(EventHandler::new(move |_| {
                    press_inside(&button_press);
                })),
            }
            if menu.is_some() {
                div {
                    // A press inside the menu selects its entry; it is not an
                    // outside press, so it does not reach the screen root's
                    // close. The cursor hides, as every pointerdown did.
                    onpointerdown: move |event: PointerEvent| {
                        press_inside(&menu_press);
                        event.stop_propagation();
                    },
                    Menu {
                        look: MenuLook::RowActions,
                        placement: PopupPlacement {
                            top: Some("calc(100% + 4px)".to_owned()),
                            right: Some("0".to_owned()),
                            ..PopupPlacement::default()
                        },
                        label: Some(format!("{} values", props.label)),
                        entries: entries.clone(),
                        on_select: Some(Callback::new(move |index: usize| {
                            select.select_pick_value(index);
                        })),
                    }
                }
            }
        }
    }
}

/// The flags one entry carries: the cursor row, and nothing else.
fn cursor_flags(current: bool) -> Vec<MenuFlag> {
    if current {
        vec![MenuFlag::Current]
    } else {
        Vec::new()
    }
}

/// A pointer press inside this row's pick controls (`hideSettingsCursor`): the
/// cursor hide the screen runs on every pointerdown, presses on the pick
/// controls included. The caller stops the press from reaching the screen
/// root's close afterwards.
fn press_inside(settings: &SettingsState) {
    settings.hide_settings_cursor();
}

/// The F2 rows the content carries:
/// a rows content's own rows, or the Library section's choice rows.
fn content_rows(content: &GuiSettingsContent) -> &[GuiSettingRow] {
    match content {
        GuiSettingsContent::Rows { rows } | GuiSettingsContent::Library { rows, .. } => rows,
        _ => &[],
    }
}

#[cfg(test)]
mod tests;
