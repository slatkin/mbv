//! The Filesystem Service's page (change `add-filesystem-service`, task 7.5):
//! the Service's card under the page's head — its Enable row, its Add action,
//! the added folders with each one's readable state and its Remove, and the
//! Library layout pick. The Service has no server and no credential, so the
//! page paints no connection form and no Save: the Add opens the desktop
//! portal's folder chooser on a thread of its own, and a pick's choice writes
//! `[filesystem.music]` at once.
//!
//! A disabled Service's page paints the folder list and the layout read-only
//! over the line that names the Enable row where Filesystem turns back on, and
//! offers no Add, no Remove, and no pick (change `per-source-settings-pages`,
//! design D8, which the `service-enablement` delta extends to Filesystem). Its
//! Enable row stays live, so the page that shows the Service off is where the
//! user turns it back on.
//!
//! Every control the enabled page paints is a content entry, in paint order:
//! the Enable row carries `entry_id::service_toggle`, the Add
//! `entry_id::filesystem_add`, each folder's Remove `entry_id::filesystem_remove`,
//! and the layout pick `entry_id::filesystem_layout`. A folder's own row is
//! read-only — its path takes no press, so the row is no cursor stop and its
//! Remove follows it in the entry list.

use dioxus_native::prelude::*;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::filesystem::GuiSettingsFolder;
use crate::bridge::frame::settings::services::GuiServiceEntry;
use crate::window::components::control::button::ButtonKind;
use crate::window::components::settings_row::{
    SettingsActionData, SettingsCardBlock, SettingsCardCount, SettingsCardData, SettingsInk,
    SettingsRowButton, SettingsRowData, SettingsRowPick, SettingsRowSlot, SettingsRowText,
    SettingsWellBlock, SettingsWellData, SettingsWellField, pick_entries,
};
use crate::window::components::settings_screen::{
    SettingsPage, SettingsPageColumns, SettingsPageItem, SettingsPaneScaffold, settings_pane,
};
use crate::window::components::settings_service_pages::{
    ServiceCard, disabled_value, disabled_well, service_card,
};
use crate::window::settings::entries::entry_id;
use crate::window::settings::service_setup::{
    FILESYSTEM_LAYOUT_FIELD, LAYOUTS, layout_choice_index, layout_label,
};
use crate::window::settings::state::{ChoiceMenu, SettingsForm, SettingsState};
use mbv_client_core::forms::{FormFieldRule, Requirement};

/// The Library layout pick's caption, as the page's row paints it and the open
/// menu names itself.
const LAYOUT_CAPTION: &str = "Library layout";

/// The Library name field's `data-settings-field` name.
const NAME_FIELD: &str = "filesystemName";

/// The Library name field's caption.
const NAME_CAPTION: &str = "Library name";

/// The one Filesystem page.
#[component]
pub fn SettingsFilesystem() -> Element {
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
    let GuiSettingsContent::ServiceFilesystem {
        folders,
        enabled,
        layout,
        name,
        ..
    } = &frame.content
    else {
        return rsx! {};
    };
    let data = filesystem_card(
        &settings,
        &frame.content,
        folders,
        *enabled,
        layout,
        name.as_deref(),
        &onpress,
        cursor_id.as_deref(),
    );

    rsx! {
        SettingsPage {
            items: vec![SettingsPageItem::card("service", data)],
            columns: SettingsPageColumns::One,
            attrs: vec![Attribute::new(
                "data-settings-filesystem",
                "",
                None,
                false,
            )],
        }
    }
}

