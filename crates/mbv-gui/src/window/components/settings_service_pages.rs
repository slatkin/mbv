//! The Emby, Audiobookshelf, and Subsonic Service pages (change
//! `per-source-settings-pages`, design D6; change `add-subsonic-service`,
//! design D9 adds the third): each Services page under the sidebar's Services
//! header carries that Service's Enable toggle and its
//! connection settings. The page paints one card, [`service_card`], with its
//! Enable row, its setup well — the server URL and the credential fields it
//! edits — and the form's three actions, Test, Save, and Remove. All
//! these Service pages paint that one card (design D10), so a page differs in
//! its data and never in its shape.
//!
//! A disabled Service's page paints its settings inactive (design D8): the
//! saved values read as read-only boxes over a line that names the Enable row
//! where the Service turns back on, and the three actions are painted
//! unavailable and refuse their activation. A disabled Service accepts no edit
//! and no submission, and its saved setup is untouched; its Enable row stays
//! live, so the keyboard's cursor reaches it and Enter turns the Service back
//! on.
//!
//! Every control the enabled page paints is a content entry, in paint order:
//! the Enable row carries `entry_id::service_toggle`, each well field
//! `entry_id::service_field`, and each footer button `entry_id::service_footer`,
//! and the content cursor walks exactly that list (`settings::entries`). Enter
//! on a button sends the command its press sends — both run
//! `SettingsState::run_service_footer`. The password and API-key fields are
//! password inputs whose value rides the submit and stays in the window's own
//! field, so a secret the user typed never returns in a frame (the spec's
//! *Secrets never return*, change `unify-service-setup-lifecycle` design D2). A
//! saved credential paints as an empty field with the saved-credential hint,
//! and each secret field carries a show/hide control at its input's trailing
//! edge (design D6).
//!
//! The form host owns the keyboard hold's focus facts: its `focusin` arms the
//! hold (`focusSettingsField`) and its `focusout` drops it
//! (`blurSettingsField`) — moving between the form's own fields blurs one field
//! and focuses the next, so the hold survives the move and a focus-out of the
//! form ends it.

use dioxus_native::prelude::*;
use mbv_client_core::forms::{
    AUDIOBOOKSHELF_SETUP_RULES, EMBY_SETUP_RULES, FormRefusal, SUBSONIC_SETUP_RULES,
    identity_unchanged,
};

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::GuiSettingsFrame;
use crate::bridge::frame::settings::services::{GuiServiceEntry, GuiSettingsSetup};
use crate::window::components::control::pill::PillTone;
use crate::window::components::settings_row::{
    SettingsActionData, SettingsCardBlock, SettingsCardCount, SettingsCardData, SettingsCardState,
    SettingsInk, SettingsNotice, SettingsRowData, SettingsRowSlot, SettingsRowSwitch,
    SettingsWellBlock, SettingsWellData, SettingsWellField, SettingsWellValue,
};
use crate::window::components::settings_screen::{
    SettingsPage, SettingsPageColumns, SettingsPageItem, SettingsPaneScaffold, settings_pane,
};
use crate::window::sections::SectionRef;
use crate::window::service_mark::ServiceMark;
use crate::window::settings::entries::entry_id;
use crate::window::settings::service_setup::{
    FOOTER_ACTIONS, SetupCard, footer_acts, mark_fields, setup_facts,
};
use crate::window::settings::state::SettingsState;

pub(crate) mod snapcast;

/// The line a disabled Service paints over its read-only values (design D8).
const DISABLED_NOTICE: &str =
    "This Service is disabled. Turn it on with its Enable control above to change its settings.";

/// One read-only value of a disabled Service's page (design D8): the saved
/// value under its caption, marked with `name` so the paint names the setting
/// it shows and accepts no edit.
pub(in crate::window::components) fn disabled_value(
    label: impl Into<String>,
    value: impl Into<String>,
    name: impl Into<String>,
) -> SettingsWellBlock {
    let name: String = name.into();
    SettingsWellBlock::Value(
        SettingsWellValue::new(label, value).attrs(vec![Attribute::new(
            "data-settings-setup-inactive-value",
            name,
            None,
            false,
        )]),
    )
}

