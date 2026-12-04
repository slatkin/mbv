//! The F2-row sections (`replace-tauri-with-blitz` task 8.3, the port of
//! `SettingsRows`; add-gui-settings-screen design D9, D13; `gui-component-
//! architecture` task 4.13): Playback, Display, Session, Queue, Mpv, and Actions
//! — each row's label, its value, and the way it is edited, painted as SETTINGS
//! ROW data.
//!
//! A toggle row's trailing slot is a switch, a pick row's is a pick button with
//! its values menu, a cycle row's is the button carrying the value it steps, an
//! action row is a button, and an info row is its value text with no control. A
//! choice list is a checkbox-grid card whose Apply runs the row's own Apply
//! entry, so the grid and the keyboard share one effect. The cards sit in the
//! canvas's two-column grid, which leaves a single-card section inside the
//! canvas's 560 px.
//!
//! The Library section reuses this component for its choice rows: the content's
//! rows paint whichever kind the frame carried, and the section's full entry
//! list keeps the cursor index the screen's own (design D11). This component
//! keeps the stores and the acts; the row, the card, and the grid paint the
//! facts it hands them.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::rows::{GuiSettingRow, GuiSettingRowKind};
use crate::window::components::control::button::ButtonKind;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag};
use crate::window::components::settings_row::{
    CheckboxOption, SettingsActionData, SettingsCard, SettingsCardBlock, SettingsCardData,
    SettingsCheckboxGrid, SettingsInk, SettingsRowButton, SettingsRowData, SettingsRowPick,
    SettingsRowSlot, SettingsRowSwitch, SettingsRowText,
};
use crate::window::components::settings_screen::{
    SETTINGS_PANES_GRID_STYLE, SettingsPaneScaffold, section_label, settings_pane,
};
use crate::window::settings::entries::{StepDirection, entry_id};
use crate::window::settings::pick_menu::{PickMenuState, pick_value_label};
use crate::window::settings::state::SettingsState;

/// The one rows pane.
#[component]
pub fn SettingsRows() -> Element {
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
                    | GuiSettingRowKind::Stepper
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

    // The open pick menu, while one is open: the cursor and the values live in
    // one fact, and the row that names the setting paints them.
    let pick_menu = settings.pick_menu.cloned();
    let card_label = label.to_owned();
    let mut setting_body = Vec::new();
    for (index, row) in setting_rows.iter().enumerate() {
        let id = entry_id::setting(&row.key);
        let row_cursor = cursor_id.as_deref() == Some(id.as_str());
        let slots = match row.kind {
            GuiSettingRowKind::Toggle => {
                vec![SettingsRowSlot::Switch(toggle_slot(row, &id, onpress))]
            }
            GuiSettingRowKind::Info => vec![SettingsRowSlot::Text(info_slot(row))],
            GuiSettingRowKind::Pick => vec![SettingsRowSlot::Pick(pick_slot(
                row,
                &id,
                onpress,
                &settings,
                pick_menu.as_ref(),
            ))],
            GuiSettingRowKind::Stepper => stepper_slots(row, cursor_id.as_deref(), onpress_shifted),
            _ => vec![SettingsRowSlot::Button(SettingsRowButton::new(
                row.value.clone(),
                ButtonKind::Secondary,
                Callback::new({
                    let id = id.clone();
                    move |()| onpress.call(id.clone())
                }),
            ))],
        };
        let mut data = SettingsRowData::new(row.label.clone())
            .cursor(row_cursor)
            .divider(index < setting_rows.len() - 1);
        for slot in slots {
            data = data.slot(slot);
        }
        setting_body.push(SettingsCardBlock::Row(data));
    }

    let action_body: Vec<SettingsActionData> = action_rows
        .iter()
        .map(|row| {
            let action_id = entry_id::setting(&row.key);
            SettingsActionData::new(
                row.label.clone(),
                ButtonKind::Secondary,
                Callback::new(move |()| onpress.call(action_id.clone())),
            )
        })
        .collect();

    rsx! {
        div {
            class: "grid",
            style: SETTINGS_PANES_GRID_STYLE,
            "data-settings-rows": "",
            if !setting_body.is_empty() {
                SettingsCard {
                    data: SettingsCardData {
                        label: Some(card_label.clone()),
                        rows: true,
                        body: setting_body,
                        ..SettingsCardData::default()
                    },
                }
            }
            if !action_body.is_empty() {
                SettingsCard {
                    data: SettingsCardData {
                        label: Some(card_label),
                        body: vec![SettingsCardBlock::Actions(action_body)],
                        ..SettingsCardData::default()
                    },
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
                            onpress,
                        }
                    }
                }
            }
        }
    }
}

