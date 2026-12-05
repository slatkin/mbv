//! The Feeds section (`replace-tauri-with-blitz` task 8.4, the port of
//! `SettingsFeeds`; add-gui-settings-screen design D9, D13; `gui-component-
//! architecture` task 4.13): the feed subscriptions in a card of their own, the
//! add control above them, and the add/edit form as a card beside the list — a
//! recessed well of labelled mono fields with Cancel and the primary submit. A
//! subscription's only stable identity is its URL — the edit and the remove
//! address it — so the form's edit mode keeps the URL read-only and sends it
//! back as the identity. While a fetch runs the frame's `adding` flag shows the
//! add in progress.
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
//! section store at press time, so no repaint
//! clones the content for a press.
//!
//! The card, the entry rows, the form well, and the pick control are SETTINGS
//! ROW data; this component keeps the stores, the drafts, and the acts.
//!
//! A disabled Service's page paints its subscriptions read-only over the line
//! that names the Enable row where Feeds turns back on, and no add control, no
//! row action, and no form (change `per-source-settings-pages`, design D8), as
//! the Emby and Audiobookshelf pages paint their disabled Service. Its Enable
//! row stays live, so the keyboard's cursor reaches it and Enter turns the
//! Service back on.

use dioxus_native::prelude::*;
use mbv_queue::FeedKind;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::feeds::GuiSettingsFeed;
use crate::bridge::frame::settings::services::GuiServiceEntry;
use crate::window::components::control::button::ButtonKind;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag};
use crate::window::components::settings_row::{
    SettingsActionData, SettingsCard, SettingsCardBlock, SettingsCardCount, SettingsCardData,
    SettingsCardTrail, SettingsEntryAction, SettingsEntryData, SettingsInk, SettingsNotice,
    SettingsRowPick, SettingsWellBlock, SettingsWellChoice, SettingsWellData, SettingsWellField,
    SettingsWellText,
};
use crate::window::components::settings_screen::{
    SETTINGS_PANES_GRID_STYLE, SETTINGS_PANES_SINGLE_STYLE, SettingsPaneScaffold, settings_pane,
};
use crate::window::components::settings_service_pages::{
    disabled_line, disabled_value, enable_row, service_mark, service_state,
};
use crate::window::sections::Sections;
use crate::window::settings::entries::entry_id;
use crate::window::settings::focus::focus_on_mount;
use crate::window::settings::state::{FEED_KINDS, FeedFormDraft, SettingsForm, SettingsState};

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
    let GuiSettingsContent::ServiceFeeds {
        state,
        subscriptions,
        adding,
        enabled,
    } = &frame.content
    else {
        return rsx! {};
    };
    let state = state.clone();
    let enabled = *enabled;
    let adding = *adding;
    let ui = settings.ui.cloned();
    let enable = enable_row(
        GuiServiceEntry::Feeds,
        "Feeds",
        enabled,
        &onpress,
        cursor_id.as_deref(),
    );

    // The count line the card's header paints.
    let count = subscriptions.len();
    let count_label = format!("{count} subscription{}", if count == 1 { "" } else { "s" });

    let add_id = entry_id::feed_add();
    let add = SettingsActionData::new(
        "Add feed",
        ButtonKind::Secondary,
        Callback::new({
            let id = add_id.clone();
            move |()| onpress.call(id.clone())
        }),
    )
    .cursor(cursor_id.as_deref() == Some(add_id.as_str()))
    .attrs(vec![Attribute::new(
        "data-settings-entry",
        add_id,
        None,
        false,
    )]);

    // A disabled Service's page paints no action and no form (change
    // `per-source-settings-pages`, design D8): its subscriptions read as
    // read-only values under the line that names where Feeds turns back on, and
    // no control sends a command.
    let mut body = vec![SettingsCardBlock::Row(enable)];
    let mut entries: Vec<SettingsEntryAction> = Vec::new();
    if enabled {
        body.push(SettingsCardBlock::Actions(vec![add]));
        // The subscription rows are one packed block: the card spaces the
        // block, never the single rows.
        if adding {
            body.push(SettingsCardBlock::Notice(
                SettingsNotice::new("Adding…", SettingsInk::Muted).attrs(vec![Attribute::new(
                    "data-settings-feed-adding",
                    "",
                    None,
                    false,
                )]),
            ));
        }
        for feed in subscriptions {
            let feed_id = entry_id::feed(&feed.url);
            let remove_id = entry_id::feed_remove(&feed.url);
            let remove = SettingsActionData::new(
                "Remove",
                ButtonKind::Destructive,
                Callback::new({
                    let id = remove_id.clone();
                    move |()| onpress.call(id.clone())
                }),
            )
            .cursor(cursor_id.as_deref() == Some(remove_id.as_str()))
            .attrs(vec![Attribute::new(
                "data-settings-entry",
                remove_id,
                None,
                false,
            )]);
            let entry = SettingsEntryData::new(feed_id.clone(), feed.name.clone(), onpress)
                .trailing(feed.kind.as_str())
                .cursor(cursor_id.as_deref() == Some(feed_id.as_str()));
            entries.push(SettingsEntryAction {
                entry,
                action: Some(remove),
            });
        }
        if !entries.is_empty() {
            body.push(SettingsCardBlock::Entries(entries));
        }
    } else {
        body.push(SettingsCardBlock::Well(disabled_feeds_well(subscriptions)));
    }
    // A disabled Service opens no add or edit form.
    let form = if enabled { ui.feed_form.as_ref() } else { None };

    rsx! {
        div {
            class: "grid",
            style: if form.is_some() { SETTINGS_PANES_GRID_STYLE } else { SETTINGS_PANES_SINGLE_STYLE },
            "data-settings-feeds": "",
            SettingsCard {
                data: SettingsCardData {
                    title: Some("Subscriptions".to_owned()),
                    mark: Some(service_mark(GuiServiceEntry::Feeds)),
                    trail: Some(SettingsCardTrail::Group(vec![
                        SettingsCardTrail::Count(SettingsCardCount::new(count_label)),
                        SettingsCardTrail::State(service_state(&state)),
                    ])),
                    body,
                    ..SettingsCardData::default()
                },
            }
            if let Some(form) = form {
                {
                    let form_settings = settings.clone();
                    let form_sections = sections.clone();
                    rsx! {
                        SettingsCard {
                            data: SettingsCardData {
                                title: Some(if form.identity.is_none() { "Add feed" } else { "Edit feed" }.to_owned()),
                                body: vec![SettingsCardBlock::Well(feed_form(
                                    &form_settings,
                                    &form_sections,
                                    &frame.content,
                                    form,
                                ))],
                                ..SettingsCardData::default()
                            },
                        }
                    }
                }
            }
        }
    }
}

