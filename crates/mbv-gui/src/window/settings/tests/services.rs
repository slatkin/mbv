//! The Services section's window-content state (the Sources pane's visible
//! fields, `add-snapcast-service`): the draft edits the always-visible Emby
//! form keeps, and the revert and clear that answer the form's Cancel and
//! Clear. The contracts of the card's own buttons live beside the card; this
//! module owns the store's draft state.

use dioxus_native::prelude::ReadableExt;

use crate::gui_core::{GuiSettingsCommand, GuiSetupService};
use crate::window::settings::state::SettingsState;

use super::{Facts, run, settings_commands};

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
