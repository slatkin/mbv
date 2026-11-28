//! The Feeds section (`replace-tauri-with-blitz` task 8.4, the port of
//! `SettingsFeeds`; add-gui-settings-screen design D9, D13): the feed
//! subscriptions in a card of their own, the add control above them, and the
//! add/edit form as a card beside the list — a recessed well of labelled
//! mono fields with Cancel and the primary submit. A subscription's only
//! stable identity is its URL — the edit and the remove address it — so the
//! form's edit mode keeps the URL read-only and sends it back as the
//! identity. While a fetch runs the frame's `adding` flag shows the add in
//! progress.
//!
//! The kind control is the port's one markup substitution: the former client
//! `<select>` cannot work here — Blitz paints no options (its user-agent
//! sheet sets `option { display: none }`), draws no popup, and fires no
//! `change` event (`DomEventData` has no Change variant) — so the one field
//! the select painted now shows the chosen kind and opens the two kinds in
//! the pick button's menu chrome. The field keeps the `data-settings-field`
//! look and the `Feed kind` accessible name, the menu lives in the draft
//! (`FeedFormDraft.kind_menu`), and a choice moves the draft's kind through
//! the same `setFeedForm` update. The router's kind-menu step keeps the
//! select's arrow keys and Enter: Up and Down walk the two kinds, Enter sets
//! the draft's, and Esc closes the menu.
//!
//! The form host owns the keyboard hold's focus facts (task 8.4's wiring
//! requirement): its `focusin` re-arms the hold and its `focusout` drops it,
//! and the form's first field mounts with `focus_on_mount`, which arms the
//! hold and focuses the field — the port's stand-in for the former client
//! `focusOnMount` action's first-input query, plus the arm Blitz's focus
//! event does not deliver. The form's submit reads the shown frame from the
//! section store at press time (`submit_settings_frame`), so no repaint
//! clones the content for a press.

use dioxus_native::prelude::*;
use mbv_queue::FeedKind;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::window::components::control::button::{Button, ButtonKind};
use crate::window::components::control::text_button::TextButton;
use crate::window::components::field::input::Field;
use crate::window::components::field::look::FieldLook;
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::components::settings_card::SettingsCard;
use crate::window::components::settings_entry_row::SettingsEntryRow;
use crate::window::components::settings_screen::{
    SETTINGS_PANES_GRID_STYLE, SettingsPaneScaffold, settings_pane,
};
use crate::window::icons::ChevronDown;
use crate::window::sections::Sections;
use crate::window::settings::entries::entry_id;
use crate::window::settings::focus::focus_on_mount;
use crate::window::settings::state::{
    FEED_KINDS, SettingsForm, SettingsState, submit_settings_frame,
};
use crate::window::truncate::{TextStyle, Truncate};