/// A stepper row's trailing slots (design D9): the minus control, the value,
/// and the plus control. Each control's press reports its Shift state, and its
/// cursor fact is its own entry's.
fn stepper_slots(
    row: &GuiSettingRow,
    cursor_id: Option<&str>,
    onpress: Callback<(String, bool)>,
) -> Vec<SettingsRowSlot> {
    vec![
        SettingsRowSlot::Button(stepper_button(
            row,
            StepDirection::Minus,
            cursor_id,
            onpress,
        )),
        SettingsRowSlot::Text(SettingsRowText::new(
            row.value.clone(),
            SettingsInk::Heading,
        )),
        SettingsRowSlot::Button(stepper_button(row, StepDirection::Plus, cursor_id, onpress)),
    ]
}

/// One stepper control: a block button whose press sends its entry id and the
/// press's Shift state.
fn stepper_button(
    row: &GuiSettingRow,
    direction: StepDirection,
    cursor_id: Option<&str>,
    onpress: Callback<(String, bool)>,
) -> SettingsRowButton {
    let id = entry_id::stepper(&row.key, direction);
    let cursor = cursor_id == Some(id.as_str());
    let name = match direction {
        StepDirection::Minus => "minus",
        StepDirection::Plus => "plus",
    };
    let glyph = match direction {
        StepDirection::Minus => "\u{2212}",
        StepDirection::Plus => "+",
    };
    SettingsRowButton::shifted(
        glyph,
        ButtonKind::Secondary,
        Callback::new(move |shift: bool| onpress.call((id.clone(), shift))),
    )
    .cursor(cursor)
    .attrs(vec![Attribute::new(
        "data-settings-stepper",
        name,
        None,
        false,
    )])
}

/// A toggle row's switch slot.
fn toggle_slot(row: &GuiSettingRow, id: &str, onpress: Callback<String>) -> SettingsRowSwitch {
    let press_id = id.to_owned();
    SettingsRowSwitch {
        label: row.label.clone(),
        checked: row.flag.unwrap_or(false),
        onpress: Callback::new(move |()| onpress.call(press_id.clone())),
        // The row's own marker: the markup the screen's tests read the toggle
        // by.
        attrs: vec![Attribute::new("data-settings-switch", "", None, false)],
    }
}

/// An info row's read-only value slot.
fn info_slot(row: &GuiSettingRow) -> SettingsRowText {
    SettingsRowText::new(row.value.clone(), SettingsInk::Dim).attrs(vec![Attribute::new(
        "data-settings-info",
        row.key.clone(),
        None,
        false,
    )])
}

/// A pick row's pick slot: the value it shows and its values menu.
///
/// The open menu is the row's, from the Settings pick store. It closes on a
/// press outside with no send, and a press on the control or inside the menu is
/// not an outside press: both hide the cursor and stop the press at their own
/// control (`on_inside`), because stopping alone would also swallow the
/// screen root's cursor hide.
fn pick_slot(
    row: &GuiSettingRow,
    id: &str,
    onpress: Callback<String>,
    settings: &SettingsState,
    pick_menu: Option<&PickMenuState>,
) -> SettingsRowPick {
    let menu = pick_menu.filter(|menu| menu.setting == row.key);
    let entries: Vec<MenuEntry> = menu
        .map(|menu| {
            menu.values
                .iter()
                .enumerate()
                .map(|(index, candidate)| MenuEntry {
                    label: pick_value_label(candidate).to_owned(),
                    flags: if Some(index) == Some(menu.cursor) {
                        vec![MenuFlag::Current]
                    } else {
                        Vec::new()
                    },
                    ..MenuEntry::default()
                })
                .collect()
        })
        .unwrap_or_default();
    let press_id = id.to_owned();
    let select = settings.clone();
    let inside = settings.clone();
    SettingsRowPick {
        setting: row.key.clone(),
        label: format!("{}: {}", row.label, pick_value_label(&row.value)),
        value: pick_value_label(&row.value).to_owned(),
        menu_label: format!("{} values", row.label),
        expanded: menu.is_some(),
        cursor: false,
        entries,
        onpress: Callback::new(move |()| onpress.call(press_id.clone())),
        on_select: Callback::new(move |index: usize| select.select_pick_value(index)),
        on_inside: Callback::new(move |()| inside.hide_settings_cursor()),
        attrs: Vec::new(),
    }
}

/// The F2 rows the content carries:
/// a rows content's own rows, or the Library section's choice rows.
fn content_rows(content: &GuiSettingsContent) -> &[GuiSettingRow] {
    match content {
        GuiSettingsContent::Rows { rows } | GuiSettingsContent::Library { rows, .. } => rows,
        _ => &[],
    }
}