/// The page's Service card (change `per-source-settings-pages`, design D10):
/// its Enable row, then, while the Service is enabled, its Add action, its
/// folder rows, and its Library layout pick — or the read-only list and layout
/// a disabled Service paints. The folder count is the card head's trail.
fn filesystem_card(
    settings: &SettingsState,
    content: &GuiSettingsContent,
    folders: &[GuiSettingsFolder],
    enabled: bool,
    layout: &str,
    name: Option<&str>,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
) -> SettingsCardData {
    let count = folders.len();
    let count_label = format!("{count} folder{}", if count == 1 { "" } else { "s" });
    let body = if enabled {
        let mut blocks = vec![SettingsCardBlock::Actions(vec![add_action(
            onpress, cursor_id,
        )])];
        blocks.extend(
            folders
                .iter()
                .map(|folder| SettingsCardBlock::Row(folder_row(folder, onpress, cursor_id))),
        );
        blocks.push(SettingsCardBlock::Well(name_well(
            settings, content, folders, name,
        )));
        blocks.push(SettingsCardBlock::Row(layout_row(
            settings, layout, cursor_id,
        )));
        blocks
    } else {
        vec![SettingsCardBlock::Well(disabled_well(
            disabled_filesystem_values(folders, layout, name),
            Attribute::new("data-settings-filesystem-inactive", "", None, false),
        ))]
    };
    service_card(ServiceCard {
        entry: GuiServiceEntry::Filesystem,
        enabled,
        body,
        trail: Some(SettingsCardCount::new(count_label)),
        actions: Vec::new(),
        onpress: *onpress,
        cursor_id,
    })
}

/// The page's Add action (spec `gui-settings-screen` *Each Service has its own
/// page under Services*): the folder chooser's press, and the entry the content
/// cursor's Enter on it runs.
fn add_action(onpress: &Callback<String>, cursor_id: Option<&str>) -> SettingsActionData {
    let id = entry_id::filesystem_add();
    SettingsActionData::new(
        "Add folder",
        ButtonKind::Secondary,
        Callback::new({
            let id = id.clone();
            let onpress = *onpress;
            move |()| onpress.call(id.clone())
        }),
    )
    .cursor(cursor_id == Some(id.as_str()))
    .attrs(vec![Attribute::new("data-settings-entry", id, None, false)])
}

/// One added folder's row (spec `gui-settings-screen` *The folder list*): the
/// path, its readable state, and the Remove the content cursor reaches on the
/// button. The row takes no press of its own — a path opens nothing — so the
/// Remove is the row's one control. The row's `Truncate` cuts a long path with
/// mbv's ellipsis.
fn folder_row(
    folder: &GuiSettingsFolder,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
) -> SettingsRowData {
    let id = entry_id::filesystem_remove(&folder.path);
    let remove = SettingsRowButton::new(
        "Remove",
        ButtonKind::Destructive,
        Callback::new({
            let id = id.clone();
            let onpress = *onpress;
            move |()| onpress.call(id.clone())
        }),
    )
    .cursor(cursor_id == Some(id.as_str()))
    .attrs(vec![Attribute::new("data-settings-entry", id, None, false)]);
    SettingsRowData::new(folder.path.clone())
        .divider(false)
        .slot(SettingsRowSlot::Text(SettingsRowText::new(
            folder.state_label(),
            SettingsInk::Muted,
        )))
        .slot(SettingsRowSlot::Button(remove))
}

/// The page's Library layout pick (change `unify-service-setup-lifecycle`,
/// design D9): the two layouts the Emby and Subsonic forms offer, showing the
/// layout in force, with the menu a press on the pick and Enter on its content
/// entry both open. A choice sends `FilesystemLayout`, so the pick writes
/// `[filesystem.music]` at once — the page carries no Save.
fn layout_row(settings: &SettingsState, layout: &str, cursor_id: Option<&str>) -> SettingsRowData {
    let open = settings
        .ui
        .read()
        .choice_menu
        .filter(|menu| menu.field == FILESYSTEM_LAYOUT_FIELD)
        .map(|menu| menu.cursor);
    let chosen = layout_choice_index(layout);
    let id = entry_id::filesystem_layout();
    let toggle = settings.clone();
    let choose = settings.clone();
    let inside = settings.clone();
    SettingsRowData::new(LAYOUT_CAPTION)
        .divider(false)
        .slot(SettingsRowSlot::Pick(SettingsRowPick {
            setting: FILESYSTEM_LAYOUT_FIELD.to_owned(),
            label: LAYOUT_CAPTION.to_owned(),
            value: layout_label(layout).to_owned(),
            menu_label: LAYOUT_CAPTION.to_owned(),
            expanded: open.is_some(),
            cursor: cursor_id == Some(id.as_str()),
            entries: pick_entries(
                LAYOUTS.iter().map(|(_, label)| (*label).to_owned()),
                Some(chosen),
                open,
            ),
            onpress: Callback::new(move |()| {
                toggle.toggle_choice_menu(Some(ChoiceMenu {
                    field: FILESYSTEM_LAYOUT_FIELD,
                    cursor: chosen,
                    entries: LAYOUTS.len(),
                }));
            }),
            on_select: Callback::new(move |index: usize| {
                choose.choose_choice(FILESYSTEM_LAYOUT_FIELD, index);
            }),
            on_inside: Callback::new(move |()| inside.hide_settings_cursor()),
            attrs: vec![
                Attribute::new("data-settings-field", FILESYSTEM_LAYOUT_FIELD, None, false),
                Attribute::new("data-settings-entry", id, None, false),
            ],
        }))
}