/// The one Feeds pane.
#[component]
pub fn SettingsFeeds() -> Element {
    let Some(SettingsPaneScaffold {
        sections,
        settings,
        frame,
        onpress,
        cursor_id,
        ..
    }) = settings_pane()
    else {
        return rsx! {};
    };
    let GuiSettingsContent::Feeds {
        subscriptions,
        adding,
    } = &frame.content
    else {
        return rsx! {};
    };
    let adding = *adding;
    let ui = settings.ui.cloned();

    // The count line the card's header paints.
    let count = subscriptions.len();
    let count_label = format!("{count} subscription{}", if count == 1 { "" } else { "s" });
    let header = rsx! {
        span {
            style: "font-size: 12px; color: var(--canvas-type-count);",
            "{count_label}"
        }
    };

    let add_press = onpress;
    let feed_press = onpress;
    let remove_press = onpress;
    rsx! {
        div {
            class: "grid",
            style: SETTINGS_PANES_GRID_STYLE,
            "data-settings-feeds": "",
            SettingsCard {
                title: Some("Subscriptions".to_owned()),
                header: Some(header),
                div {
                    class: "flex",
                    {
                        let add_id = entry_id::feed_add();
                        let add_entry =
                            Attribute::new("data-settings-entry", add_id.clone(), None, false);
                        rsx! {
                            Button {
                                label: "Add feed".to_owned(),
                                cursor: cursor_id.as_deref() == Some(add_id.as_str()),
                                onpress: Some(Callback::new(move |()| add_press.call(add_id.clone()))),
                                attrs: vec![add_entry],
                            }
                        }
                    }
                }
                if adding {
                    div {
                        style: "font-size: 13px; color: var(--canvas-muted);",
                        "data-settings-feed-adding": "",
                        "Adding…"
                    }
                }
                div {
                    class: "flex flex-col",
                    for feed in subscriptions {
                        {
                            let feed_row_id = entry_id::feed(&feed.url);
                            let remove_id = entry_id::feed_remove(&feed.url);
                            let remove_entry =
                                Attribute::new("data-settings-entry", remove_id.clone(), None, false);
                            let row_press = feed_press;
                            let row_cursor = cursor_id.as_deref() == Some(feed_row_id.as_str());
                            rsx! {
                                div {
                                    key: "{feed.url}",
                                    class: "flex items-center",
                                    style: "gap: 8px;",
                                    SettingsEntryRow {
                                        id: feed_row_id.clone(),
                                        cursor: row_cursor,
                                        onpress: row_press,
                                        label: feed.name.clone(),
                                        trailing: Some(feed.kind.as_str().to_owned()),
                                    }
                                    Button {
                                        label: "Remove".to_owned(),
                                        kind: ButtonKind::Destructive,
                                        cursor: cursor_id.as_deref() == Some(remove_id.as_str()),
                                        onpress: Some(Callback::new(move |()| remove_press.call(remove_id.clone()))),
                                        attrs: vec![remove_entry],
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(form) = ui.feed_form.as_ref() {
                {
                    let form_settings = settings.clone();
                    let form_sections = sections.clone();
                    rsx! {
                        SettingsCard {
                            title: Some(if form.identity.is_none() { "Add feed".to_owned() } else { "Edit feed".to_owned() }),
                            { feed_form(&form_settings, &form_sections, &frame.content, form) }
                        }
                    }
                }
            }
        }
    }
}

/// The add/edit form: the edit's
/// identity line, the name and URL fields, the kind control, and the form's
/// actions.
fn feed_form(
    settings: &SettingsState,
    sections: &Sections,
    content: &GuiSettingsContent,
    form: &crate::window::settings::state::FeedFormDraft,
) -> Element {
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    let name_settings = settings.clone();
    let url_settings = settings.clone();
    let arm_settings = settings.clone();
    let submit_settings = settings.clone();
    let cancel_settings = settings.clone();
    let submit_sections = sections.clone();
    let adding = matches!(content, GuiSettingsContent::Feeds { adding: true, .. });
    let editing = form.identity.is_some();
    let identity = form.identity.clone();
    let name = form.name.clone();
    rsx! {
        div {
            class: "flex flex-col",
            style: "padding: 16px; gap: 12px; background: var(--canvas-well); border-radius: 8px;",
            "data-settings-feed-form": "",
            onfocusin: move |_| focus_settings.focus_settings_field(SettingsForm::Feed),
            onfocusout: move |_| blur_settings.blur_settings_field(SettingsForm::Feed),
            if let Some(identity) = identity.as_ref() {
                Truncate {
                    text: identity.clone(),
                    class: "font-mono".to_owned(),
                    style: TextStyle::mono(12.0, 400.0),
                    css: "font-size: 12px; color: var(--canvas-muted);".to_owned(),
                }
            }
            Field {
                look: FieldLook::Settings,
                label: Some("Name".to_owned()),
                aria_label: "Feed name".to_owned(),
                value: name,
                input_attrs: vec![Attribute::new("data-settings-field", "name", None, false)],
                on_mounted: Some(Callback::new(move |event: Event<MountedData>| {
                    focus_on_mount(event, &arm_settings, SettingsForm::Feed);
                })),
                on_input: Callback::new(move |name: String| {
                    name_settings.update_feed_form(move |form| form.name = name);
                }),
            }
            if !editing {
                Field {
                    look: FieldLook::Settings,
                    label: Some("Feed URL".to_owned()),
                    aria_label: "Feed URL".to_owned(),
                    placeholder: Some("https://example.com/feed.xml".to_owned()),
                    value: form.url.clone(),
                    input_attrs: vec![Attribute::new("data-settings-field", "url", None, false)],
                    on_input: Callback::new(move |url: String| {
                        url_settings.update_feed_form(move |form| form.url = url);
                    }),
                }
            }
            FeedKindControl { kind: form.kind }
            div {
                class: "flex justify-end",
                style: "gap: 8px;",
                TextButton {
                    label: "Cancel".to_owned(),
                    onpress: Some(Callback::new(move |()| cancel_settings.cancel_feed_form())),
                }
                Button {
                    label: (if adding {
                        "Adding…"
                    } else if editing {
                        "Save"
                    } else {
                        "Add"
                    })
                    .to_owned(),
                    kind: ButtonKind::Primary,
                    disabled: adding,
                    onpress: Some(Callback::new(move |()| {
                        submit_settings_frame(&submit_settings, &submit_sections);
                    })),
                }
            }
        }
    }
}

/// The kind control (the port's stand-in for the former client `<select>`, see the
/// module doc): one `data-settings-field` button showing the chosen kind and
/// its chevron, opening the two kinds in the pick button's menu chrome. A
/// menu row's press runs [`SettingsState::choose_feed_kind`], the same
/// choice the router's Enter makes, so the pointer and the keyboard set one
/// draft.
#[component]
fn FeedKindControl(kind: FeedKind) -> Element {
    let settings = consume_context::<SettingsState>();
    let menu = settings
        .ui
        .read()
        .feed_form
        .as_ref()
        .and_then(|form| form.kind_menu);
    let toggle = settings.clone();
    let press = settings.clone();
    let menu_press = settings.clone();
    let choose = settings.clone();
    let entries: Vec<MenuEntry> = FEED_KINDS
        .iter()
        .enumerate()
        .map(|(index, candidate)| MenuEntry {
            label: feed_kind_label(*candidate).to_owned(),
            flags: if Some(index) == menu {
                vec![MenuFlag::Current]
            } else {
                Vec::new()
            },
            ..MenuEntry::default()
        })
        .collect();
    rsx! {
        label {
            class: "flex flex-col",
            style: "gap: 6px; font-size: 12px; color: var(--canvas-muted);",
            "Kind"
            div {
                class: "relative",
                button {
                    "type": "button",
                    class: "flex items-center justify-between",
                    style: "width: 100%; gap: 10px;",
                    "data-settings-field": "kind",
                    "aria-label": "Feed kind",
                    "aria-haspopup": "menu",
                    "aria-expanded": if menu.is_some() { "true" } else { "false" },
                    // A press on the field is not an outside press: it hides
                    // the cursor and stops before the screen root's close, as
                    // the pick button's press does.
                    onpointerdown: move |event: PointerEvent| {
                        press.hide_settings_cursor();
                        event.stop_propagation();
                    },
                    onclick: move |_| toggle.toggle_feed_kind_menu(),
                    "{feed_kind_label(kind)}"
                    ChevronDown { size: 12, stroke_width: 2.2, aria_hidden: true }
                }
                if menu.is_some() {
                    div {
                        onpointerdown: move |event: PointerEvent| {
                            menu_press.hide_settings_cursor();
                            event.stop_propagation();
                        },
                        Menu {
                            look: MenuLook::RowActions,
                            placement: PopupPlacement {
                                top: Some("calc(100% + 4px)".to_owned()),
                                right: Some("0".to_owned()),
                                ..PopupPlacement::default()
                            },
                            label: Some("Feed kind".to_owned()),
                            entries: entries.clone(),
                            on_select: Some(Callback::new(move |index: usize| {
                                choose.choose_feed_kind(index);
                            })),
                            }
                    }
                }
            }
        }
    }
}

/// The painted name of one kind, against
/// [`FeedKind::as_str`]'s config spelling.
fn feed_kind_label(kind: FeedKind) -> &'static str {
    match kind {
        FeedKind::Audio => "Audio",
        FeedKind::Video => "Video",
    }
}

#[cfg(test)]
mod tests;
