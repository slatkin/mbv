//! The Service pages' window-content state (the connection page's visible
//! fields, `add-snapcast-service`): each page's field values and the fill and
//! keystrokes that write them (change `unify-service-setup-lifecycle`, design
//! D2, D4), and the footer's one act — the command Enter on a footer entry
//! sends is the command its press sends, and an unavailable button sends
//! nothing. The contracts of the card's own paint live beside the card; this
//! module owns the store.

use dioxus_native::prelude::{ReadableExt, WritableExt};
use mbv_client_core::forms::{FormRefusal, LAYOUT_ALBUM_ONLY, LAYOUT_GROUPED};
use rstest::rstest;

use crate::bridge::frame::settings::feeds::GuiSettingsFeed;
use crate::bridge::frame::settings::services::{
    GuiServiceEntry, GuiSettingsSetup, GuiSettingsSnapcast, GuiSettingsSnapcastSetup,
};
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection};
use crate::gui_core::{GuiSettingsCommand, GuiSetupAttempt, GuiSetupService, SetupSecret};
use crate::window::settings::entries::{entry_id, settings_entries};
use crate::window::settings::service_setup::{
    FooterAction, PickChoice, SetupCard, empty_values, field_index, footer_acts, layout_field,
    pick_choice, pick_menu, snapclient_player,
};
use crate::window::settings::state::{SettingsForm, SettingsPane, SettingsState, entry_id_string};

use super::{Facts, frame, press, run, settings_commands};

/// A connection page's frame over `content`.
pub(super) fn emby_frame(content: GuiSettingsContent) -> GuiSettingsFrame {
    frame(
        GuiSettingsSection::ServiceEmby,
        &[GuiSettingsSection::ServiceEmby],
        content,
    )
}

/// The Emby fields one Save or Test sends, as the window holds them.
pub(super) fn emby_fields(state: &SettingsState) -> String {
    format!("{:?}", state.setup_field_values(SetupCard::Emby))
}

/// Show the Emby page over `committed`, then type a username and a password
/// into its form, as the user's keystrokes would.
pub(super) fn show_and_type_emby(state: &SettingsState, committed: &GuiSettingsSetup) {
    state.sync_settings_frame(Some(&emby_frame(connection_page(committed.clone()))));
    state.edit_setup_field(SetupCard::Emby, "username", None, "typed".to_owned());
    state.edit_setup_field(SetupCard::Emby, "password", None, "hunter2".to_owned());
}

/// A saved Emby connection: the server URL and the account name the fill seeds
/// from, and no credential, because no frame carries one.
pub(super) fn saved_emby() -> GuiSettingsSetup {
    GuiSettingsSetup {
        committed_server_url: "https://emby.example.test".to_owned(),
        committed_username: "Ada".to_owned(),
        saved_setup: crate::bridge::frame::settings::services::SavedSetup::WithCredential,
        ..GuiSettingsSetup::default()
    }
}

/// The Snapcast page's content over one card, configured or not: the card
/// carries a setup well and a footer, so the content lists both.
pub(super) fn snapcast_content(host: Option<&str>) -> GuiSettingsContent {
    GuiSettingsContent::ServiceSnapcast {
        snapcast: Box::new(GuiSettingsSnapcast {
            state: host.map_or_else(|| "Not configured".to_owned(), |_| "Ready".to_owned()),
            enabled: true,
            host: host.map(str::to_owned),
            port: host.map(|_| 1780),
            play_here: false,
            snapclient_host: None,
            snapclient_port: None,
            snapclient_player: mbv_config::Player::Alsa,
            snapclient_mixer: None,
            snapclient_soundcard: None,
            snapclient_latency_ms: None,
            tls: false,
            saved: 0,
            setup: GuiSettingsSnapcastSetup {
                host: host.map_or_else(String::new, str::to_owned),
                port: host.map_or_else(String::new, |_| "1780".to_owned()),
                committed: [
                    host.map_or_else(String::new, str::to_owned),
                    host.map_or_else(String::new, |_| "1780".to_owned()),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    mbv_config::Player::Pulse.as_str().to_owned(),
                    String::new(),
                ],
                ..GuiSettingsSnapcastSetup::default()
            },
        }),
    }
}

