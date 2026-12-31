//! The Settings screen's core state (add-gui-settings-screen rows 3.1): the
//! open actions' toggle rule (`add-gui-settings-screen` design D2, the spec's
//! open-action requirement) and the section rows the scope filter shows.

use super::*;
use crate::gui_core::gui_settings::{GuiSettingsGroup, GuiSettingsSection};
use mbv_client_core::state::shell_reads::SetupService;
use rstest::rstest;

mod library_icons;

/// The toggle rule the open actions follow (design D2): with the screen
/// closed the action opens it at the group's section; with the screen showing
/// a section of the same group the action closes it; otherwise the screen
/// stays open and shows the group's section. One `#[case]` per outcome:
/// (the section shown before, the toggled group, the section after — `None`
/// closed).
#[rstest]
#[case::open_from_closed(None, GuiSettingsGroup::F2, Some(GuiSettingsSection::ServiceEmby))]
#[case::the_same_group_closes(Some(GuiSettingsSection::Keys), GuiSettingsGroup::F2, None)]
fn the_open_actions_follow_the_toggle_rule(
    #[case] shown: Option<GuiSettingsSection>,
    #[case] group: GuiSettingsGroup,
    #[case] expected: Option<GuiSettingsSection>,
) {
    let mut app = make_app_stub();
    let mut core = crate::gui_core::GuiCore::new(std::mem::replace(&mut app, make_app_stub()));
    if let Some(section) = shown {
        core.open_gui_settings_at(section);
    }
    core.toggle_gui_settings(group);

    assert_eq!(core.gui_settings().map(|state| state.section), expected);
}

/// Contract (the spec's *The top bar stays above the Settings screen*): the
/// header paints above that screen, so a press on a destination tab shows the
/// destination it names instead of changing a window the user cannot see.
#[test]
fn opening_a_destination_leaves_the_settings_screen() {
    let mut core = crate::gui_core::GuiCore::new(make_app_stub());
    core.open_gui_settings_at(GuiSettingsSection::ServiceEmby);

    core.apply_gui_library_command(GuiLibraryCommand::OpenDestination { position: 0 });

    assert_eq!(core.gui_settings().map(|state| state.section), None);
}

/// A setup secret never reaches a log line (design D9, the spec's *A failed
/// setup does not echo the password*): the log sites format the whole command
/// and the GUI Client's sink is a file, so the command's `Debug` form masks
/// every field value — the field rules say which field is the secret, not the
/// command. One `#[case]` per setup form.
#[rstest]
#[case::emby(
    GuiSettingsCommand::SetupSave {
        service: SetupService::Emby,
        fields: vec![
            SetupSecret::new("http://emby.test".to_owned()),
            SetupSecret::new("ada".to_owned()),
            SetupSecret::new("hunter2".to_owned()),
        ],
    },
    "hunter2"
)]
#[case::audiobookshelf(
    GuiSettingsCommand::SetupSave {
        service: SetupService::Audiobookshelf,
        fields: vec![
            SetupSecret::new("http://abs.test".to_owned()),
            SetupSecret::new("abs-key-42".to_owned()),
        ],
    },
    "abs-key-42"
)]
#[case::subsonic(
    GuiSettingsCommand::SetupSave {
        service: SetupService::Subsonic,
        fields: vec![
            SetupSecret::new("https://music.example.test".to_owned()),
            SetupSecret::new("ada".to_owned()),
            SetupSecret::new("hunter3".to_owned()),
        ],
    },
    "hunter3"
)]
fn the_setup_commands_mask_their_secret(#[case] command: GuiSettingsCommand, #[case] secret: &str) {
    let logged = format!("{command:?}");

    assert!(!logged.contains(secret));
    assert!(logged.contains("<redacted>"));
}

/// The `panelSet` route saves a GUI Panel row's candidate and ignores a
/// `TuiOnly` row (`add-gui-pin-window` design D9): a stale window's command
/// for a terminal-only row changes nothing. One `#[case]` per outcome.
#[rstest]
#[case::gutter_row_saves(SettingKey::PanelGutterTop, true)]
#[case::tui_only_row_is_ignored(SettingKey::MouseSupport, false)]
fn panel_set_saves_only_gui_panel_rows(#[case] setting: SettingKey, #[case] saved: bool) {
    let mut core = crate::gui_core::GuiCore::new(make_app_stub());
    let config = mbv_config::PanelConfig {
        gutter_top: 4,
        ..mbv_config::PanelConfig::default()
    };

    core.apply_gui_settings_command(GuiSettingsCommand::PanelSet {
        setting,
        config: config.clone(),
    });

    let stored = core.app().with_config(|c| c.panel.clone());
    assert_eq!(stored == config, saved);
}

