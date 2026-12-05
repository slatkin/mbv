//! The Feeds section's edit (the contract of `feeds.test.ts`, design D9): an
//! edit sends `feedEdit` with the subscription's URL as its identity — the
//! config list has no other — so the command addresses the subscription the
//! frame painted even if the list moved since. The form's required check keeps
//! its refusal in the draft and the form open (design D11).

use dioxus_native::prelude::ReadableExt;
use mbv_queue::FeedKind;
use rstest::rstest;

use crate::bridge::frame::settings::GuiSettingsContent;
use crate::bridge::frame::settings::feeds::GuiSettingsFeed;
use crate::window::settings::state::{SettingsForm, SettingsState};

use super::{Facts, run, settings_commands};

/// The Feeds page's content around the form.
fn feeds_content() -> GuiSettingsContent {
    GuiSettingsContent::ServiceFeeds {
        state: "Ready".to_owned(),
        subscriptions: vec![GuiSettingsFeed {
            name: "Sub One".to_owned(),
            url: "https://sub.one/feed".to_owned(),
            kind: FeedKind::Audio,
        }],
        adding: false,
        enabled: true,
    }
}

/// Contract (`feeds.test.ts`): an edit sends feedEdit with the subscription
/// URL as identity.
#[test]
fn an_edit_sends_feed_edit_with_the_subscription_url_as_identity() {
    let (facts, rx) = run(|state: &SettingsState, _facts: &Facts| {
        state.open_feed_form(Some(&GuiSettingsFeed {
            name: "Sub One".to_owned(),
            url: "https://sub.one/feed".to_owned(),
            kind: FeedKind::Audio,
        }));
        state.update_feed_form(|form| {
            form.name = "Renamed".to_owned();
            form.kind = FeedKind::Video;
        });
        state.focus_settings_field(SettingsForm::Feed);
        state.submit_settings_form(&feeds_content());
    });
    assert_eq!(*facts, [] as [&str; 0]);
    assert_eq!(
        settings_commands(&rx),
        vec![crate::gui_core::GuiSettingsCommand::FeedEdit {
            url: "https://sub.one/feed".to_owned(),
            name: "Renamed".to_owned(),
            kind: FeedKind::Video,
        }],
    );
}

/// Contract (design D11 *Timing*): an add that holds no URL is refused before
/// `feedAdd` goes — the refusal stays in the draft, the form stays open, and
/// the keyboard moves to the refused field, so the user types the URL without
/// reaching for the pointer.
#[test]
fn an_add_with_no_url_refuses_and_keeps_the_form_open() {
    let (facts, rx) = run(|state: &SettingsState, facts: &Facts| {
        state.open_feed_form(None);
        state.update_feed_form(|form| form.name = "Sub Two".to_owned());
        state.submit_feed_form();
        let ui = state.ui.peek();
        let refusal = ui.feed_form.as_ref().and_then(|form| form.refusal.clone());
        facts
            .lock()
            .expect("facts")
            .push(format!("refusal={refusal:?}"));
        facts.lock().expect("facts").push(format!(
            "asked={}",
            ui.focus_request
                .as_ref()
                .is_some_and(|ask| ask.focuses(SettingsForm::Feed, "url"))
        ));
    });

    assert_eq!(
        facts,
        vec![
            "refusal=Some(FormRefusal { field: \"url\", message: \"URL is required\" })".to_owned(),
            "asked=true".to_owned(),
        ]
    );
    assert!(
        settings_commands(&rx).is_empty(),
        "a refused add sends nothing"
    );
}

/// Contract (design D11 *The rules*): an edit renames a subscription that keeps
/// a name, so an empty Name is refused in the form — the painted error line and
/// the keyboard in the field, no `feedEdit` sent — and the core's own flash
/// never shows.
#[test]
fn an_edit_with_no_name_refuses_in_the_form() {
    let (facts, rx) = run(|state: &SettingsState, facts: &Facts| {
        state.open_feed_form(Some(&GuiSettingsFeed {
            name: "Sub One".to_owned(),
            url: "https://sub.one/feed".to_owned(),
            kind: FeedKind::Audio,
        }));
        state.update_feed_form(|form| form.name = String::new());
        state.submit_feed_form();
        let ui = state.ui.peek();
        let refusal = ui.feed_form.as_ref().and_then(|form| form.refusal.clone());
        facts
            .lock()
            .expect("facts")
            .push(format!("refusal={refusal:?}"));
        facts.lock().expect("facts").push(format!(
            "asked={}",
            ui.focus_request
                .as_ref()
                .is_some_and(|ask| ask.focuses(SettingsForm::Feed, "name"))
        ));
    });

    assert_eq!(
        facts,
        vec![
            "refusal=Some(FormRefusal { field: \"name\", message: \"Name is required\" })"
                .to_owned(),
            "asked=true".to_owned(),
        ]
    );
    assert!(
        settings_commands(&rx).is_empty(),
        "a refused edit sends nothing"
    );
}

/// Contract (design D11 *Timing*): a refusal clears at the next keystroke in the
/// field it names, and a keystroke in another field leaves it painted. An empty
/// edit stands for the keystroke: the clear keys on the field's name, never on
/// the text it carries.
#[rstest]
#[case::another_field("name", true)]
#[case::the_refused_field("url", false)]
fn a_refusal_clears_at_the_next_keystroke_in_its_field(
    #[case] typed: &'static str,
    #[case] kept: bool,
) {
    let (facts, _rx) = run(move |state: &SettingsState, facts: &Facts| {
        state.open_feed_form(None);
        state.submit_feed_form();
        state.edit_feed_form(typed, |_draft| {});
        let refusal = state
            .ui
            .peek()
            .feed_form
            .as_ref()
            .and_then(|form| form.refusal.clone());
        facts
            .lock()
            .expect("facts")
            .push(format!("kept={}", refusal.is_some()));
    });

    assert_eq!(facts, vec![format!("kept={kept}")]);
}