/// The Snapcast page's frame over `content`.
pub(super) fn snapcast_frame(content: GuiSettingsContent) -> GuiSettingsFrame {
    frame(
        GuiSettingsSection::ServiceSnapcast,
        &[GuiSettingsSection::ServiceSnapcast],
        content,
    )
}

/// Contract (change `per-source-settings-pages`, the Snapcast page's holds): a
/// frame that arrives while the Snapcast page shows keeps the text field the
/// keyboard holds and the ask that put it there — the page's Snapclient fields
/// save each keystroke and echo back into the frame, so a fold that dropped
/// the hold would take the keyboard out of the field mid-edit.
#[test]
fn a_snapcast_frame_keeps_the_snapcast_hold() {
    let (facts, _rx) = run(|state: &SettingsState, facts: &Facts| {
        let carried = snapcast_frame(snapcast_content(Some("music.local")));
        state.sync_settings_frame(Some(&carried));
        state.ask_settings_field(SettingsForm::SnapcastSetup, "snapclientHost");
        state.sync_settings_frame(Some(&carried));
        let ui = state.ui.peek();
        facts.lock().expect("facts").push(format!(
            "holds={} asked={}",
            ui.text_field == Some(SettingsForm::SnapcastSetup),
            ui.focus_request
                .as_ref()
                .is_some_and(|ask| ask.form == SettingsForm::SnapcastSetup)
        ));
    });

    assert_eq!(facts, vec!["holds=true asked=true".to_owned()]);
}

/// Put the keyboard on the content entry `id`, as a movement key would. The
/// entries resolve the Snapcast form's player from the window's own field list,
/// as the production builder does, so the cursor's index is the one the key
/// router walks.
fn cursor_on(state: &SettingsState, content: &GuiSettingsContent, id: &str) {
    let form_player = snapclient_player(&state.setup_field_values(SetupCard::Snapcast));
    let entries = settings_entries(content, &[], Some(form_player), None);
    let index = entries
        .iter()
        .position(|entry| entry_id_string(entry) == id)
        .expect("the entry is in the content");
    let mut ui = state.ui;
    ui.with_mut(|ui| {
        ui.pane = SettingsPane::Content;
        ui.content_cursor = index;
    });
}

/// Contract (the Services footer's one act, PR 1091 review): Enter on a footer
/// button sends exactly the command the button's press sends.
#[test]
fn enter_on_a_footer_button_sends_what_its_press_sends() {
    let test_id = entry_id::service_footer(SetupCard::Snapcast, FooterAction::Test);
    let press_id = test_id.clone();
    let (_, pressed) = run(move |state: &SettingsState, _facts: &Facts| {
        let content = snapcast_content(Some("music.local"));
        state.sync_settings_frame(Some(&snapcast_frame(content.clone())));
        let entries = settings_entries(&content, &[], None, None);
        state.press_settings_entry(&entries, &press_id, &content);
    });
    let (facts, entered) = run(move |state: &SettingsState, facts: &Facts| {
        let content = snapcast_content(Some("music.local"));
        let carried = snapcast_frame(content.clone());
        state.sync_settings_frame(Some(&carried));
        cursor_on(state, &content, &test_id);
        press(state, facts, "enter", "Enter", &carried);
    });

    assert_eq!(facts, vec!["enter=Handled".to_owned()]);
    let pressed_commands = settings_commands(&pressed);
    let entered_commands = settings_commands(&entered);
    assert_eq!(
        entered_commands, pressed_commands,
        "the keyboard sends what the press sends"
    );
    assert_eq!(
        pressed_commands,
        [GuiSettingsCommand::SetupTest {
            service: GuiSetupService::Snapcast,
            fields: [
                "music.local",
                "1780",
                "",
                "",
                "",
                "",
                "",
                "",
                "",
                "pulse",
                "",
            ]
            .map(|value| SetupSecret::new(value.to_owned()))
            .to_vec(),
        }],
        "the press sends the card's own command, carrying every field"
    );
}

