//! The Feeds section (`replace-tauri-with-blitz` task 8.4, the port of
//! `SettingsFeeds`; add-gui-settings-screen design D9, D13; `gui-component-
//! architecture` task 4.13): the feed subscriptions in the Service's own card
//! (change `per-source-settings-pages`, design D10), the add control above
//! them, and the add/edit form as a card beside the list — a recessed well of
//! labelled mono fields with Cancel and the primary submit. A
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
use crate::window::components::settings_row::{
    SettingsActionData, SettingsCardBlock, SettingsCardCount, SettingsCardData, SettingsCardTrail,
    SettingsEntryAction, SettingsEntryData, SettingsInk, SettingsNotice, SettingsRowPick,
    SettingsWellBlock, SettingsWellChoice, SettingsWellData, SettingsWellField, SettingsWellText,
    pick_entries,
};
use crate::window::components::settings_screen::{
    SettingsPage, SettingsPageColumns, SettingsPageItem, SettingsPaneScaffold, settings_pane,
};
use crate::window::components::settings_service_pages::{
    ServiceCard, disabled_value, disabled_well, service_card,
};
use crate::window::sections::Sections;
use crate::window::settings::entries::entry_id;
use crate::window::settings::focus::focus_on_mount;
use crate::window::settings::state::{
    FEED_KINDS, FEED_NAME_RULE, FEED_URL_RULE, FeedFormDraft, FieldAsk, SettingsForm, SettingsState,
};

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
        subscriptions,
        adding,
        enabled,
        ..
    } = &frame.content
    else {
        return rsx! {};
    };
    let enabled = *enabled;
    let card = feeds_card(
        subscriptions,
        *adding,
        enabled,
        &onpress,
        cursor_id.as_deref(),
    );
    let ui = settings.ui.cloned();
    // A disabled Service opens no add or edit form.
    let form = if enabled { ui.feed_form.as_ref() } else { None };

    let mut items = vec![SettingsPageItem::card("service", card)];
    if let Some(form) = form {
        items.push(SettingsPageItem::card(
            "form",
            SettingsCardData {
                title: Some(
                    if form.identity.is_none() {
                        "Add feed"
                    } else {
                        "Edit feed"
                    }
                    .to_owned(),
                ),
                body: vec![SettingsCardBlock::Well(feed_form(
                    &settings,
                    &sections,
                    &frame.content,
                    form,
                ))],
                ..SettingsCardData::default()
            },
        ));
    }
    let columns = if form.is_some() {
        SettingsPageColumns::Two
    } else {
        SettingsPageColumns::One
    };

    rsx! {
        SettingsPage {
            items,
            columns,
            attrs: vec![Attribute::new("data-settings-feeds", "", None, false)],
        }
    }
}

/// The Feeds page's Service card (change `per-source-settings-pages`, design
/// D10): the one Service card, painted with the Enable row, then the add
/// control and the subscription rows — or the read-only list a disabled
/// Service paints — and the subscription count as the card head's trail. The
/// Enable row is the card's own, so no subscription card carries it.
pub(in crate::window::components) fn feeds_card(
    subscriptions: &[GuiSettingsFeed],
    adding: bool,
    enabled: bool,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
) -> SettingsCardData {
    let count = subscriptions.len();
    let count_label = format!("{count} subscription{}", if count == 1 { "" } else { "s" });
    service_card(ServiceCard {
        entry: GuiServiceEntry::Feeds,
        enabled,
        settings: if enabled {
            feed_blocks(subscriptions, adding, onpress, cursor_id)
        } else {
            Vec::new()
        },
        disabled: if enabled {
            Vec::new()
        } else {
            vec![SettingsCardBlock::Well(disabled_well(
                disabled_feed_values(subscriptions),
                Attribute::new("data-settings-feeds-inactive", "", None, false),
            ))]
        },
        trail: Some(SettingsCardTrail::Count(SettingsCardCount::new(
            count_label,
        ))),
        actions: Vec::new(),
        onpress: *onpress,
        cursor_id,
        attrs: Vec::new(),
    })
}

