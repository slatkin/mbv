//! The Subsonic Service page's core half (change `add-subsonic-service`, task
//! 8.3): the Save that commits a validated setup, the Save a server refuses,
//! the Cancel that reverts a running attempt, and the page a disabled Subsonic
//! paints.
//!
//! Every test answers the setup validation through the core's own seam
//! (`accept_subsonic_setup_for_test`, `reject_subsonic_setup_for_test`,
//! `hold_subsonic_setup_pending_for_test`), so no request leaves the process
//! and no test needs a server.

use super::*;
use crate::bridge::frame::settings::services::GuiSettingsSetup;
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame};
use crate::window::settings::entries::{SettingsEntry, settings_entries};
use mbv_ui_model::settings::ServiceEntry;

/// The page a Subsonic test opens, with its form mounted from the committed
/// setup.
fn subsonic_core() -> crate::gui_core::GuiCore {
    let mut core = crate::gui_core::GuiCore::new(make_app_stub());
    core.open_gui_settings_at(GuiSettingsSection::ServiceSubsonic);
    core
}

/// The shown page's setup facts, as the window reads them: `None` while no
/// Subsonic page shows.
fn page_setup(core: &crate::gui_core::GuiCore) -> Option<GuiSettingsSetup> {
    let frame = GuiSettingsFrame::build(core)?;
    match frame.content {
        GuiSettingsContent::ServiceSubsonic { setup, .. } => Some(setup),
        _ => None,
    }
}

/// Contract (spec `subsonic-service` *Setup validates before commit*, scenario
/// *A valid candidate commits*): the page's Save fills the form, submits it,
/// and stores the validated setup with its credential, so the Service reports
/// Ready and the frame paints it.
#[test]
fn the_page_save_commits_the_validated_setup() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = subsonic_core();
    core.app_mut().accept_subsonic_setup_for_test();

    core.apply_gui_settings_command(GuiSettingsCommand::SetupSave {
        service: GuiSetupService::Subsonic,
        fields: vec![
            SetupSecret::new("https://music.example.test".to_owned()),
            SetupSecret::new("ada".to_owned()),
            SetupSecret::new("hunter2".to_owned()),
        ],
    });
    core.app_mut().drain_startup_workers();

    assert_eq!(
        core.app().service_state_label(ServiceEntry::Subsonic),
        "Ready"
    );
    assert_eq!(
        core.app().subsonic_setup_committed().server_url,
        "https://music.example.test"
    );
    let setup = page_setup(&core).expect("the Subsonic page shows");
    assert!(setup.enabled);
    assert!(setup.saved_setup.configured());
    assert!(setup.saved_setup.credential_present());
    assert!(!setup.busy);
    assert_eq!(setup.committed_server_url, "https://music.example.test");
    assert_eq!(setup.committed_username, "ada");
}

/// Contract (spec `subsonic-service` *The password is the Service credential
/// and never travels*): a refused Save stores nothing, reports the failure in
/// the one toast it raises (change `unify-service-setup-lifecycle`, design D5),
/// and no frame carries the password the user typed.
#[test]
fn a_refused_save_reports_the_failure_without_the_password() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = subsonic_core();
    core.app_mut().reject_subsonic_setup_for_test();

    core.apply_gui_settings_command(GuiSettingsCommand::SetupSave {
        service: GuiSetupService::Subsonic,
        fields: vec![
            SetupSecret::new("https://music.example.test".to_owned()),
            SetupSecret::new("ada".to_owned()),
            SetupSecret::new("hunter2".to_owned()),
        ],
    });
    core.app_mut().drain_startup_workers();

    let setup = page_setup(&core).expect("the Subsonic page shows");
    assert!(!setup.busy);
    assert!(
        setup.running.is_none(),
        "a failed Save leaves no result in the form"
    );
    let toast = core.app().newest_toast_text().to_owned();
    assert_ne!(toast, "", "the toast says the server refused it");
    assert!(!toast.contains("hunter2"));
    assert_ne!(
        core.app().service_state_label(ServiceEntry::Subsonic),
        "Ready"
    );
    assert!(
        core.app().subsonic_setup_committed().server_url.is_empty(),
        "a refused candidate stores no setup"
    );
    assert!(
        !page_text(&core).contains("hunter2"),
        "no part of the page carries the typed password"
    );
}

/// Every text the shown page carries, as one string: the frame's own facts and
/// its painted entries. A test asserts that a secret appears in none of it.
fn page_text(core: &crate::gui_core::GuiCore) -> String {
    let Some(frame) = GuiSettingsFrame::build(core) else {
        return String::new();
    };
    format!("{:?}", frame.content)
}

/// Contract (spec `subsonic-service` *Setup validates before commit*): Cancel
/// abandons a running validation — the form stops reporting progress, its
/// fields revert to the committed setup, and no setup is committed.
#[test]
fn cancel_reverts_a_running_attempt() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = subsonic_core();
    core.app_mut().hold_subsonic_setup_pending_for_test();
    core.apply_gui_settings_command(GuiSettingsCommand::SetupSave {
        service: GuiSetupService::Subsonic,
        fields: vec![
            SetupSecret::new("https://typed.example.test".to_owned()),
            SetupSecret::new("typed".to_owned()),
            SetupSecret::new("hunter2".to_owned()),
        ],
    });
    assert!(
        page_setup(&core).is_some_and(|setup| setup.busy),
        "the Save armed a running validation"
    );

    core.apply_gui_settings_command(GuiSettingsCommand::CancelSetup {
        service: GuiSetupService::Subsonic,
    });

    let setup = page_setup(&core).expect("the Subsonic page shows");
    assert!(!setup.busy, "the cancelled attempt stopped reporting");
    assert!(
        setup.running.is_none(),
        "a cancelled attempt reports no progress"
    );
    assert_eq!(
        setup.committed_server_url, "",
        "the form reverted to the committed setup"
    );
    assert!(
        core.app().subsonic_setup_committed().server_url.is_empty(),
        "a cancelled attempt commits nothing"
    );
}

/// Contract (spec `service-enablement` *The enabled flag gates the Service
/// page's connection settings*): a disabled Subsonic paints its page inactive
/// — no field accepts an edit, the four actions refuse, and its Enable row
/// stays a stop, the way the keyboard turns the Service back on.
#[test]
fn a_disabled_subsonic_page_offers_no_editable_field() {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = subsonic_core();
    core.apply_gui_settings_command(GuiSettingsCommand::SetServiceEnabled {
        service: mbv_config::Service::Subsonic,
        enabled: false,
    });

    let setup = page_setup(&core).expect("the Subsonic page shows");
    assert!(!setup.enabled, "the page paints inactive");

    let frame = GuiSettingsFrame::build(&core).expect("the screen stays open");
    let entries = settings_entries(&frame.content, &[]);
    assert!(
        !entries
            .iter()
            .any(|entry| matches!(entry, SettingsEntry::ServiceField { .. })),
        "a disabled page offers no field stop"
    );
    assert!(
        entries
            .iter()
            .any(|entry| matches!(entry, SettingsEntry::ServiceToggle { .. })),
        "the Enable row stays a stop"
    );
}