/// The one Emby or Audiobookshelf page: that Service's connection settings.
#[component]
pub fn SettingsServicePage() -> Element {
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
    let Some((card, entry, setup)) = connection_form(&frame.content) else {
        return rsx! {};
    };
    let data = connection_card(
        &settings,
        &frame,
        card,
        entry,
        setup,
        &onpress,
        cursor_id.as_deref(),
    );

    rsx! {
        SettingsPage {
            items: vec![SettingsPageItem::card(card.wire(), data)],
            columns: SettingsPageColumns::One,
            attrs: vec![Attribute::new(
                "data-settings-service-page",
                card.wire(),
                None,
                false,
            )],
        }
    }
}

/// The setup card, the Service entry, and the form's facts one connection page
/// shows, `None` for a section that carries no connection form.
fn connection_form(
    content: &GuiSettingsContent,
) -> Option<(SetupCard, GuiServiceEntry, &GuiSettingsSetup)> {
    match content {
        GuiSettingsContent::ServiceEmby { setup, .. } => {
            Some((SetupCard::Emby, GuiServiceEntry::Emby, setup))
        }
        GuiSettingsContent::ServiceAudiobookshelf { setup, .. } => Some((
            SetupCard::Audiobookshelf,
            GuiServiceEntry::Audiobookshelf,
            setup,
        )),
        GuiSettingsContent::ServiceSubsonic { setup, .. } => {
            Some((SetupCard::Subsonic, GuiServiceEntry::Subsonic, setup))
        }
        _ => None,
    }
}

/// One connection page's card: its Enable row, its well — the form's fields, or
/// the read-only values a disabled Service paints — and the form's three
/// actions.
fn connection_card(
    settings: &SettingsState,
    frame: &SectionRef<GuiSettingsFrame>,
    card: SetupCard,
    entry: GuiServiceEntry,
    setup: &GuiSettingsSetup,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
) -> SettingsCardData {
    let enabled = setup.enabled;
    let well = if enabled {
        let refused = refused_field(setup.refusal.as_ref());
        // The Snapcast Service paints its own card on its page
        // (`settings_service_pages::snapcast`), never this one.
        let fields = match card {
            SetupCard::Audiobookshelf => audiobookshelf_setup_fields(settings, setup, refused),
            SetupCard::Subsonic => subsonic_setup_fields(settings, setup, refused),
            SetupCard::Emby | SetupCard::Snapcast => emby_setup_fields(settings, setup, refused),
        };
        setup_well(
            settings,
            SetupWell {
                card,
                fields,
                refusal: setup.refusal.as_ref(),
                running: setup.running.as_deref(),
                cursor_id,
            },
        )
    } else {
        disabled_well(
            disabled_setup_values(setup),
            Attribute::new("data-settings-setup", card.wire(), None, false),
        )
    };
    service_card(ServiceCard {
        entry,
        enabled,
        body: vec![SettingsCardBlock::Well(well)],
        trail: None,
        actions: form_actions(settings, frame, card, cursor_id),
        onpress: *onpress,
        cursor_id,
    })
}

/// One Service page's card, as [`service_card`] reads it (change
/// `per-source-settings-pages`, design D10; invariant 38 rule 5): the Service,
/// its enabled fact, the blocks its settings paint, the blocks its disabled
/// view paints, its optional trail, and its actions.
#[derive(Debug)]
pub(in crate::window::components) struct ServiceCard<'a> {
    /// The page's Service: its Enable row's entry, and the card's name.
    pub entry: GuiServiceEntry,
    /// Whether the Service's `[services]` flag is on.
    pub enabled: bool,
    /// The blocks the page paints under its Enable row, in paint order: an
    /// enabled Service's settings, or a disabled Service's read-only view.
    pub body: Vec<SettingsCardBlock>,
    /// The card head's trailing content: the Feeds subscription count.
    pub trail: Option<SettingsCardCount>,
    /// The page's actions, in the card's footer.
    pub actions: Vec<SettingsActionData>,
    /// A control's press: the entry's activation through the page's entry list.
    pub onpress: Callback<String>,
    /// The entry id the content cursor rests on.
    pub cursor_id: Option<&'a str>,
}