/// The blocks an enabled Feeds page paints under its Enable row: the add
/// control the page's actions hold (the card paints no footer, so the add
/// control leads the settings and stays the Enable row's next cursor stop), the
/// add's progress line, and the subscription rows as one packed block.
fn feed_blocks(
    subscriptions: &[GuiSettingsFeed],
    adding: bool,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
) -> Vec<SettingsCardBlock> {
    let add_id = entry_id::feed_add();
    let add = SettingsActionData::new(
        "Add feed",
        ButtonKind::Secondary,
        Callback::new({
            let id = add_id.clone();
            let onpress = *onpress;
            move |()| onpress.call(id.clone())
        }),
    )
    .cursor(cursor_id == Some(add_id.as_str()))
    .attrs(vec![Attribute::new(
        "data-settings-entry",
        add_id,
        None,
        false,
    )]);
    let mut blocks = vec![SettingsCardBlock::Actions(vec![add])];
    if adding {
        blocks.push(SettingsCardBlock::Notice(
            SettingsNotice::new("Adding…", SettingsInk::Muted).attrs(vec![Attribute::new(
                "data-settings-feed-adding",
                "",
                None,
                false,
            )]),
        ));
    }
    let entries: Vec<SettingsEntryAction> = subscriptions
        .iter()
        .map(|feed| feed_entry(feed, onpress, cursor_id))
        .collect();
    if !entries.is_empty() {
        blocks.push(SettingsCardBlock::Entries(entries));
    }
    blocks
}

/// One subscription row and its remove control, in the card's paint order: the
/// row's own entry, then the remove the cursor reaches after it.
fn feed_entry(
    feed: &GuiSettingsFeed,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
) -> SettingsEntryAction {
    let feed_id = entry_id::feed(&feed.url);
    let remove_id = entry_id::feed_remove(&feed.url);
    let remove = SettingsActionData::new(
        "Remove",
        ButtonKind::Destructive,
        Callback::new({
            let id = remove_id.clone();
            let onpress = *onpress;
            move |()| onpress.call(id.clone())
        }),
    )
    .cursor(cursor_id == Some(remove_id.as_str()))
    .attrs(vec![Attribute::new(
        "data-settings-entry",
        remove_id,
        None,
        false,
    )]);
    let entry = SettingsEntryData::new(feed_id.clone(), feed.name.clone(), *onpress)
        .trailing(feed.kind.as_str())
        .cursor(cursor_id == Some(feed_id.as_str()));
    SettingsEntryAction {
        entry,
        action: Some(remove),
    }
}

/// A disabled Service's feed list (change `per-source-settings-pages`, design
/// D8): one read-only value per subscription, so the saved list stays in view
/// and nothing accepts an edit or a removal.
fn disabled_feed_values(subscriptions: &[GuiSettingsFeed]) -> Vec<SettingsWellBlock> {
    subscriptions
        .iter()
        .map(|feed| {
            disabled_value(
                feed.name.clone(),
                feed_kind_label(feed.kind),
                feed.url.clone(),
            )
        })
        .collect()
}

/// The add/edit form's well: the edit's identity line, the name and URL fields,
/// the kind control, and the form's actions. Each field paints the draft's
/// refusal where it names the field, and the field the keyboard was asked for
/// takes the DOM focus (change `per-source-settings-pages`, design D11).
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
    let ask = settings.ui.peek().focus_request.clone();
    let mut blocks = Vec::new();
    if let Some(identity) = form.identity.as_ref() {
        blocks.push(SettingsWellBlock::Text(SettingsWellText::new(
            identity.clone(),
            SettingsInk::Muted,
        )));
    }
    let mut name = SettingsWellField::new(
        FEED_NAME_RULE,
        "Name",
        "Feed name",
        form.name.clone(),
        Callback::new(move |name: String| {
            name_settings.edit_feed_form(FEED_NAME_RULE.name, move |form| form.name = name);
        }),
    )
    .mount_focus(Callback::new(move |event: Event<MountedData>| {
        focus_on_mount(event, &arm_settings, SettingsForm::Feed);
    }));
    name.paint_refusal(form.refusal.as_ref());
    name.open = asked_field(ask.as_ref(), FEED_NAME_RULE.name);
    blocks.push(SettingsWellBlock::Field(name));
    if !editing {
        let mut url = SettingsWellField::new(
            FEED_URL_RULE,
            "Feed URL",
            "Feed URL",
            form.url.clone(),
            Callback::new(move |url: String| {
                url_settings.edit_feed_form(FEED_URL_RULE.name, move |form| form.url = url);
            }),
        )
        .placeholder("https://example.com/feed.xml");
        url.paint_refusal(form.refusal.as_ref());
        url.open = asked_field(ask.as_ref(), FEED_URL_RULE.name);
        blocks.push(SettingsWellBlock::Field(url));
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

/// Whether the keyboard was asked for the feed form's `field` (change
/// `per-source-settings-pages`, design D11 *Timing*): the refused field takes
/// the DOM focus on the submit that refused it. A field nothing asked for
/// reports `None`, not `Some(false)`, so the form's mount focus stands.
fn asked_field(ask: Option<&FieldAsk>, field: &str) -> Option<bool> {
    ask.filter(|ask| ask.focuses(SettingsForm::Feed, field))
        .map(|_| true)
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
    let entries = pick_entries(
        FEED_KINDS
            .iter()
            .map(|candidate| feed_kind_label(*candidate).to_owned()),
        None,
        menu,
    );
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