/// Contract (spec `gui-settings-screen` *Save and Test SHALL be available
/// whenever no attempt runs*, change `unify-service-setup-lifecycle` row 4.3):
/// Test checks the typed fields with no saved setup behind them, so a form the
/// user has only filled still runs.
#[test]
fn test_runs_with_no_saved_setup() {
    let (_, rx) = run(|state: &SettingsState, _facts: &Facts| {
        let content = snapcast_content(None);
        let entries = settings_entries(&content, &[], None, None);
        state.press_settings_entry(
            &entries,
            &entry_id::service_footer(SetupCard::Snapcast, FooterAction::Test),
            &content,
        );
    });

    assert_eq!(
        settings_commands(&rx),
        [GuiSettingsCommand::SetupTest {
            service: GuiSetupService::Snapcast,
            fields: ["", "", "", "", "", "", "", "", "", "", ""]
                .map(|value| SetupSecret::new(value.to_owned()))
                .to_vec(),
        }],
        "no saved setup leaves Test available, so it sends the card's fields"
    );
}

/// Contract (the Services footer's disabled state, PR 1091 review): a button
/// the card paints unavailable refuses activation, so Enter sends nothing —
/// and a press on it sends nothing either.
#[test]
fn a_disabled_footer_button_refuses_activation() {
    let (facts, rx) = run(|state: &SettingsState, facts: &Facts| {
        let content = snapcast_content(None);
        let carried = snapcast_frame(content.clone());
        let id = entry_id::service_footer(SetupCard::Snapcast, FooterAction::Remove);
        cursor_on(state, &content, &id);
        press(state, facts, "enter", "Enter", &carried);
        let entries = settings_entries(&content, &[], None, None);
        state.press_settings_entry(&entries, &id, &content);
    });

    assert_eq!(facts, vec!["enter=Handled".to_owned()]);
    assert!(
        settings_commands(&rx).is_empty(),
        "no saved setup leaves Remove unavailable, so neither path sends"
    );
}

/// Contract (spec `gui-settings-screen` *Save and Test SHALL be available
/// whenever no attempt runs*, PR 1128 review): a running Test is an attempt —
/// the core's Test submits set the progress fact alone, never `busy` — so Save
/// and Test both refuse while it runs, and neither Enter nor press sends.
#[test]
fn a_running_test_disables_save_and_test() {
    let (facts, rx) = run(|state: &SettingsState, facts: &Facts| {
        let mut content = snapcast_content(Some("music.local"));
        if let GuiSettingsContent::ServiceSnapcast { snapcast } = &mut content {
            snapcast.setup.attempt = GuiSetupAttempt::Testing;
        }
        let carried = snapcast_frame(content.clone());
        state.sync_settings_frame(Some(&carried));
        let save_id = entry_id::service_footer(SetupCard::Snapcast, FooterAction::Save);
        let test_id = entry_id::service_footer(SetupCard::Snapcast, FooterAction::Test);
        cursor_on(state, &content, &save_id);
        press(state, facts, "enter", "Enter", &carried);
        let entries = settings_entries(&content, &[], None, None);
        state.press_settings_entry(&entries, &test_id, &content);
        facts.lock().expect("facts").push(format!(
            "save={} test={} remove={}",
            footer_acts(SetupCard::Snapcast, FooterAction::Save, &content),
            footer_acts(SetupCard::Snapcast, FooterAction::Test, &content),
            footer_acts(SetupCard::Snapcast, FooterAction::Remove, &content),
        ));
    });

    assert_eq!(
        facts,
        vec![
            "enter=Handled".to_owned(),
            "save=false test=false remove=true".to_owned()
        ],
        "a running Test leaves Save and Test refusing; Remove still answers the saved setup"
    );
    assert!(
        settings_commands(&rx).is_empty(),
        "neither the Enter nor the press on a refused button sends"
    );
}