/// The one card every Service page paints (change `per-source-settings-pages`,
/// design D10): the Enable row, then the settings or the read-only view a
/// disabled Service paints, then the page's actions. The card paints no title,
/// because the page's head already carries the Service's mark and state badge.
/// A page with no action paints no footer.
pub(in crate::window::components) fn service_card(card: ServiceCard<'_>) -> SettingsCardData {
    let ServiceCard {
        entry,
        enabled,
        body: blocks,
        trail,
        actions,
        onpress,
        cursor_id,
    } = card;
    let mut body = vec![SettingsCardBlock::Row(enable_row(
        entry, enabled, &onpress, cursor_id,
    ))];
    body.extend(blocks);
    if !actions.is_empty() {
        body.push(SettingsCardBlock::Footer(actions));
    }
    SettingsCardData {
        label: Some(service_name(entry).to_owned()),
        trail,
        body,
        ..SettingsCardData::default()
    }
}

/// A Service's painted name: the card's accessible name, and the name its
/// Enable row's switch carries.
fn service_name(entry: GuiServiceEntry) -> &'static str {
    match entry {
        GuiServiceEntry::Emby => "Emby",
        GuiServiceEntry::Audiobookshelf => "Audiobookshelf",
        GuiServiceEntry::Subsonic => "Subsonic",
        GuiServiceEntry::Feeds => "Feeds",
        GuiServiceEntry::Snapcast => "Snapcast",
    }
}

/// One Service page's Enable row (change `per-source-settings-pages`, design
/// D6): the row's label, the switch that shows the Service's `[services]` flag,
/// and the row's cursor fact. The Service names the row and its switch, so the
/// row takes no second name. The switch's press runs the row's entry
/// activation, so a press and Enter send the same command. Every Service page
/// paints it first, and a disabled Service's page keeps it live — the way the
/// keyboard turns the Service back on.
pub(crate) fn enable_row(
    entry: GuiServiceEntry,
    enabled: bool,
    onpress: &Callback<String>,
    cursor_id: Option<&str>,
) -> SettingsRowData {
    let id = entry_id::service_toggle(entry);
    let press_id = id.clone();
    let press = *onpress;
    SettingsRowData::new("Enable")
        .cursor(cursor_id == Some(id.as_str()))
        .divider(false)
        .slot(SettingsRowSlot::Switch(SettingsRowSwitch {
            label: format!("Enable {}", service_name(entry)),
            checked: enabled,
            onpress: Callback::new(move |()| press.call(press_id.clone())),
            attrs: vec![
                Attribute::new("data-settings-switch", "", None, false),
                Attribute::new("data-settings-entry", id, None, false),
            ],
        }))
}

/// The mark and state badge a Service section's title carries, `None` for a
/// section that is no Service's page.
pub(crate) fn section_head(
    content: &GuiSettingsContent,
) -> Option<(ServiceMark, SettingsCardState)> {
    match content {
        GuiSettingsContent::ServiceEmby { state, .. } => {
            Some((service_mark(GuiServiceEntry::Emby), service_state(state)))
        }
        GuiSettingsContent::ServiceAudiobookshelf { state, .. } => Some((
            service_mark(GuiServiceEntry::Audiobookshelf),
            service_state(state),
        )),
        GuiSettingsContent::ServiceSubsonic { state, .. } => Some((
            service_mark(GuiServiceEntry::Subsonic),
            service_state(state),
        )),
        GuiSettingsContent::ServiceFeeds { state, .. } => {
            Some((service_mark(GuiServiceEntry::Feeds), service_state(state)))
        }
        GuiSettingsContent::ServiceSnapcast { snapcast } => Some((
            service_mark(GuiServiceEntry::Snapcast),
            service_state(&snapcast.state),
        )),
        _ => None,
    }
}

/// A Service's state badge (the canvas state pill): the state's label in a 24 px
/// badge, with its tone as text, so one label grammar serves every state.
pub(crate) fn service_state(state: &str) -> SettingsCardState {
    let tone = match state.to_lowercase().as_str() {
        "ready" => PillTone::Success,
        "connecting" => PillTone::Source,
        "needs authentication" => PillTone::Partial,
        "unavailable" => PillTone::Destructive,
        _ => PillTone::Neutral,
    };
    SettingsCardState::new(state, tone).attrs(vec![Attribute::new(
        "data-settings-state-pill",
        state,
        None,
        false,
    )])
}

