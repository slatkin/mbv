//! The setup fields' fill contracts (change `unify-service-setup-lifecycle`,
//! design D4): a page fills from the saved values when it first shows, when the
//! screen opens, and when the saved count rises; a committed value that arrives
//! with no raised count backfills its empty field while the keyboard is not in
//! the card's form; and nothing else fills, so a failed Save keeps the typed
//! values. The fixtures are `services`' and the harness is the parent's.

use rstest::rstest;

use crate::bridge::frame::settings::services::GuiSettingsSetup;
use crate::window::settings::service_setup::SetupCard;
use crate::window::settings::state::{SettingsForm, SettingsState};

use super::services::{
    connection_page, emby_fields, emby_frame, saved_emby, show_and_type_emby, snapcast_content,
    snapcast_frame,
};
use super::{Facts, run};

/// Contract (change `unify-service-setup-lifecycle`, design D4, spec
/// `gui-settings-screen` *The setup fields show the saved values*): a page that
/// first shows fills its fields from the saved values, and the secret field
/// fills empty because no frame carries a credential.
#[test]
fn a_page_that_first_shows_fills_the_saved_values_with_an_empty_secret() {
    let (facts, _rx) = run(|state: &SettingsState, facts: &Facts| {
        state.sync_settings_frame(Some(&emby_frame(connection_page(saved_emby()))));
        facts.lock().expect("facts").push(emby_fields(state));
    });
    assert_eq!(
        facts,
        vec!["[\"https://emby.example.test\", \"Ada\", \"\", \"\"]".to_owned()],
        "the saved URL and username fill, and the password and layout stay empty"
    );
}

/// Contract (change `unify-service-setup-lifecycle`, design D4, D10): the
/// Snapcast page fills its eleven fields from the committed setup, in rule
/// order — the connection's five and the local Snapclient's six. The form has no
/// secret, so every value comes from the saved one.
#[test]
fn the_snapcast_page_fills_its_saved_fields() {
    let (facts, _rx) = run(|state: &SettingsState, facts: &Facts| {
        state.sync_settings_frame(Some(&snapcast_frame(snapcast_content(Some("music.local")))));
        facts.lock().expect("facts").push(format!(
            "{:?}",
            state.setup_field_values(SetupCard::Snapcast)
        ));
    });

    assert_eq!(
        facts,
        vec![
            "[\"music.local\", \"1780\", \"\", \"\", \"\", \"\", \"\", \"\", \"\", \
             \"pulse\", \"\"]"
                .to_owned()
        ],
        "the saved host and port fill, and the Snapclient fields keep their defaults"
    );
}

/// Contract (change `unify-service-setup-lifecycle`, design D4): a Save that
/// fails raises no saved count, so the frame that answers it refills nothing and
/// the typed secret stays in the form.
#[test]
fn a_failed_save_keeps_the_typed_secret() {
    let (facts, _rx) = run(|state: &SettingsState, facts: &Facts| {
        show_and_type_emby(state, &saved_emby());
        // The failure answers over the same page and the same saved count.
        state.sync_settings_frame(Some(&emby_frame(connection_page(saved_emby()))));
        facts.lock().expect("facts").push(emby_fields(state));
    });
    assert_eq!(
        facts,
        vec!["[\"https://emby.example.test\", \"typed\", \"hunter2\", \"\"]".to_owned()],
        "the failed Save keeps every typed value, the secret included"
    );
}

/// Contract (change `unify-service-setup-lifecycle`, design D4): a Save that
/// succeeds raises the saved count, and the fill that follows reseeds the fields
/// — the typed secret is cleared.
#[test]
fn a_raised_saved_count_clears_the_typed_secret() {
    let (facts, _rx) = run(|state: &SettingsState, facts: &Facts| {
        show_and_type_emby(state, &saved_emby());
        let saved = GuiSettingsSetup {
            saved: 1,
            ..saved_emby()
        };
        state.sync_settings_frame(Some(&emby_frame(connection_page(saved))));
        facts.lock().expect("facts").push(emby_fields(state));
    });
    assert_eq!(
        facts,
        vec!["[\"https://emby.example.test\", \"Ada\", \"\", \"\"]".to_owned()],
        "the raised saved count reseeds the fields, so the secret is empty"
    );
}

/// Contract (PR 1128 review; the rule `per-source-settings-pages` carried): a
/// committed value that arrives after the fill — Emby's connect reads the
/// account name into the record without raising the saved count — fills its
/// empty field while the keyboard is not in the card's form.
#[rstest]
#[case::an_empty_field_fills(false, false, "Ada")]
#[case::the_field_the_keyboard_holds_stays_empty(true, false, "")]
#[case::a_typed_value_stays(false, true, "typed")]
fn a_late_committed_username_fills_only_an_empty_field_outside_the_form(
    #[case] hold_keyboard: bool,
    #[case] typed: bool,
    #[case] expected_username: &str,
) {
    let (facts, _rx) = run(move |state: &SettingsState, facts: &Facts| {
        // The seed frame's committed record holds no account name yet.
        let seed = GuiSettingsSetup {
            committed_username: String::new(),
            ..saved_emby()
        };
        state.sync_settings_frame(Some(&emby_frame(connection_page(seed))));
        if typed {
            state.edit_setup_field(SetupCard::Emby, "username", None, "typed".to_owned());
        }
        if hold_keyboard {
            state.ask_settings_field(SettingsForm::EmbySetup, "username");
        }
        // Emby's connect read the account name into the record: the next frame
        // carries it with the same saved count.
        state.sync_settings_frame(Some(&emby_frame(connection_page(saved_emby()))));
        facts.lock().expect("facts").push(emby_fields(state));
    });

    assert_eq!(
        facts,
        vec![format!(
            "[\"https://emby.example.test\", \"{expected_username}\", \"\", \"\"]"
        )],
        "only an empty field outside the keyboard backfills"
    );
}