/// The entries builder's view of `content`: the ids the content cursor walks,
/// in the order it walks them.
fn entry_ids(content: &GuiSettingsContent) -> Vec<String> {
    settings_entries(content, &[], None, None)
        .iter()
        .map(entry_id_string)
        .collect()
}

/// One connection page's content over `setup`.
pub(super) fn connection_page(setup: GuiSettingsSetup) -> GuiSettingsContent {
    GuiSettingsContent::ServiceEmby {
        state: "Ready".to_owned(),
        setup,
    }
}

/// The Audiobookshelf page's content over `setup`.
fn audiobookshelf_page(setup: GuiSettingsSetup) -> GuiSettingsContent {
    GuiSettingsContent::ServiceAudiobookshelf {
        state: "Ready".to_owned(),
        setup,
    }
}

/// The Subsonic page's content over `setup` (change `add-subsonic-service`,
/// design D9).
fn subsonic_page(setup: GuiSettingsSetup) -> GuiSettingsContent {
    GuiSettingsContent::ServiceSubsonic {
        state: "Ready".to_owned(),
        setup,
    }
}

/// One connection page's form facts, with a saved setup, as `enabled` leaves
/// them.
fn page_setup(enabled: bool) -> GuiSettingsSetup {
    GuiSettingsSetup {
        enabled,
        saved_setup: crate::bridge::frame::settings::services::SavedSetup::WithCredential,
        ..GuiSettingsSetup::default()
    }
}

/// The Filesystem page over one readable folder, as `enabled` leaves it
/// (change `add-filesystem-service`, task 7.5).
pub(super) fn filesystem_page(enabled: bool) -> GuiSettingsContent {
    GuiSettingsContent::ServiceFilesystem {
        state: "Ready".to_owned(),
        folders: vec![
            crate::bridge::frame::settings::filesystem::GuiSettingsFolder {
                path: "/music".to_owned(),
                readable: true,
            },
        ],
        enabled,
        layout: mbv_client_core::forms::LAYOUT_GROUPED.to_owned(),
        name: None,
    }
}

/// The Feeds page over one subscription and `enabled`.
fn feeds_page(enabled: bool) -> GuiSettingsContent {
    GuiSettingsContent::ServiceFeeds {
        state: "Ready".to_owned(),
        subscriptions: vec![GuiSettingsFeed {
            name: "News".to_owned(),
            url: "https://example.test/feed".to_owned(),
            kind: mbv_queue::FeedKind::Audio,
        }],
        adding: false,
        enabled,
    }
}

/// The Snapcast page over a saved Alsa setup, as `enabled` leaves it.
fn snapcast_page(enabled: bool) -> GuiSettingsContent {
    GuiSettingsContent::ServiceSnapcast {
        snapcast: Box::new(GuiSettingsSnapcast {
            state: "Ready".to_owned(),
            enabled,
            host: Some("music.local".to_owned()),
            port: Some(1780),
            snapclient_player: mbv_config::Player::Alsa,
            ..GuiSettingsSnapcast::default()
        }),
    }
}