/// A Service's mark in its card head: each Service's own brand mark.
pub(crate) fn service_mark(entry: GuiServiceEntry) -> ServiceMark {
    match entry {
        GuiServiceEntry::Emby => ServiceMark::Emby,
        GuiServiceEntry::Audiobookshelf => ServiceMark::Audiobookshelf,
        GuiServiceEntry::Feeds => ServiceMark::Rss,
        GuiServiceEntry::Snapcast => ServiceMark::Snapcast,
        GuiServiceEntry::Subsonic => ServiceMark::Subsonic,
    }
}

/// One setup form's well (change `per-source-settings-pages`, design D10): the
/// card whose form it edits (the form the focus hold names), the fields over the
/// Service's draft, the required check's refusal, the running attempt's progress
/// text, and the entry id the content cursor rests on. Emby, Audiobookshelf, and
/// Snapcast paint every setup form through [`setup_well`]. A Save's or Test's
/// result paints no line here: it is a toast (change
/// `unify-service-setup-lifecycle`, design D5).
pub(in crate::window::components) struct SetupWell<'a> {
    /// The card whose form the well edits: its wire name marks the well, and it
    /// names the entry ids [`mark_fields`] gives the fields.
    pub card: SetupCard,
    /// The form's fields, in paint order, before `mark_fields` marks them.
    pub fields: Vec<SettingsWellField>,
    /// The required check's refusal, which paints under the field it names
    /// (design D11).
    pub refusal: Option<&'a FormRefusal>,
    /// The progress text of the Save or Test that runs, `None` for none (design
    /// D5): the well paints it as a neutral status.
    pub running: Option<&'a str>,
    /// The entry id the content cursor rests on.
    pub cursor_id: Option<&'a str>,
}

/// The one setup well every setup form paints (change
/// `per-source-settings-pages`, design D10): the fields in one grid, with the
/// focus facts the keyboard hold
/// reads. The well mounts with the page, so it takes no keyboard on mount: the
/// asked field takes the DOM focus while the content cursor's field entry has
/// asked for it (`focus_request`), and the field's own focus — a click into it
/// or a Tab onto it — asks for the keyboard with the hold (`mark_fields`).
///
/// The required check's refusal paints under the field whose rule name it
/// carries, and no other field paints it (design D11). A Save or Test that runs
/// paints its progress under the fields in the muted ink, as a neutral status
/// and never as the alert row (design D5): the well paints the same line for
/// every setup form.
pub(in crate::window::components) fn setup_well(
    settings: &SettingsState,
    well: SetupWell<'_>,
) -> SettingsWellData {
    let SetupWell {
        card,
        mut fields,
        refusal,
        running,
        cursor_id,
    } = well;
    let form = card.form();
    mark_fields(settings, &mut fields, card, form, cursor_id);
    for field in &mut fields {
        field.paint_refusal(refusal);
    }
    let focus_settings = settings.clone();
    let blur_settings = settings.clone();
    let any_required = fields.iter().any(SettingsWellField::required);
    let mut blocks: Vec<SettingsWellBlock> = vec![SettingsWellBlock::Grid(
        fields.into_iter().map(SettingsWellBlock::Field).collect(),
    )];
    // The attempt's progress, under the fields it runs over: a neutral status in
    // the muted ink, which no alert role marks (change
    // `unify-service-setup-lifecycle`, design D5).
    if let Some(running) = running {
        blocks.push(SettingsWellBlock::Notice(
            SettingsNotice::new(running, SettingsInk::Muted).attrs(vec![Attribute::new(
                "data-settings-setup-running",
                "",
                None,
                false,
            )]),
        ));
    }
    // The legend of the required mark, under the fields, as a web form paints
    // it.
    if any_required {
        blocks.push(SettingsWellBlock::Notice(
            SettingsNotice::new("* Required", SettingsInk::Muted).attrs(vec![Attribute::new(
                "data-settings-required-legend",
                "",
                None,
                false,
            )]),
        ));
    }
    SettingsWellData {
        blocks,
        on_focus_in: Some(Callback::new(move |()| {
            focus_settings.focus_settings_field(form);
        })),
        on_focus_out: Some(Callback::new(move |()| {
            blur_settings.blur_settings_field(form);
        })),
        attrs: vec![Attribute::new(
            "data-settings-setup",
            card.wire(),
            None,
            false,
        )],
    }
}