/// A disabled Service's feed list (change `per-source-settings-pages`, design
/// D8): the line that names where Feeds turns back on, then one read-only value
/// per subscription, so the saved list stays in view and nothing accepts an
/// edit or a removal. The same treatment the other Service pages give their
/// disabled Service.
fn disabled_feeds_well(subscriptions: &[GuiSettingsFeed]) -> SettingsWellData {
    let mut blocks = vec![disabled_line()];
    for feed in subscriptions {
        blocks.push(disabled_value(
            feed.name.clone(),
            feed_kind_label(feed.kind),
            feed.url.clone(),
        ));
    }
    SettingsWellData {
        blocks,
        attrs: vec![Attribute::new(
            "data-settings-feeds-inactive",
            "",
            None,
            false,
        )],
        ..SettingsWellData::default()
    }
}

/// The add/edit form's well: the edit's identity line, the name and URL fields,
/// the kind control, and the form's actions.
fn feed_form(
    settings: &SettingsState,
    _sections: &Sections,
    content: &GuiSettingsContent,
    form: &FeedFormDraft,
) -> SettingsWellData {
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    let name_settings = settings.clone();
    let url_settings = settings.clone();
    let arm_settings = settings.clone();
    let submit_settings = settings.clone();
    let cancel_settings = settings.clone();
    let adding = matches!(
        content,
        GuiSettingsContent::ServiceFeeds { adding: true, .. }
    );
    let editing = form.identity.is_some();
    let mut blocks = Vec::new();
    if let Some(identity) = form.identity.as_ref() {
        blocks.push(SettingsWellBlock::Text(SettingsWellText::new(
            identity.clone(),
            SettingsInk::Muted,
        )));
    }
    blocks.push(SettingsWellBlock::Field(SettingsWellField {
        label: "Name".to_owned(),
        aria_label: "Feed name".to_owned(),
        placeholder: None,
        secret: false,
        value: form.name.clone(),
        input_attrs: vec![Attribute::new("data-settings-field", "name", None, false)],
        on_input: Callback::new(move |name: String| {
            name_settings.update_feed_form(move |form| form.name = name);
        }),
        open: None,
        on_focus: None,
        on_mounted: Some(Callback::new(move |event: Event<MountedData>| {
            focus_on_mount(event, &arm_settings, SettingsForm::Feed);
        })),
        cursor: false,
    }));
    if !editing {
        blocks.push(SettingsWellBlock::Field(SettingsWellField {
            label: "Feed URL".to_owned(),
            aria_label: "Feed URL".to_owned(),
            placeholder: Some("https://example.com/feed.xml".to_owned()),
            secret: false,
            value: form.url.clone(),
            input_attrs: vec![Attribute::new("data-settings-field", "url", None, false)],
            on_input: Callback::new(move |url: String| {
                url_settings.update_feed_form(move |form| form.url = url);
            }),
            open: None,
            on_focus: None,
            cursor: false,
            on_mounted: None,
        }));
    }
    blocks.push(SettingsWellBlock::Choice(SettingsWellChoice {
        caption: "Kind".to_owned(),
        help: None,
        pick: feed_kind_pick(settings, form.kind),
    }));
    blocks.push(SettingsWellBlock::Actions(vec![
        SettingsActionData::word(
            "Cancel",
            Callback::new(move |()| cancel_settings.cancel_feed_form()),
        ),
        SettingsActionData::new(
            if adding {
                "Adding…"
            } else if editing {
                "Save"
            } else {
                "Add"
            },
            ButtonKind::Primary,
            Callback::new(move |()| submit_settings.submit_feed_form()),
        )
        .disabled(adding),
    ]));
    SettingsWellData {
        blocks,
        on_focus_in: Some(Callback::new(move |()| {
            focus_settings.focus_settings_field(SettingsForm::Feed);
        })),
        on_focus_out: Some(Callback::new(move |()| {
            blur_settings.blur_settings_field(SettingsForm::Feed);
        })),
        attrs: vec![Attribute::new("data-settings-feed-form", "", None, false)],
    }
}