/// Contract (spec `gui-settings-screen` *Each Service's page toggles its
/// enablement* and *Each Service has its own page under Services*, change
/// `per-source-settings-pages` rows 6.2): the content cursor walks exactly the
/// controls each page paints, in the paint order — the Enable row first, a
/// form's fields before its footer buttons, and a disabled Service's read-only
/// page left with its Enable row and the buttons. One `#[case]` per page and
/// flag.
#[rstest]
#[case::connection_page_enabled(
    connection_page(page_setup(true)),
    vec![
        entry_id::service_toggle(GuiServiceEntry::Emby),
        entry_id::service_field(SetupCard::Emby, "serverUrl"),
        entry_id::service_field(SetupCard::Emby, "username"),
        entry_id::service_field(SetupCard::Emby, "password"),
        entry_id::service_reveal(SetupCard::Emby, "password"),
        entry_id::service_field(SetupCard::Emby, "embyLayout"),
        entry_id::service_footer(SetupCard::Emby, FooterAction::Remove),
        entry_id::service_footer(SetupCard::Emby, FooterAction::Test),
        entry_id::service_footer(SetupCard::Emby, FooterAction::Save),
    ]
)]
#[case::connection_page_disabled(
    connection_page(page_setup(false)),
    vec![
        entry_id::service_toggle(GuiServiceEntry::Emby),
        entry_id::service_footer(SetupCard::Emby, FooterAction::Remove),
        entry_id::service_footer(SetupCard::Emby, FooterAction::Test),
        entry_id::service_footer(SetupCard::Emby, FooterAction::Save),
    ]
)]
#[case::audiobookshelf_page_enabled(
    audiobookshelf_page(page_setup(true)),
    vec![
        entry_id::service_toggle(GuiServiceEntry::Audiobookshelf),
        entry_id::service_field(SetupCard::Audiobookshelf, "serverUrl"),
        entry_id::service_field(SetupCard::Audiobookshelf, "apiKey"),
        entry_id::service_reveal(SetupCard::Audiobookshelf, "apiKey"),
        entry_id::service_footer(SetupCard::Audiobookshelf, FooterAction::Remove),
        entry_id::service_footer(SetupCard::Audiobookshelf, FooterAction::Test),
        entry_id::service_footer(SetupCard::Audiobookshelf, FooterAction::Save),
    ]
)]
#[case::subsonic_page_enabled(
    subsonic_page(page_setup(true)),
    vec![
        entry_id::service_toggle(GuiServiceEntry::Subsonic),
        entry_id::service_field(SetupCard::Subsonic, "serverUrl"),
        entry_id::service_field(SetupCard::Subsonic, "username"),
        entry_id::service_field(SetupCard::Subsonic, "password"),
        entry_id::service_reveal(SetupCard::Subsonic, "password"),
        entry_id::service_field(SetupCard::Subsonic, "subsonicLayout"),
        entry_id::service_footer(SetupCard::Subsonic, FooterAction::Remove),
        entry_id::service_footer(SetupCard::Subsonic, FooterAction::Test),
        entry_id::service_footer(SetupCard::Subsonic, FooterAction::Save),
    ]
)]
#[case::subsonic_page_disabled(
    subsonic_page(page_setup(false)),
    vec![
        entry_id::service_toggle(GuiServiceEntry::Subsonic),
        entry_id::service_footer(SetupCard::Subsonic, FooterAction::Remove),
        entry_id::service_footer(SetupCard::Subsonic, FooterAction::Test),
        entry_id::service_footer(SetupCard::Subsonic, FooterAction::Save),
    ]
)]
// The Filesystem page's disabled list is the `gui_settings_filesystem` test's
// contract: it builds the page from the App rather than from a fixture.
#[case::filesystem_page_enabled(
    filesystem_page(true),
    vec![
        entry_id::service_toggle(GuiServiceEntry::Filesystem),
        entry_id::filesystem_add(),
        entry_id::filesystem_remove("/music"),
        entry_id::filesystem_layout(),
    ]
)]
#[case::feeds_page_enabled(
    feeds_page(true),
    vec![
        entry_id::service_toggle(GuiServiceEntry::Feeds),
        entry_id::feed_add(),
        entry_id::feed("https://example.test/feed"),
        entry_id::feed_remove("https://example.test/feed"),
    ]
)]
#[case::feeds_page_disabled(
    feeds_page(false),
    vec![entry_id::service_toggle(GuiServiceEntry::Feeds)]
)]
#[case::snapcast_page_enabled(
    snapcast_page(true),
    vec![
        entry_id::service_toggle(GuiServiceEntry::Snapcast),
        entry_id::service_field(SetupCard::Snapcast, "snapcastHost"),
        entry_id::service_field(SetupCard::Snapcast, "snapcastPort"),
        entry_id::service_field(SetupCard::Snapcast, "snapcastCaFile"),
        entry_id::service_field(SetupCard::Snapcast, "snapcastCertFile"),
        entry_id::service_field(SetupCard::Snapcast, "snapcastKeyFile"),
        entry_id::service_field(SetupCard::Snapcast, "snapclientHost"),
        entry_id::service_field(SetupCard::Snapcast, "snapclientPort"),
        entry_id::service_field(SetupCard::Snapcast, "snapclientSoundcard"),
        entry_id::service_field(SetupCard::Snapcast, "snapclientLatency"),
        entry_id::service_field(SetupCard::Snapcast, "snapclientPlayer"),
        entry_id::service_field(SetupCard::Snapcast, "snapclientMixer"),
        entry_id::service_footer(SetupCard::Snapcast, FooterAction::Remove),
        entry_id::service_footer(SetupCard::Snapcast, FooterAction::Test),
        entry_id::service_footer(SetupCard::Snapcast, FooterAction::Save),
    ]
)]
#[case::snapcast_page_disabled(
    snapcast_page(false),
    vec![
        entry_id::service_toggle(GuiServiceEntry::Snapcast),
        entry_id::service_footer(SetupCard::Snapcast, FooterAction::Remove),
        entry_id::service_footer(SetupCard::Snapcast, FooterAction::Test),
        entry_id::service_footer(SetupCard::Snapcast, FooterAction::Save),
    ]
)]
fn each_page_lists_its_controls_in_paint_order(
    #[case] content: GuiSettingsContent,
    #[case] expected: Vec<String>,
) {
    assert_eq!(entry_ids(&content), expected);
}

