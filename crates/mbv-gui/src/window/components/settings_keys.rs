//! The Keys section (`replace-tauri-with-blitz` task 8.4, the port of
//! `SettingsKeys`; add-gui-settings-screen design D9, D13;
//! `gui-component-architecture` task 4.13's composites): the configured prefix
//! chord and one card for each action group, every card holding compact rows of
//! buttons. Each action row shows the effective router chords, its
//! prefix-namespace chord where one is assigned, and the changed-from-default
//! mark. Each chord is its own capture target: activating it arms the capture,
//! and the next press is the candidate chord. The frame's last refusal paints
//! under the edited row.
//!
//! The rows are SETTINGS ROW rows in its compact look and the refusals are its
//! notice lines; this component keeps the frame, the capture, and the press.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::keys::{GuiSettingsKeyRefusal, GuiSettingsKeyRow};
use crate::window::components::control::button::ButtonKind;
use crate::window::components::settings_row::{
    SettingsCard, SettingsCardBlock, SettingsCardData, SettingsInk, SettingsNotice,
    SettingsRowButton, SettingsRowData, SettingsRowLook, SettingsRowSlot, SettingsRowWord,
};
use crate::window::components::settings_screen::{
    SETTINGS_PANES_GRID_STYLE, SettingsPaneScaffold, settings_pane,
};
use crate::window::settings::entries::entry_id;
use crate::window::settings::state::Capture;

/// The one Keys pane.
#[component]
pub fn SettingsKeys() -> Element {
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
    let GuiSettingsContent::Keys {
        prefix,
        rows,
        refusal,
    } = &frame.content
    else {
        return rsx! {};
    };

    let capture = settings.ui.cloned().capture;

    // The rows grouped into one card per section, in the frame's order (the
    // the former client `groups` derived).
    let mut groups: Vec<(&str, Vec<&GuiSettingsKeyRow>)> = Vec::new();
    for row in rows {
        match groups.last_mut() {
            Some((section, group)) if *section == row.section.as_str() => group.push(row),
            _ => groups.push((row.section.as_str(), vec![row])),
        }
    }

    // The prefix chord's own row: its capture target and its clear control.
    let mut prefix_rows = Vec::new();
    {
        let target_id = entry_id::key_target("prefix");
        let chord = SettingsRowSlot::Button(
            SettingsRowButton::new(
                target_text(
                    capture.as_ref(),
                    "prefix",
                    prefix.as_deref().unwrap_or("none"),
                ),
                ButtonKind::Chord,
                Callback::new({
                    let id = target_id.clone();
                    move |()| onpress.call(id.clone())
                }),
            )
            .cursor(cursor_id.as_deref() == Some(target_id.as_str()))
            .attrs(vec![Attribute::new(
                "data-settings-entry",
                target_id,
                None,
                false,
            )]),
        );
        let mut row = SettingsRowData::new("Assigned")
            .look(SettingsRowLook::Key)
            .divider(false)
            .attrs(vec![Attribute::new(
                "data-settings-key-row",
                "prefix",
                None,
                false,
            )])
            .slot(chord);
        if prefix.is_some() {
            let clear_id = entry_id::key_clear("prefix");
            row = row.slot(SettingsRowSlot::Button(
                SettingsRowButton::new(
                    "✕",
                    ButtonKind::Destructive,
                    Callback::new({
                        let id = clear_id.clone();
                        move |()| onpress.call(id.clone())
                    }),
                )
                .cursor(cursor_id.as_deref() == Some(clear_id.as_str()))
                .attrs(vec![
                    Attribute::new("data-settings-entry", clear_id, None, false),
                    Attribute::new("aria-label", "Clear the prefix chord", None, false),
                ]),
            ));
        }
        prefix_rows.push(SettingsCardBlock::Row(row));
        if let Some(notice) = refusal_line(refusal.as_ref(), "prefix") {
            prefix_rows.push(notice);
        }
    }

    rsx! {
        div {
            class: "grid",
            style: SETTINGS_PANES_GRID_STYLE,
            "data-settings-keys": "",
            SettingsCard {
                data: SettingsCardData {
                    title: Some("Prefix chord".to_owned()),
                    rows: true,
                    body: prefix_rows,
                    ..SettingsCardData::default()
                },
            }
            for (group_section, group_rows) in &groups {
                {
                    let mut body = Vec::new();
                    for row in group_rows {
                        body.push(SettingsCardBlock::Row(key_row(
                            row,
                            capture.as_ref(),
                            cursor_id.as_deref(),
                            onpress,
                        )));
                        if let Some(notice) = refusal_line(refusal.as_ref(), &row.id) {
                            body.push(notice);
                        }
                    }
                    rsx! {
                        SettingsCard {
                            key: "{group_section}",
                            data: SettingsCardData {
                                title: Some((*group_section).to_owned()),
                                rows: true,
                                body,
                                ..SettingsCardData::default()
                            },
                        }
                    }
                }
            }
        }
    }
}

