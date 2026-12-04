//! The Services section's window-content state (the Sources pane's visible
//! fields, `add-snapcast-service`): the draft edits the always-visible Emby
//! form keeps, the revert and clear that answer the form's Cancel and Clear,
//! and the footer's one act — the command Enter on a footer entry sends is the
//! command its press sends, and an unavailable button sends nothing. The
//! contracts of the card's own paint live beside the card; this module owns
//! the store.

use dioxus_native::prelude::{ReadableExt, WritableExt};

use crate::bridge::frame::settings::services::{GuiSettingsSnapcast, GuiSettingsSnapcastSetup};
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection};
use crate::gui_core::{GuiSettingsCommand, GuiSetupService, SnapcastSettingsCommand};
use crate::window::settings::entries::{entry_id, settings_entries};
use crate::window::settings::service_setup::{FooterAction, SetupCard};
use crate::window::settings::state::{SettingsForm, SettingsPane, SettingsState, entry_id_string};

use super::{Facts, frame, press, run, settings_commands};

/// Contract (the Sources pane's Clear action): Clear empties the Emby draft's
/// every field — the state a removal leaves the committed setup in — so the
/// form matches a removed setup and Save and Cancel grey out until the user
/// types.
#[test]
fn clear_empties_the_emby_draft() {
    let (facts, _rx) = run(|state: &SettingsState, facts: &Facts| {
        state.update_emby_setup(|draft| {
            draft.server_url = "https://emby.example.test".to_owned();
            draft.username = "viewer".to_owned();
            draft.password = "hunter2".to_owned();
        });
        state.clear_emby_setup_draft();
        let draft = state.ui.peek().emby_setup.clone();
        facts.lock().expect("facts").push(format!(
            "draft={draft:?} dirty={}",
            state.emby_setup_dirty("")
        ));
    });
    assert_eq!(
        facts,
        vec![
            "draft=Some(EmbySetupDraft { server_url: \"\", username: \"\", password: \"\" }) dirty=false"
                .to_owned()
        ]
    );
}

/// Contract (the Sources pane's Cancel action): Cancel reverts the Emby draft
/// to the committed server URL with the typed username and password cleared,
/// and sends the core's own cancel.
#[test]
fn cancel_reverts_the_emby_draft_and_sends_the_core_cancel() {
    let (facts, rx) = run(|state: &SettingsState, facts: &Facts| {
        state.update_emby_setup(|draft| {
            draft.server_url = "https://typed.example.test".to_owned();
            draft.password = "hunter2".to_owned();
        });
        state.cancel_emby_setup_form("https://emby.example.test");
        let draft = state.ui.peek().emby_setup.clone();
        facts.lock().expect("facts").push(format!(
            "draft={draft:?} dirty={}",
            state.emby_setup_dirty("https://emby.example.test")
        ));
    });

    assert_eq!(
        facts,
        vec![
            "draft=Some(EmbySetupDraft { server_url: \"https://emby.example.test\", username: \"\", password: \"\" }) dirty=false"
                .to_owned()
        ]
    );
    assert_eq!(
        settings_commands(&rx),
        [GuiSettingsCommand::CancelSetup {
            service: GuiSetupService::Emby,
        }],
        "the core's form reverts with the draft"
    );
}

/// The Snapcast page's content over one card, configured or not: the card
/// carries a setup well and a footer, so the content lists both.
fn snapcast_content(host: Option<&str>) -> GuiSettingsContent {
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
            setup: GuiSettingsSnapcastSetup {
                host: host.map_or_else(String::new, str::to_owned),
                port: host.map_or_else(String::new, |_| "1780".to_owned()),
                committed: [
                    host.map_or_else(String::new, str::to_owned),
                    host.map_or_else(String::new, |_| "1780".to_owned()),
                    String::new(),
                    String::new(),
                    String::new(),
                ],
                ..GuiSettingsSnapcastSetup::default()
            },
        }),
    }
}

/// The Snapcast page's frame over `content`.
fn snapcast_frame(content: GuiSettingsContent) -> GuiSettingsFrame {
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
        state.ask_settings_field(SettingsForm::SnapcastPreferences, "snapclientHost");
        state.sync_settings_frame(Some(&carried));
        let ui = state.ui.peek();
        facts.lock().expect("facts").push(format!(
            "holds={} asked={}",
            ui.text_field == Some(SettingsForm::SnapcastPreferences),
            ui.focus_request
                .as_ref()
                .is_some_and(|ask| ask.form == SettingsForm::SnapcastPreferences)
        ));
    });

    assert_eq!(facts, vec!["holds=true asked=true".to_owned()]);
}

/// Put the keyboard on the content entry `id`, as a movement key would.
fn cursor_on(state: &SettingsState, content: &GuiSettingsContent, id: &str) {
    let entries = settings_entries(content, &[]);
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
        let entries = settings_entries(&content, &[]);
        state.press_settings_entry(&entries, &press_id, &content);
    });
    let (facts, entered) = run(move |state: &SettingsState, facts: &Facts| {
        let content = snapcast_content(Some("music.local"));
        let carried = snapcast_frame(content.clone());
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
        [GuiSettingsCommand::Snapcast(
            SnapcastSettingsCommand::Test {
                host: "music.local".to_owned(),
                port: "1780".to_owned(),
            }
        )],
        "the press sends the card's own command"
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
        let id = entry_id::service_footer(SetupCard::Snapcast, FooterAction::Test);
        cursor_on(state, &content, &id);
        press(state, facts, "enter", "Enter", &carried);
        let entries = settings_entries(&content, &[]);
        state.press_settings_entry(&entries, &id, &content);
    });

    assert_eq!(facts, vec!["enter=Handled".to_owned()]);
    assert!(
        settings_commands(&rx).is_empty(),
        "no saved setup leaves Test unavailable, so neither path sends"
    );
}