/// Contract (change `unify-service-setup-lifecycle`, design D9; spec
/// `gui-settings-screen` *Each Service has its own page under Services*): each
/// Service's Library layout field is a pick over the two layouts, opening on the
/// layout its own form holds and writing that Service's field — the Emby page's
/// pick as much as the Subsonic page's.
#[rstest]
#[case::emby(SetupCard::Emby)]
#[case::subsonic(SetupCard::Subsonic)]
fn each_layout_pick_opens_on_the_forms_layout_and_writes_its_field(#[case] card: SetupCard) {
    let field = layout_field(card).expect("the card's form carries a Library layout pick");
    let mut values = empty_values(card);
    let index = field_index(card, field).expect("the pick is a field of the form");
    values[index] = LAYOUT_GROUPED.to_owned();

    let menu = pick_menu(field, &values).expect("a layout field opens a menu");

    assert_eq!(menu.field, field, "the menu names the field it writes");
    assert_eq!(
        menu.cursor, 0,
        "the menu opens on the layout the form holds"
    );
    assert_eq!(
        pick_choice(field, 1),
        Some(PickChoice::FormField {
            card,
            value: LAYOUT_ALBUM_ONLY.to_owned(),
        }),
        "the second row writes the album-only layout into the card's own field"
    );
}