/// One action row: its label, its chords, and its reset and clear controls.
fn key_row(
    row: &GuiSettingsKeyRow,
    capture: Option<&Capture>,
    cursor_id: Option<&str>,
    onpress: Callback<String>,
) -> SettingsRowData {
    let label = if row.changed {
        format!("{} *", row.label)
    } else {
        row.label.clone()
    };
    let mut data = SettingsRowData::new(label)
        .look(SettingsRowLook::Key)
        .divider(false)
        .attrs(vec![Attribute::new(
            "data-settings-key-row",
            row.id.clone(),
            None,
            false,
        )]);
    if row.changed {
        data = data.ink(SettingsInk::Accent);
    }
    data = data.slot(key_chord(row, capture, cursor_id, onpress));
    if row.prefix_addressable {
        data = data.slot(prefix_chord(row, capture, cursor_id, onpress));
    }
    if row.changed {
        data = data.slot(reset_word(row, cursor_id, onpress));
    }
    if row.prefix_chord.is_some() {
        data = data.slot(clear_button(row, cursor_id, onpress));
    }
    data
}

/// A row's chord capture target.
fn key_chord(
    row: &GuiSettingsKeyRow,
    capture: Option<&Capture>,
    cursor_id: Option<&str>,
    onpress: Callback<String>,
) -> SettingsRowSlot {
    let id = entry_id::key_target(&row.id);
    SettingsRowSlot::Button(
        SettingsRowButton::new(
            target_text(capture, &row.id, &row.chords.join(" ")),
            ButtonKind::Chord,
            Callback::new({
                let id = id.clone();
                move |()| onpress.call(id.clone())
            }),
        )
        .cursor(cursor_id == Some(id.as_str()))
        .attrs(vec![Attribute::new("data-settings-entry", id, None, false)]),
    )
}

/// A row's prefix-namespace capture target.
fn prefix_chord(
    row: &GuiSettingsKeyRow,
    capture: Option<&Capture>,
    cursor_id: Option<&str>,
    onpress: Callback<String>,
) -> SettingsRowSlot {
    let id = entry_id::key_target(&format!("prefix:{}", row.id));
    SettingsRowSlot::Button(
        SettingsRowButton::new(
            target_text(
                capture,
                &format!("prefix:{}", row.id),
                row.prefix_chord.as_deref().unwrap_or("—"),
            ),
            ButtonKind::Chord,
            Callback::new({
                let id = id.clone();
                move |()| onpress.call(id.clone())
            }),
        )
        .cursor(cursor_id == Some(id.as_str()))
        .attrs(vec![Attribute::new("data-settings-entry", id, None, false)]),
    )
}

/// A changed row's reset to its default.
fn reset_word(
    row: &GuiSettingsKeyRow,
    cursor_id: Option<&str>,
    onpress: Callback<String>,
) -> SettingsRowSlot {
    let id = entry_id::key_reset(&row.id);
    SettingsRowSlot::Word(
        SettingsRowWord::new(
            "↺",
            Callback::new({
                let id = id.clone();
                move |()| onpress.call(id.clone())
            }),
        )
        .cursor(cursor_id == Some(id.as_str()))
        .attrs(vec![
            Attribute::new("data-settings-entry", id, None, false),
            Attribute::new(
                "aria-label",
                format!("Reset {} to its default", row.label),
                None,
                false,
            ),
        ]),
    )
}

/// A row's clear control for its prefix chord.
fn clear_button(
    row: &GuiSettingsKeyRow,
    cursor_id: Option<&str>,
    onpress: Callback<String>,
) -> SettingsRowSlot {
    let id = entry_id::key_clear(&format!("prefix:{}", row.id));
    SettingsRowSlot::Button(
        SettingsRowButton::new(
            "✕",
            ButtonKind::Destructive,
            Callback::new({
                let id = id.clone();
                move |()| onpress.call(id.clone())
            }),
        )
        .cursor(cursor_id == Some(id.as_str()))
        .attrs(vec![
            Attribute::new("data-settings-entry", id, None, false),
            Attribute::new(
                "aria-label",
                format!("Clear {}'s prefix chord", row.label),
                None,
                false,
            ),
        ]),
    )
}

/// The capture target's painted text (`SettingsKeys`'s
/// `targetText`): "press a key" while its capture waits, the assigned chords
/// otherwise.
fn target_text(capture: Option<&Capture>, target: &str, chords: &str) -> String {
    if capture.is_some_and(|capture| capture.target == target) {
        "press a key…".to_owned()
    } else {
        chords.to_owned()
    }
}

/// The frame's last refusal under the edited row: the refusal text paints only
/// on the row it names.
fn refusal_line(
    refusal: Option<&GuiSettingsKeyRefusal>,
    action: &str,
) -> Option<SettingsCardBlock> {
    refusal
        .filter(|refusal| refusal.action == action)
        .map(|refusal| {
            SettingsCardBlock::Notice(
                SettingsNotice::new(refusal.text.clone(), SettingsInk::Destructive)
                    .foot()
                    .attrs(vec![Attribute::new(
                        "data-settings-key-refusal",
                        "",
                        None,
                        false,
                    )]),
            )
        })
}