/// A disabled Service's settings well (change `per-source-settings-pages`,
/// design D8, D10): the line that names where the Service turns back on, then
/// the saved values as read-only boxes, marked with `marker`. Nothing here
/// accepts an edit, so a disabled page offers no field entry. Emby,
/// Audiobookshelf, Snapcast, and Feeds paint every disabled page through it.
pub(in crate::window::components) fn disabled_well(
    values: Vec<SettingsWellBlock>,
    marker: Attribute,
) -> SettingsWellData {
    let mut blocks = vec![SettingsWellBlock::Notice(
        SettingsNotice::new(DISABLED_NOTICE, SettingsInk::Muted).attrs(vec![Attribute::new(
            "data-settings-setup-inactive",
            "",
            None,
            false,
        )]),
    )];
    blocks.extend(values);
    SettingsWellData {
        blocks,
        attrs: vec![marker],
        ..SettingsWellData::default()
    }
}

/// The read-only values a disabled Emby, Audiobookshelf, or Subsonic page
/// paints: the saved server URL, then the saved username where the record
/// carries one (the Emby and Subsonic records carry the account's name;
/// Audiobookshelf has none, because its credential is an API key).
fn disabled_setup_values(setup: &GuiSettingsSetup) -> Vec<SettingsWellBlock> {
    let mut values = vec![disabled_value(
        "Server URL",
        setup.committed_server_url.clone(),
        "serverUrl",
    )];
    if !setup.committed_username.is_empty() {
        values.push(disabled_value(
            "Username",
            setup.committed_username.clone(),
            "username",
        ));
    }
    values
}

/// The hint a secret field paints over a saved credential (change
/// `unify-service-setup-lifecycle`, design D6): the field stays empty, and an
/// empty field keeps the credential the Service already holds.
const SAVED_CREDENTIAL_HINT: &str = "Saved – leave empty to keep";

/// The hint a secret field paints, where a saved credential covers the
/// connection: the field over a changed connection paints the label's own hint
/// instead, beside the required mark the same fact drives.
fn saved_credential_hint(saved: bool) -> Option<String> {
    saved.then(|| SAVED_CREDENTIAL_HINT.to_owned())
}

/// The field a form's refusal names, or `None` while the form reports none: the
/// one field whose next keystroke clears the refusal (change
/// `per-source-settings-pages`, design D11 *Timing*).
fn refused_field(refusal: Option<&FormRefusal>) -> Option<&'static str> {
    refusal.map(|refusal| refusal.field)
}

/// The Emby setup form's fields, over the window's field list, in
/// [`EMBY_SETUP_RULES`] order. The password field fills empty: an empty field
/// keeps the saved credential, which the field says with the saved-credential
/// hint while it covers the connection, and which covers the field's
/// requirement only while the fields still name the committed connection — the
/// fact the core's check reads (change `unify-service-setup-lifecycle`, design
/// D2, D4, D6). `refused` is the field the form's refusal names, whose next
/// keystroke clears it (design D11 *Timing*).
fn emby_setup_fields(
    settings: &SettingsState,
    committed: &GuiSettingsSetup,
    refused: Option<&'static str>,
) -> Vec<SettingsWellField> {
    let url_settings = settings.clone();
    let username_settings = settings.clone();
    let password_settings = settings.clone();
    let values = settings.setup_field_values(SetupCard::Emby);
    let server_url = field_value(&values, 0);
    let username = field_value(&values, 1);
    let password = field_value(&values, 2);
    let credential_present = committed.saved_setup.credential_present();
    let saved = credential_present
        && identity_unchanged(
            &committed.committed_server_url,
            &committed.committed_username,
            &server_url,
            &username,
        );
    vec![
        SettingsWellField::new(
            EMBY_SETUP_RULES[0],
            "Server URL",
            "Emby server URL",
            server_url,
            Callback::new(move |value: String| {
                url_settings.edit_setup_field(
                    SetupCard::Emby,
                    EMBY_SETUP_RULES[0].name,
                    refused,
                    value,
                );
            }),
        )
        .placeholder("http://emby:8096"),
        SettingsWellField::new(
            EMBY_SETUP_RULES[1],
            "Username",
            "Emby username",
            username,
            Callback::new(move |value: String| {
                username_settings.edit_setup_field(
                    SetupCard::Emby,
                    EMBY_SETUP_RULES[1].name,
                    refused,
                    value,
                );
            }),
        ),
        SettingsWellField::new(
            EMBY_SETUP_RULES[2],
            "Password",
            "Emby password",
            password,
            Callback::new(move |typed: String| {
                password_settings.edit_setup_field(
                    SetupCard::Emby,
                    EMBY_SETUP_RULES[2].name,
                    refused,
                    typed,
                );
            }),
        )
        .secret(true)
        .saved(saved)
        .hint(saved_credential_hint(saved))
        .reveal(
            settings.secret_shown(SetupCard::Emby, EMBY_SETUP_RULES[2].name),
            settings.reveal_secret(SetupCard::Emby, EMBY_SETUP_RULES[2].name),
        ),
    ]
}