/// Contract (change `unify-service-setup-lifecycle` row 6.2, design D2, D9;
/// spec `subsonic-music-library` *The setup form carries the Library layout*):
/// the Subsonic form's Library layout pick is a field of the form — Enter on its
/// entry opens its menu on the layout the form shows, Up and Down walk the
/// layouts, and Enter chooses one into the form's own field. The choice sends
/// nothing: a Save is what carries it to the core.
#[test]
fn the_layout_pick_changes_the_form_and_sends_nothing() {
    let content = subsonic_page(GuiSettingsSetup {
        layout: "group,album".to_owned(),
        ..page_setup(true)
    });
    let carried = frame(
        GuiSettingsSection::ServiceSubsonic,
        &[GuiSettingsSection::ServiceSubsonic],
        content.clone(),
    );
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        state.sync_settings_frame(Some(&carried));
        cursor_on(
            state,
            &content,
            &entry_id::service_field(SetupCard::Subsonic, "subsonicLayout"),
        );
        press(state, facts, "open", "Enter", &carried);
        let open = state
            .ui
            .peek()
            .choice_menu
            .map(|menu| (menu.field, menu.cursor));
        facts
            .lock()
            .expect("facts")
            .push(format!("opened={open:?}"));
        press(state, facts, "down", "ArrowDown", &carried);
        press(state, facts, "choose", "Enter", &carried);
        facts.lock().expect("facts").push(format!(
            "{:?}",
            state.setup_field_values(SetupCard::Subsonic)
        ));
        facts
            .lock()
            .expect("facts")
            .push(format!("closed={:?}", state.ui.peek().choice_menu));
    });

    assert_eq!(
        facts,
        vec![
            "open=Handled".to_owned(),
            "opened=Some((\"subsonicLayout\", 0))".to_owned(),
            "down=Handled".to_owned(),
            "choose=Handled".to_owned(),
            "[\"\", \"\", \"\", \"album\"]".to_owned(),
            "closed=None".to_owned(),
        ],
        "the pick opens on the layout in force, and the row chosen writes the form's field"
    );
    assert!(
        settings_commands(&rx).is_empty(),
        "a pick's choice sends nothing: the form carries it to the Save"
    );
}

/// Contract (change `unify-service-setup-lifecycle`, design D8, spec
/// `gui-settings-screen` *Esc in a setup field returns the keyboard to the
/// page*): Esc in a setup field only leaves the field, so every typed value
/// stays and the keyboard returns to the page.
#[test]
fn esc_in_a_setup_field_keeps_the_typed_values() {
    let (facts, rx) = run(|state: &SettingsState, facts: &Facts| {
        let carried = emby_frame(connection_page(saved_emby()));
        show_and_type_emby(state, &saved_emby());
        state.ask_settings_field(SettingsForm::EmbySetup, "password");
        press(state, facts, "escape", "Escape", &carried);
        let holds = state.ui.peek().text_field.is_some();
        facts.lock().expect("facts").push(format!("holds={holds}"));
        facts.lock().expect("facts").push(emby_fields(state));
    });
    assert_eq!(
        facts,
        vec![
            "escape=Handled".to_owned(),
            "holds=false".to_owned(),
            "[\"https://emby.example.test\", \"typed\", \"hunter2\", \"\"]".to_owned(),
        ],
        "the keyboard leaves the field and the values stay"
    );
    assert!(
        settings_commands(&rx).is_empty(),
        "Esc in a setup field sends nothing"
    );
}

/// Contract (change `unify-service-setup-lifecycle`, design D8): Esc from the
/// content hands the keyboard to the sidebar and changes no setup field.
#[test]
fn esc_from_the_content_changes_no_setup_field() {
    let (facts, rx) = run(|state: &SettingsState, facts: &Facts| {
        let carried = emby_frame(connection_page(saved_emby()));
        show_and_type_emby(state, &saved_emby());
        // The content holds the keyboard, as it does once the page is chosen.
        let mut ui = state.ui;
        ui.with_mut(|ui| ui.pane = SettingsPane::Content);
        press(state, facts, "escape", "Escape", &carried);
        let pane = state.ui.peek().pane;
        facts.lock().expect("facts").push(format!("pane={pane:?}"));
        facts.lock().expect("facts").push(emby_fields(state));
    });
    assert_eq!(
        facts,
        vec![
            "escape=Handled".to_owned(),
            "pane=Sidebar".to_owned(),
            "[\"https://emby.example.test\", \"typed\", \"hunter2\", \"\"]".to_owned(),
        ],
        "Esc leaves the content and keeps the fields"
    );
    assert!(
        settings_commands(&rx).is_empty(),
        "Esc from the content cancels nothing"
    );
}