/// The kind control (the port's stand-in for the former client `<select>`, see the
/// module doc): one `data-settings-field` pick showing the chosen kind and its
/// chevron, opening the two kinds in the pick button's menu chrome. A menu
/// row's press runs [`SettingsState::choose_feed_kind`], the same choice the
/// router's Enter makes, so the pointer and the keyboard set one draft.
fn feed_kind_pick(settings: &SettingsState, kind: FeedKind) -> SettingsRowPick {
    let menu = settings
        .ui
        .read()
        .feed_form
        .as_ref()
        .and_then(|form| form.kind_menu);
    let toggle = settings.clone();
    let choose = settings.clone();
    let inside = settings.clone();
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
    SettingsRowPick {
        setting: "feedKind".to_owned(),
        label: "Feed kind".to_owned(),
        value: feed_kind_label(kind).to_owned(),
        menu_label: "Feed kind".to_owned(),
        expanded: menu.is_some(),
        cursor: false,
        entries,
        onpress: Callback::new(move |()| toggle.toggle_feed_kind_menu()),
        on_select: Callback::new(move |index: usize| choose.choose_feed_kind(index)),
        on_inside: Callback::new(move |()| inside.hide_settings_cursor()),
        attrs: vec![Attribute::new("data-settings-field", "kind", None, false)],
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