/// The Audiobookshelf setup form's fields, over the window's field list, in
/// [`AUDIOBOOKSHELF_SETUP_RULES`] order. The API key field fills empty: an empty
/// field keeps the saved key, which the field says with the saved-credential
/// hint while it covers the connection, and which covers the field's
/// requirement only while the fields still name the committed server — the fact
/// the core's check reads (change `unify-service-setup-lifecycle`, design D2,
/// D4, D6). `refused` is the field the form's refusal names, whose next
/// keystroke clears it (design D11 *Timing*).
fn audiobookshelf_setup_fields(
    settings: &SettingsState,
    committed: &GuiSettingsSetup,
    refused: Option<&'static str>,
) -> Vec<SettingsWellField> {
    let url_settings = settings.clone();
    let key_settings = settings.clone();
    let values = settings.setup_field_values(SetupCard::Audiobookshelf);
    let server_url = field_value(&values, 0);
    let api_key = field_value(&values, 1);
    let credential_present = committed.saved_setup.credential_present();
    let saved = credential_present
        && identity_unchanged(&committed.committed_server_url, "", &server_url, "");
    vec![
        SettingsWellField::new(
            AUDIOBOOKSHELF_SETUP_RULES[0],
            "Server URL",
            "Audiobookshelf server URL",
            server_url,
            Callback::new(move |value: String| {
                url_settings.edit_setup_field(
                    SetupCard::Audiobookshelf,
                    AUDIOBOOKSHELF_SETUP_RULES[0].name,
                    refused,
                    value,
                );
            }),
        )
        .placeholder("http://audiobookshelf:13378"),
        SettingsWellField::new(
            AUDIOBOOKSHELF_SETUP_RULES[1],
            "API key",
            "Audiobookshelf API key",
            api_key,
            Callback::new(move |typed: String| {
                key_settings.edit_setup_field(
                    SetupCard::Audiobookshelf,
                    AUDIOBOOKSHELF_SETUP_RULES[1].name,
                    refused,
                    typed,
                );
            }),
        )
        .secret(true)
        .saved(saved)
        .hint(saved_credential_hint(saved))
        .reveal(
            settings.secret_shown(
                SetupCard::Audiobookshelf,
                AUDIOBOOKSHELF_SETUP_RULES[1].name,
            ),
            settings.reveal_secret(
                SetupCard::Audiobookshelf,
                AUDIOBOOKSHELF_SETUP_RULES[1].name,
            ),
        ),
    ]
}