/// The Display section hides the terminal settings the GUI has no effect in
/// (the spec's *Settings with no effect on the GUI are hidden*): the image
/// protocol and mouse support rows are `TuiOnly` (design D4), so only the
/// system notifications row shows.
#[test]
fn the_display_section_lists_only_system_notifications() {
    assert_eq!(
        GuiSettingsSection::Display.shown_rows(),
        vec![SettingKey::SystemNotifications]
    );
}

/// The Panel section lists the nine all-clients Panel rows and hides the two
/// `TuiOnly` width rows (`add-gui-pin-window` design D4).
#[test]
fn the_panel_section_lists_the_nine_all_clients_rows() {
    assert_eq!(
        GuiSettingsSection::Panel.shown_rows(),
        vec![
            SettingKey::PanelSide,
            SettingKey::PanelReserve,
            SettingKey::PanelGutterTop,
            SettingKey::PanelGutterBottom,
            SettingKey::PanelGutterLeft,
            SettingKey::PanelGutterRight,
            SettingKey::PanelAccent,
            SettingKey::PanelAccentColor,
            SettingKey::PanelAccentWidth,
        ]
    );
}

/// The sidebar lists Panel immediately after Display (the spec's sidebar
/// order): the closed order places it there and it is shown.
#[test]
fn the_sidebar_lists_panel_immediately_after_display() {
    let sections = GuiSettingsSection::shown_sections();
    let display = sections
        .iter()
        .position(|section| *section == GuiSettingsSection::Display);

    assert_eq!(
        display.and_then(|index| sections.get(index + 1)),
        Some(&GuiSettingsSection::Panel)
    );
}

/// The sidebar groups the Service pages under the Services header (the
/// spec's *The sidebar groups the Service pages under Services*): the pages
/// come first, in order — Subsonic between Audiobookshelf and Filesystem
/// (change `add-subsonic-service`, design D9), Filesystem between Subsonic and
/// OPDS (change `add-filesystem-service`, task 7.5), and OPDS before Feeds
/// (change `add-opds-ebook-reader`, design D3) — each names Services as its
/// parent, and no Service page is listed apart from that group. The header
/// itself is not a slot; the sidebar paints it over the pages.
#[test]
fn the_sidebar_lists_the_service_pages_under_services() {
    let sections = GuiSettingsSection::shown_sections();

    assert_eq!(
        &sections[..7],
        &[
            GuiSettingsSection::ServiceEmby,
            GuiSettingsSection::ServiceAudiobookshelf,
            GuiSettingsSection::ServiceSubsonic,
            GuiSettingsSection::ServiceFilesystem,
            GuiSettingsSection::ServiceOpds,
            GuiSettingsSection::ServiceFeeds,
            GuiSettingsSection::ServiceSnapcast,
        ]
    );
    assert!(
        sections[..7]
            .iter()
            .all(|page| page.parent_section() == Some(GuiSettingsSection::Services)),
        "each Service page nests under Services"
    );
    assert!(
        !sections.contains(&GuiSettingsSection::Services),
        "the Services header is not a slot"
    );
    assert_eq!(
        sections
            .iter()
            .filter(|section| section.parent_section().is_some())
            .count(),
        7,
        "the seven Service pages are listed once, under Services"
    );
}

/// Contract (change `per-source-settings-pages`, design D4; spec
/// `service-enablement` *A flag is written*): the Service page's toggle command
/// reaches `App::set_service_enabled`, which saves the flag before the runtime
/// follows, so the `[services]` table on disk holds it. One `#[case]` per
/// Service.
#[rstest]
#[case::emby(mbv_config::Service::Emby, GuiSettingsSection::ServiceEmby)]
#[case::audiobookshelf(
    mbv_config::Service::Audiobookshelf,
    GuiSettingsSection::ServiceAudiobookshelf
)]
#[case::feeds(mbv_config::Service::Feeds, GuiSettingsSection::ServiceFeeds)]
#[case::snapcast(mbv_config::Service::Snapcast, GuiSettingsSection::ServiceSnapcast)]
fn a_set_enabled_request_reaches_the_app_and_the_disk(
    #[case] service: mbv_config::Service,
    #[case] page: GuiSettingsSection,
) {
    let _guard = mbv_client_core::config::TestStateDirGuard::new();
    let mut core = crate::gui_core::GuiCore::new(make_app_stub());
    core.open_gui_settings_at(page);

    core.apply_gui_settings_command(GuiSettingsCommand::SetServiceEnabled {
        service,
        enabled: false,
    });

    assert!(
        !core.app().service_enabled(service),
        "the App's flag turned off"
    );
    assert!(
        !mbv_config::load_config()
            .expect("the saved config loads")
            .service_enabled(service),
        "the flag reached the disk before the runtime changed"
    );
}
