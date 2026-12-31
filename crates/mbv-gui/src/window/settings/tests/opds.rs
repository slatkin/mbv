//! The OPDS Service page's window-content contracts (change
//! `add-opds-ebook-reader`, task 6.1): the section's place in the Settings
//! sidebar, the fields and footer its page lists, the password the window keeps
//! instead of the frame, the Enable toggle's command, and the `KOSync`
//! indicator's fact.
//!
//! The page paints `settings_service_pages`'s one connection card, so these
//! tests read the store and the frame DTOs the card paints from, and the card's
//! own paint contracts stay beside it.

use dioxus_native::prelude::ReadableExt;
use rstest::rstest;

use crate::bridge::frame::settings::services::{
    GuiServiceEntry, GuiSettingsKosync, GuiSettingsSetup, SavedSetup,
};
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection};
use crate::gui_core::{GuiSettingsCommand, SetupSecret};
use crate::window::settings::entries::{entry_id, settings_entries};
use crate::window::settings::service_setup::{FooterAction, SetupCard};
use crate::window::settings::state::{SettingsState, entry_id_string};
use mbv_client_core::state::shell_reads::SetupService;

use super::{Facts, frame, run, settings_commands};

/// The OPDS page's content over `setup`, with the catalog Ready and `KOSync`
/// answered as `kosync` leaves it.
fn opds_page(setup: GuiSettingsSetup, kosync: GuiSettingsKosync) -> GuiSettingsContent {
    GuiSettingsContent::ServiceOpds {
        state: "Ready".to_owned(),
        setup,
        kosync,
    }
}

/// The OPDS page's frame over `content`, listing only its own section.
fn opds_frame(content: GuiSettingsContent) -> GuiSettingsFrame {
    frame(
        GuiSettingsSection::ServiceOpds,
        &[GuiSettingsSection::ServiceOpds],
        content,
    )
}

/// A saved OPDS connection: the server URL and the account name the fill seeds
/// from, and a credential no frame carries.
fn saved_opds(saved: u64) -> GuiSettingsSetup {
    GuiSettingsSetup {
        enabled: true,
        committed_server_url: "https://catalog.example.test/opds".to_owned(),
        committed_username: "ada".to_owned(),
        saved_setup: SavedSetup::WithCredential,
        saved,
        ..GuiSettingsSetup::default()
    }
}

/// The entries the OPDS page's content lists, in paint order.
fn entry_ids(content: &GuiSettingsContent) -> Vec<String> {
    settings_entries(content, &[], None, None)
        .iter()
        .map(entry_id_string)
        .collect()
}

/// Contract (spec `gui-settings-screen` *The sidebar groups the Service pages
/// under Services*; change `add-opds-ebook-reader`, design D3; change
/// `add-filesystem-service`, task 7.5): the sidebar lists the OPDS page
/// directly after Filesystem and before Feeds, under the Services header. The
/// frame's `sections` is the one list the sidebar paints, and it comes from the
/// core's `shown_sections`, so this is the order the user sees.
#[test]
fn the_sidebar_lists_opds_after_filesystem_and_before_feeds() {
    let sections: Vec<GuiSettingsSection> = crate::gui_core::GuiSettingsSection::shown_sections()
        .into_iter()
        .map(GuiSettingsSection::from)
        .collect();
    let carried = frame(
        GuiSettingsSection::ServiceOpds,
        &sections,
        opds_page(saved_opds(0), GuiSettingsKosync::Unavailable),
    );
    let listed: Vec<GuiSettingsSection> =
        carried.sections.iter().map(|slot| slot.section).collect();
    let position = |section: GuiSettingsSection| {
        listed
            .iter()
            .position(|listed| *listed == section)
            .unwrap_or_else(|| panic!("the sidebar lists {section:?}"))
    };

    assert_eq!(
        position(GuiSettingsSection::ServiceSubsonic),
        position(GuiSettingsSection::ServiceFilesystem) - 1,
        "the Filesystem page follows Subsonic"
    );
    assert_eq!(
        position(GuiSettingsSection::ServiceOpds),
        position(GuiSettingsSection::ServiceFilesystem) + 1,
        "the OPDS page follows Filesystem"
    );
    assert_eq!(
        position(GuiSettingsSection::ServiceFeeds),
        position(GuiSettingsSection::ServiceOpds) + 1,
        "the Feeds page follows OPDS"
    );
    assert_eq!(
        carried
            .sections
            .iter()
            .find(|slot| slot.section == GuiSettingsSection::ServiceOpds)
            .and_then(|slot| slot.parent),
        Some(GuiSettingsSection::Services),
        "the OPDS page nests under the Services header"
    );
}

/// Contract (change `add-opds-ebook-reader`, design D3; spec
/// `gui-settings-screen` *Each Service has its own page under Services*): the
/// OPDS page lists its Enable row, its server URL, username, and password
/// fields — the password with the show/hide control that follows it — and its
/// Remove, Test, and Save buttons, in the paint order the cursor walks.
#[test]
fn the_opds_page_lists_its_enable_row_fields_and_footer() {
    let content = opds_page(saved_opds(0), GuiSettingsKosync::Unavailable);

    assert_eq!(
        entry_ids(&content),
        vec![
            entry_id::service_toggle(GuiServiceEntry::Opds),
            entry_id::service_field(SetupCard::Opds, "serverUrl"),
            entry_id::service_field(SetupCard::Opds, "username"),
            entry_id::service_field(SetupCard::Opds, "password"),
            entry_id::service_reveal(SetupCard::Opds, "password"),
            entry_id::service_footer(SetupCard::Opds, FooterAction::Remove),
            entry_id::service_footer(SetupCard::Opds, FooterAction::Test),
            entry_id::service_footer(SetupCard::Opds, FooterAction::Save),
        ],
        "the page paints the catalog's one form and no Library layout pick"
    );
}