/// The Subsonic setup form's fields, over the window's field list, in
/// [`SUBSONIC_SETUP_RULES`] order (change `add-subsonic-service`, design D9).
/// The form is Emby's shape: a server URL, an account name, and a password. The
/// password field fills empty: an empty field keeps the saved credential, which
/// the field says with the saved-credential hint while it covers the connection
/// — the fact the core's check reads (change `unify-service-setup-lifecycle`,
/// design D2, D4, D6). `refused` is the field the form's refusal names, whose
/// next keystroke clears it (design D11 *Timing*).
fn subsonic_setup_fields(
    settings: &SettingsState,
    committed: &GuiSettingsSetup,
    refused: Option<&'static str>,
) -> Vec<SettingsWellField> {
    let url_settings = settings.clone();
    let username_settings = settings.clone();
    let password_settings = settings.clone();
    let values = settings.setup_field_values(SetupCard::Subsonic);
    let server_url = field_value(&values, 0);
    let username = field_value(&values, 1);
    let password = field_value(&values, 2);
    let credential_present = committed.saved_setup.credential_present();
    let saved = credential_present
        && identity_unchanged(
            &committed.committed_server_url,
            &committed.committed_username,
            &server_url,
            &username,
        );
    vec![
        SettingsWellField::new(
            SUBSONIC_SETUP_RULES[0],
            "Server URL",
            "Subsonic server URL",
            server_url,
            Callback::new(move |value: String| {
                url_settings.edit_setup_field(
                    SetupCard::Subsonic,
                    SUBSONIC_SETUP_RULES[0].name,
                    refused,
                    value,
                );
            }),
        )
        .placeholder("https://music.example.com"),
        SettingsWellField::new(
            SUBSONIC_SETUP_RULES[1],
            "Username",
            "Subsonic username",
            username,
            Callback::new(move |value: String| {
                username_settings.edit_setup_field(
                    SetupCard::Subsonic,
                    SUBSONIC_SETUP_RULES[1].name,
                    refused,
                    value,
                );
            }),
        ),
        SettingsWellField::new(
            SUBSONIC_SETUP_RULES[2],
            "Password",
            "Subsonic password",
            password,
            Callback::new(move |typed: String| {
                password_settings.edit_setup_field(
                    SetupCard::Subsonic,
                    SUBSONIC_SETUP_RULES[2].name,
                    refused,
                    typed,
                );
            }),
        )
        .secret(true)
        .saved(saved)
        .hint(saved_credential_hint(saved))
        .reveal(
            settings.secret_shown(SetupCard::Subsonic, SUBSONIC_SETUP_RULES[2].name),
            settings.reveal_secret(SetupCard::Subsonic, SUBSONIC_SETUP_RULES[2].name),
        ),
    ]
}

/// One field's value in a card's list, or the empty value a field the fill has
/// not reached yet paints: the list always carries one value per field, and
/// this keeps a short one from panicking the paint.
fn field_value(values: &[String], index: usize) -> String {
    values.get(index).cloned().unwrap_or_default()
}

/// The setup form's three actions: Save submits every field, Test checks the
/// typed values against the Service without saving them, and Remove removes the
/// saved setup after its confirmation. Save and Test grey out while an attempt
/// runs, Remove greys out while no setup is saved, and every action greys out
/// while the Service is disabled (change `unify-service-setup-lifecycle`,
/// design D7). Save keeps its progress label and disabled state while the
/// validation runs.
///
/// The button set and its enabled facts are `service_setup`'s, the same ones
/// the content cursor's entries read, and each button's press runs the act
/// Enter on its entry runs (`SettingsState::run_service_footer`), so the
/// pointer and the keyboard cannot send different commands.
pub(in crate::window::components) fn form_actions(
    settings: &SettingsState,
    frame: &SectionRef<GuiSettingsFrame>,
    card: SetupCard,
    cursor_id: Option<&str>,
) -> Vec<SettingsActionData> {
    let facts = setup_facts(card, &frame.content);
    FOOTER_ACTIONS
        .iter()
        .map(|action| {
            let action = *action;
            let id = entry_id::service_footer(card, action);
            let kind = action.kind();
            let press_settings = settings.clone();
            SettingsActionData::new(
                action.label(facts.busy),
                kind,
                Callback::new(move |()| {
                    press_settings.run_service_footer(card, action);
                }),
            )
            .disabled(!footer_acts(card, action, &frame.content))
            .cursor(cursor_id == Some(id.as_str()))
            .attrs(vec![
                Attribute::new("data-settings-entry", id, None, false),
                Attribute::new("data-settings-button", kind.name(), None, false),
            ])
        })
        .collect()
}