/// The optional Library name override well: typing edits the draft and Save (or
/// Enter) commits `[filesystem] name`. Leaving it blank falls back to the
/// folder name (one folder) or `Files` (multiple aggregated folders).
fn name_well(
    settings: &SettingsState,
    content: &GuiSettingsContent,
    folders: &[GuiSettingsFolder],
    saved_name: Option<&str>,
) -> SettingsWellData {
    let value = settings
        .ui
        .read()
        .filesystem_name_draft
        .clone()
        .unwrap_or_else(|| saved_name.unwrap_or_default().to_owned());
    let placeholder = if folders.len() == 1 {
        std::path::Path::new(&folders[0].path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Files")
            .to_owned()
    } else {
        "Files".to_owned()
    };
    let edit_settings = settings.clone();
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    let save_settings = settings.clone();
    let save_content = content.clone();
    let rule = FormFieldRule {
        name: NAME_FIELD,
        label: NAME_CAPTION,
        requirement: Requirement::Optional,
    };
    let field = SettingsWellField::new(
        rule,
        NAME_CAPTION,
        NAME_CAPTION,
        value,
        Callback::new(move |next: String| edit_settings.edit_filesystem_name(next)),
    )
    .placeholder(placeholder);
    let save = SettingsActionData::new(
        "Save",
        ButtonKind::Secondary,
        Callback::new(move |()| save_settings.submit_filesystem_name(&save_content)),
    );
    SettingsWellData {
        blocks: vec![
            SettingsWellBlock::Field(field),
            SettingsWellBlock::Actions(vec![save]),
        ],
        on_focus_in: Some(Callback::new(move |()| {
            focus_settings.focus_settings_field(SettingsForm::FilesystemName);
        })),
        on_focus_out: Some(Callback::new(move |()| {
            blur_settings.blur_settings_field(SettingsForm::FilesystemName);
        })),
        attrs: vec![Attribute::new(
            "data-settings-filesystem-name",
            "",
            None,
            false,
        )],
    }
}

/// A disabled Service's folder list and layout (change `per-source-settings-pages`,
/// design D8): one read-only value per folder with its readable state, then the
/// layout in force — the saved list stays in view, and nothing accepts an add, a
/// removal, or a layout change.
fn disabled_filesystem_values(
    folders: &[GuiSettingsFolder],
    layout: &str,
    name: Option<&str>,
) -> Vec<SettingsWellBlock> {
    let mut values: Vec<SettingsWellBlock> = folders
        .iter()
        .map(|folder| {
            disabled_value(
                folder.path.clone(),
                folder.state_label(),
                folder.path.clone(),
            )
        })
        .collect();
    if let Some(name) = name {
        values.push(disabled_value(NAME_CAPTION, name, NAME_FIELD));
    }
    values.push(disabled_value(
        LAYOUT_CAPTION,
        layout_label(layout),
        FILESYSTEM_LAYOUT_FIELD,
    ));
    values
}