/// Contract (change `add-opds-ebook-reader`, design D3; spec
/// `gui-settings-screen` *Secrets never return*): the password the user types
/// stays in the window — a Save sends it and the frame that lands after the
/// save carries the committed record with the field empty, so the password
/// never returns in a frame, and the field paints its mask instead.
#[test]
fn a_saved_password_never_returns_in_a_frame() {
    let (facts, rx) = run(|state: &SettingsState, facts: &Facts| {
        let typed = opds_frame(opds_page(saved_opds(0), GuiSettingsKosync::Unavailable));
        state.sync_settings_frame(Some(&typed));
        state.edit_setup_field(SetupCard::Opds, "password", None, "hunter2".to_owned());
        facts
            .lock()
            .expect("facts")
            .push(format!("{:?}", state.setup_field_values(SetupCard::Opds)));

        // The Save lands: the core commits and raises its saved count, and the
        // frame carries the committed record — no credential with it.
        let saved = opds_frame(opds_page(saved_opds(1), GuiSettingsKosync::Available));
        state.sync_settings_frame(Some(&saved));
        facts
            .lock()
            .expect("facts")
            .push(format!("{:?}", state.setup_field_values(SetupCard::Opds)));
        facts.lock().expect("facts").push(format!(
            "inFrame={}",
            format!("{saved:?}").contains("hunter2")
        ));
        facts
            .lock()
            .expect("facts")
            .push(format!("holds={}", state.ui.peek().setup_fields.len()));
    });

    assert_eq!(
        facts,
        vec![
            "[\"https://catalog.example.test/opds\", \"ada\", \"hunter2\"]".to_owned(),
            "[\"https://catalog.example.test/opds\", \"ada\", \"\"]".to_owned(),
            "inFrame=false".to_owned(),
            "holds=1".to_owned(),
        ],
        "the typed password fills the field, the save's frame empties it, and no frame carries it"
    );
    assert_eq!(
        settings_commands(&rx),
        Vec::new(),
        "typing and the fill send nothing"
    );
}

/// Contract (change `add-opds-ebook-reader`, design D3; spec
/// `gui-settings-screen` *Each Service's page toggles its enablement*): the
/// OPDS page's Enable row sends the Service's `[services]` flag with the value
/// the row does not show now, and the Save and Test buttons send the form's
/// three fields.
#[test]
fn the_opds_enable_row_and_footer_send_their_commands() {
    let content = opds_page(saved_opds(0), GuiSettingsKosync::Unavailable);
    let (_, rx) = run(move |state: &SettingsState, _facts: &Facts| {
        state.sync_settings_frame(Some(&opds_frame(content.clone())));
        let entries = settings_entries(&content, &[], None, None);
        state.press_settings_entry(
            &entries,
            &entry_id::service_toggle(GuiServiceEntry::Opds),
            &content,
        );
        state.press_settings_entry(
            &entries,
            &entry_id::service_footer(SetupCard::Opds, FooterAction::Test),
            &content,
        );
    });

    assert_eq!(
        settings_commands(&rx),
        vec![
            GuiSettingsCommand::SetServiceEnabled {
                service: mbv_config::Service::Opds,
                enabled: false,
            },
            GuiSettingsCommand::SetupTest {
                service: SetupService::Opds,
                fields: ["https://catalog.example.test/opds", "ada", ""]
                    .map(|value| SetupSecret::new(value.to_owned()))
                    .to_vec(),
            },
        ],
        "the toggle sends the other flag, and the Test sends the form's fields"
    );
}

/// Contract (change `add-opds-ebook-reader`, design D3; spec
/// `gui-settings-screen` *Each Service has its own page under Services*: the
/// page carries "detected `KOSync` status on OPDS while Ready"): the page's
/// `KOSync` indicator reads the frame's fact — Available or Unavailable — while
/// the catalog is Ready, and paints one of the two labels.
#[rstest]
#[case(GuiSettingsKosync::Available, "KOSync: Available", "available")]
#[case(GuiSettingsKosync::Unavailable, "KOSync: Unavailable", "unavailable")]
fn the_kosync_indicator_reads_the_frames_fact(
    #[case] kosync: GuiSettingsKosync,
    #[case] label: &str,
    #[case] wire: &str,
) {
    let content = opds_page(saved_opds(0), kosync);

    assert_eq!(
        content.opds_kosync(),
        kosync,
        "the page carries the frame's answer"
    );
    assert!(content.opds_ready(), "a Ready catalog paints the indicator");
    assert_eq!(kosync.label(), label);
    assert_eq!(kosync.wire(), wire);
    assert!(
        !GuiSettingsContent::ServiceOpds {
            state: "Not configured".to_owned(),
            setup: GuiSettingsSetup::default(),
            kosync: GuiSettingsKosync::Available,
        }
        .opds_ready(),
        "a catalog that is not Ready paints no detected status"
    );
    assert_eq!(
        GuiSettingsContent::ServiceFeeds {
            state: "Ready".to_owned(),
            subscriptions: Vec::new(),
            adding: false,
            enabled: true,
        }
        .opds_kosync(),
        GuiSettingsKosync::Unavailable,
        "a page that paints no indicator reads the unavailable fact"
    );
}