/// The Emby page's content carrying the refusal its required check raised over
/// the empty server URL field (design D11).
fn refused_emby_page() -> GuiSettingsContent {
    connection_page(GuiSettingsSetup {
        refusal: Some(FormRefusal::at("serverUrl", "Server URL is required")),
        ..page_setup(true)
    })
}

/// Contract (design D11 *Timing*): a frame that reports a refusal moves the
/// content cursor and the DOM focus to the field it names.
#[test]
fn a_refusal_moves_the_cursor_and_the_focus_to_its_field() {
    let (facts, _rx) = run(|state: &SettingsState, facts: &Facts| {
        state.sync_settings_frame(Some(&frame(
            GuiSettingsSection::ServiceEmby,
            &[GuiSettingsSection::ServiceEmby],
            refused_emby_page(),
        )));
        let ui = state.ui.peek();
        facts
            .lock()
            .expect("facts")
            .push(format!("cursor={}", ui.content_cursor));
        facts.lock().expect("facts").push(format!(
            "asked={}",
            ui.focus_request
                .as_ref()
                .is_some_and(|ask| ask.focuses(SettingsForm::EmbySetup, "serverUrl"))
        ));
        facts.lock().expect("facts").push(format!(
            "holds={}",
            ui.text_field == Some(SettingsForm::EmbySetup)
        ));
    });

    assert_eq!(
        facts,
        vec![
            "cursor=1".to_owned(),
            "asked=true".to_owned(),
            "holds=true".to_owned(),
        ],
        "the refused field's entry carries the cursor, and the keyboard is in the field"
    );
}

/// Contract (design D11 *Timing*): the move happens once per refusal, so the
/// frames that keep arriving while the refusal stands leave the user's own
/// cursor where they put it.
#[test]
fn a_reported_refusal_moves_the_cursor_once() {
    let (facts, _rx) = run(|state: &SettingsState, facts: &Facts| {
        let content = refused_emby_page();
        let carried = frame(
            GuiSettingsSection::ServiceEmby,
            &[GuiSettingsSection::ServiceEmby],
            content.clone(),
        );
        state.sync_settings_frame(Some(&carried));
        cursor_on(
            state,
            &content,
            &entry_id::service_footer(SetupCard::Emby, FooterAction::Save),
        );
        state.sync_settings_frame(Some(&carried));
        // The cursor's entry, not its index: a page that grows a control moves
        // every index below it.
        let entries = settings_entries(&content, &[], None, None);
        let cursor = state.ui.peek().content_cursor.min(entries.len() - 1);
        facts
            .lock()
            .expect("facts")
            .push(entry_id_string(&entries[cursor]));
    });

    assert_eq!(
        facts,
        vec![entry_id::service_footer(
            SetupCard::Emby,
            FooterAction::Save
        )],
        "the repeated frame leaves the user's cursor on the button they put it on"
    );
}

/// Contract (design D11 *Timing*): the refused field's own keystroke asks the
/// core to drop its refusal, and a keystroke in another field sends nothing —
/// the refusal lives in the core's form, so the core decides which field clears
/// it. An empty edit stands for the keystroke: the clear keys on the field's
/// name.
#[rstest]
#[case::another_field("username", "serverUrl", Vec::new())]
#[case::the_refused_field(
    "serverUrl",
    "serverUrl",
    vec![GuiSettingsCommand::ClearSetupRefusal {
        service: GuiSetupService::Emby,
        field: "serverUrl".to_owned(),
    }]
)]
fn a_keystroke_clears_the_setup_refusal_only_in_the_field_it_names(
    #[case] typed: &'static str,
    #[case] refused: &'static str,
    #[case] expected: Vec<GuiSettingsCommand>,
) {
    let (_, rx) = run(move |state: &SettingsState, _facts: &Facts| {
        state.edit_setup_field(SetupCard::Emby, typed, Some(refused), String::new());
    });

    assert_eq!(settings_commands(&rx), expected);
}
