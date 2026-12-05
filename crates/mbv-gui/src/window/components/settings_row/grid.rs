//! The Settings checkbox grid (`replace-tauri-with-blitz` task 8.2, the port of
//! `SettingsCheckboxGrid`; `gui-component-architecture` design D1, D2): the
//! canvas My languages card — three columns of 36 px choice boxes over a count
//! header, closed by the Apply primary button. A checked box paints the success
//! fill and border, and its box carries the check mark.
//!
//! The grid is a card of [`SettingsChoices`]: the marks are the window's, not
//! this card's — `selected` is the store's held marks (or the frame's
//! selection) — and a press on a box or on Apply runs its entry's activation
//! through `onpress`, the same one the keyboard runs (design D11). The content
//! cursor paints on the box or the Apply it rests on.

use dioxus_native::prelude::*;

use crate::window::components::control::button::ButtonKind;
use crate::window::components::settings_row::card::{
    SettingsActionData, SettingsCard, SettingsCardBlock, SettingsCardCount, SettingsCardData,
    SettingsCardTrail, SettingsChoice, SettingsChoices,
};
use crate::window::settings::entries::entry_id;

/// One box of the grid: the value the apply sends back and the label it paints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckboxOption {
    /// The value the apply sends back.
    pub id: String,
    /// The box's label.
    pub label: String,
}

/// One checkbox grid, as data: its heading, its boxes, the ids the window
/// marks, and the press on a box or on Apply.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsGridData {
    /// The card's heading: the section's name for the list.
    pub title: String,
    /// The row's setting name, which names each box's and Apply's entry.
    pub row_key: String,
    /// The boxes, in paint order: `id` is the value the apply sends back.
    pub options: Vec<CheckboxOption>,
    /// The ids the window marks.
    pub selected: Vec<String>,
    /// The entry id the content cursor rests on, or `None` while the sidebar
    /// holds the keyboard.
    pub cursor_id: Option<String>,
    /// A press on a box or on Apply: the entry's id.
    pub onpress: Callback<String>,
}

/// The props of the grid.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct SettingsCheckboxGridProps {
    /// The grid's content.
    pub data: SettingsGridData,
}

/// The one checkbox grid.
#[component]
pub fn SettingsCheckboxGrid(props: SettingsCheckboxGridProps) -> Element {
    let SettingsGridData {
        title,
        row_key,
        options,
        selected,
        cursor_id,
        onpress,
    } = props.data;
    let apply_id = entry_id::choices_apply(&row_key);
    let count = selected.len();
    let choices = options
        .iter()
        .map(|option| {
            let id = entry_id::choice(&row_key, &option.id);
            let press_id = id.clone();
            SettingsChoice {
                value: option.id.clone(),
                entry: id.clone(),
                label: option.label.clone(),
                checked: selected.contains(&option.id),
                cursor: cursor_id.as_deref() == Some(id.as_str()),
                onpress: Callback::new(move |()| onpress.call(press_id.clone())),
            }
        })
        .collect();
    let press_apply = apply_id.clone();
    let apply = SettingsActionData::new(
        "Apply",
        ButtonKind::Primary,
        Callback::new(move |()| onpress.call(press_apply.clone())),
    )
    .cursor(cursor_id.as_deref() == Some(apply_id.as_str()))
    // The screen's markers, which its tests read the button by.
    .attrs(vec![
        Attribute::new("data-settings-entry", apply_id, None, false),
        Attribute::new(
            "data-settings-button",
            ButtonKind::Primary.name(),
            None,
            false,
        ),
    ]);
    rsx! {
        SettingsCard {
            data: SettingsCardData {
                title: Some(title),
                trail: Some(SettingsCardTrail::Count(SettingsCardCount::new(format!(
                    "{count} selected"
                )))),
                body: vec![SettingsCardBlock::Choices(SettingsChoices { choices, apply })],
                ..SettingsCardData::default()
            },
        }
    }
}
