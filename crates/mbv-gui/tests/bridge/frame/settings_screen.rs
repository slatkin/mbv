//! The Settings frame section's tests (`add-gui-settings-screen` design D9):
//! the closed screen carries no section, an open F2 section carries its rows
//! with their values, and a failed setup carries its error. Split from
//! `frame.rs` to keep that file under the line limit.

use mbv_client_core::forms::{FormRefusal, Requirement};
use mbv_gui::bridge::frame::settings::GuiSettingsContent;
use mbv_gui::bridge::frame::settings::GuiSettingsSection as Wire;
use mbv_gui::bridge::frame::settings::rows::{GuiSettingRow, GuiSettingRowKind};
use mbv_ui_model::settings::SettingKey;

use super::frame_after_tick;

/// Open the Settings screen at `section` through the GUI Client's core, as
/// the core thread's drain does.
fn open_settings_at(
    app: &mut mbv_client_core::App,
    section: mbv_gui::gui_core::GuiSettingsSection,
) {
    let mut core = mbv_gui::gui_core::GuiCore::new(std::mem::replace(
        app,
        mbv_client_core::stub_app_with_queue(0),
    ));
    core.take_seeded_gui_state_for_test();
    core.open_gui_settings_at(section);
    // The open screen is the wrapper's own Client state, and the test reads the
    // state beside the `App` (row 8.1 of `decouple-client-core`), so it goes
    // back out.
    core.publish_seeded_gui_state_for_test();
    *app = core.into_app();
}

/// The Settings frame section is `None` while the screen is closed
/// (`add-gui-settings-screen` design D9): the window mounts the screen only for
/// a frame that carries it.
#[test]
fn a_closed_settings_screen_carries_no_frame_section() {
    let mut app = mbv_client_core::stub_app_with_queue(0);

    let frame = frame_after_tick(&mut app);

    assert_eq!(frame.settings(), None);
}

/// The F2 row of `rows` whose stable name is `key`.
fn f2_row(rows: &[GuiSettingRow], key: SettingKey) -> &GuiSettingRow {
    rows.iter()
        .find(|row| row.key == key.name())
        .expect("the section projects the row")
}

/// An open F2 section carries its rows with their values: the Queue toggles
/// their TUI `On`/`Off` text (`add-gui-settings-screen` design D9), and the
/// Session version rows are read-only `info` rows with the App's values
/// (`owner-gate-on-wire-identity` design D5).
#[test]
fn an_open_f2_section_carries_its_rows_with_values() {
    let mut app = mbv_client_core::stub_app_with_queue(0);
    open_settings_at(&mut app, mbv_gui::gui_core::GuiSettingsSection::Queue);

    let frame = frame_after_tick(&mut app);
    let settings = frame
        .settings()
        .expect("the open screen carries its section");

    assert_eq!(
        settings.section,
        mbv_gui::bridge::frame::settings::GuiSettingsSection::Queue
    );
    let mbv_gui::bridge::frame::settings::GuiSettingsContent::Rows { rows } =
        settings.content.clone()
    else {
        panic!("the Queue section carries its F2 rows")
    };
    let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "alwaysPlayNext",
            "consumeVideos",
            "consumeAudio",
            "savePlaylistOnConsume",
            "savePlaylistOnConsumeAudio",
        ]
    );
    for row in &rows {
        assert_eq!(
            row.kind,
            mbv_gui::bridge::frame::settings::rows::GuiSettingRowKind::Toggle,
            "the {} row is a toggle",
            row.key
        );
        assert!(row.flag.is_some(), "the {} row carries its flag", row.key);
        assert!(
            matches!(row.value.as_str(), "on" | "off"),
            "the {} row carries its TUI value text",
            row.key
        );
    }

    open_settings_at(&mut app, mbv_gui::gui_core::GuiSettingsSection::Session);
    let frame = frame_after_tick(&mut app);
    let Some(GuiSettingsContent::Rows { rows }) =
        frame.settings().map(|settings| settings.content.clone())
    else {
        panic!("the Session section carries its F2 rows")
    };
    let client = f2_row(&rows, SettingKey::ClientVersion);
    let owner = f2_row(&rows, SettingKey::OwnerVersion);
    assert_eq!(client.kind, GuiSettingRowKind::Info);
    assert_eq!(
        client.value,
        app.version_row_value(SettingKey::ClientVersion)
    );
    assert_eq!(owner.kind, GuiSettingRowKind::Info);
    assert_eq!(owner.value, app.version_row_value(SettingKey::OwnerVersion));
}

/// The sidebar projection groups the Service pages under Services (the spec's
/// *The sidebar groups the Service pages under Services*): the four Service
/// pages follow the group's first row, each names Services as its parent, and
/// no Service page is listed outside that group.
#[test]
fn the_sidebar_projects_the_service_pages_under_services() {
    let mut app = mbv_client_core::stub_app_with_queue(0);
    open_settings_at(&mut app, mbv_gui::gui_core::GuiSettingsSection::ServiceEmby);

    let frame = frame_after_tick(&mut app);
    let settings = frame
        .settings()
        .expect("the open screen carries its section");
    let grouped: Vec<(Wire, Option<Wire>)> = settings
        .sections
        .iter()
        .map(|slot| (slot.section, slot.parent))
        .collect();

    assert_eq!(
        &grouped[..4],
        &[
            (Wire::ServiceEmby, Some(Wire::Services)),
            (Wire::ServiceAudiobookshelf, Some(Wire::Services)),
            (Wire::ServiceFeeds, Some(Wire::Services)),
            (Wire::ServiceSnapcast, Some(Wire::Services)),
        ]
    );
    assert_eq!(
        grouped
            .iter()
            .filter(|(_, parent)| parent.is_some())
            .count(),
        4,
        "the four Service pages are listed once, under Services"
    );
    assert!(
        !grouped
            .iter()
            .any(|(section, _)| *section == Wire::Services),
        "the Services header is not a slot; the sidebar paints it itself"
    );
}

/// The Feeds page carries the feed subscriptions the top-level Feeds section
/// painted (design D1): the section switch reaches the same content.
#[test]
fn the_feeds_page_carries_the_feed_subscriptions() {
    let mut app = mbv_client_core::stub_app_with_queue(0);
    open_settings_at(
        &mut app,
        mbv_gui::gui_core::GuiSettingsSection::ServiceFeeds,
    );

    let frame = frame_after_tick(&mut app);
    let settings = frame
        .settings()
        .expect("the open screen carries its section");

    assert_eq!(settings.section, Wire::ServiceFeeds);
    assert!(matches!(
        settings.content,
        GuiSettingsContent::ServiceFeeds { .. }
    ));
}

/// The Snapcast page carries the Snapcast Service's card facts (design D1,
/// D5, D8): the section switch reaches the same payload, with the Service's
/// enabled flag, and the page is selectable whatever the saved setup says.
#[test]
fn the_snapcast_page_carries_the_snapcast_content() {
    let mut app = mbv_client_core::stub_app_with_queue(0);
    open_settings_at(
        &mut app,
        mbv_gui::gui_core::GuiSettingsSection::ServiceSnapcast,
    );

    let frame = frame_after_tick(&mut app);
    let settings = frame
        .settings()
        .expect("the open screen carries its section");

    assert_eq!(settings.section, Wire::ServiceSnapcast);
    let GuiSettingsContent::ServiceSnapcast { snapcast } = &settings.content else {
        panic!("the Snapcast page carries the Snapcast card's facts")
    };
    assert!(snapcast.enabled, "a fresh config leaves Snapcast enabled");
    assert_eq!(
        settings
            .sections
            .iter()
            .find(|slot| slot.section == Wire::ServiceSnapcast)
            .map(|slot| slot.enabled),
        Some(true),
        "the Snapcast page is selectable without a saved setup"
    );
}

/// The Services header is not a section the screen can open: an open or a
/// select aimed at it changes nothing (change `per-source-settings-pages`,
/// design D3).
#[test]
fn the_services_header_is_not_a_selectable_section() {
    let mut app = mbv_client_core::stub_app_with_queue(0);
    open_settings_at(&mut app, mbv_gui::gui_core::GuiSettingsSection::Services);

    let frame = frame_after_tick(&mut app);
    assert!(
        frame.settings().is_none(),
        "the refused open leaves the screen closed"
    );
}

/// The Emby and Audiobookshelf pages each carry their own connection form's
/// facts (change `per-source-settings-pages`, design D5), so neither page
/// carries the other Service's form, and each form is active while its Service
/// is enabled.
#[test]
fn the_connection_pages_carry_their_own_form() {
    let mut app = mbv_client_core::stub_app_with_queue(0);
    open_settings_at(&mut app, mbv_gui::gui_core::GuiSettingsSection::ServiceEmby);

    let frame = frame_after_tick(&mut app);
    let settings = frame
        .settings()
        .expect("the open screen carries its section");
    let GuiSettingsContent::ServiceEmby { state, setup } = &settings.content else {
        panic!("the Emby page carries its own content")
    };
    assert!(
        !setup.saved.configured(),
        "a fresh config saves no Emby setup"
    );
    assert!(setup.enabled, "a fresh config leaves Emby enabled");
    assert_eq!(state, "Not configured");

    open_settings_at(
        &mut app,
        mbv_gui::gui_core::GuiSettingsSection::ServiceAudiobookshelf,
    );
    let frame = frame_after_tick(&mut app);
    let settings = frame
        .settings()
        .expect("the open screen carries its section");
    let GuiSettingsContent::ServiceAudiobookshelf { state, setup } = &settings.content else {
        panic!("the Audiobookshelf page carries its own content")
    };
    assert!(!setup.saved.configured());
    assert_eq!(state, "Not configured");
}

/// The Emby page after a failed setup carries the error and the busy flag
/// (`add-gui-settings-screen` design D9, the spec's *A failed setup does not
/// echo the password*). That the frame carries no password is the type's own
/// guarantee now: the setup content has no field that could hold one, and the
/// window reads the Rust value directly (`replace-tauri-with-blitz` D18).
#[test]
fn a_failed_emby_setup_frame_carries_its_error_and_no_password() {
    let mut app = mbv_gui::gui_core::test_support::stub_app_with_failed_emby_setup();
    open_settings_at(&mut app, mbv_gui::gui_core::GuiSettingsSection::ServiceEmby);

    let frame = frame_after_tick(&mut app);
    let settings = frame
        .settings()
        .expect("the open screen carries its section");
    let GuiSettingsContent::ServiceEmby { setup, .. } = &settings.content else {
        panic!("the Emby page carries its setup form's facts")
    };
    assert_eq!(setup.error, "Invalid username or password");
    assert!(!setup.busy);
}

/// Contract (change `per-source-settings-pages`, design D11): the Emby page's
/// frame carries its fields' required facts, in paint order, so the page
/// paints each mark from the rule its submit checks.
#[test]
fn the_emby_page_carries_its_fields_required_facts() {
    let mut app = mbv_client_core::stub_app_with_queue(0);
    open_settings_at(&mut app, mbv_gui::gui_core::GuiSettingsSection::ServiceEmby);

    let frame = frame_after_tick(&mut app);
    let settings = frame
        .settings()
        .expect("the open screen carries its section");
    let GuiSettingsContent::ServiceEmby { setup, .. } = &settings.content else {
        panic!("the Emby page carries its own content")
    };
    let rules: Vec<(&str, Requirement)> = setup
        .rules
        .iter()
        .map(|rule| (rule.name, rule.requirement))
        .collect();

    assert_eq!(
        rules,
        [
            ("serverUrl", Requirement::Required),
            ("username", Requirement::Required),
            ("password", Requirement::RequiredUnlessSaved),
        ]
    );
}

/// Contract (change `per-source-settings-pages`, design D11): a refused Snapcast
/// submit puts the field and its message on the frame as the refusal, and the
/// form-wide error stays empty because no server answered.
#[test]
fn a_refused_snapcast_submit_carries_the_refusal_not_the_form_error() {
    let mut app = mbv_client_core::stub_app_with_queue(0);
    open_settings_at(
        &mut app,
        mbv_gui::gui_core::GuiSettingsSection::ServiceSnapcast,
    );
    app.fill_snapcast_setup_form(String::new(), String::new());
    app.submit_snapcast_setup();

    let frame = frame_after_tick(&mut app);
    let settings = frame
        .settings()
        .expect("the open screen carries its section");
    let GuiSettingsContent::ServiceSnapcast { snapcast } = &settings.content else {
        panic!("the Snapcast page carries the Snapcast card's facts")
    };

    assert_eq!(
        snapcast.setup.refusal,
        Some(FormRefusal::at("snapcastHost", "Host is required"))
    );
    assert!(
        snapcast.setup.error.is_empty(),
        "the refusal is not the server's answer"
    );
}

/// Contract (change `snapclient-local-options` row 5.3): the Services
/// section's Snapcast card carries the local Snapclient options the
/// projection read holds, so the window's preference fields paint the saved
/// mixer, soundcard, and latency. A cleared option stays `None`, which the
/// window paints as the value the Snapclient defaults to.
#[test]
fn the_snapcast_card_carries_the_local_snapclient_options() {
    let projection = mbv_gui::gui_core::GuiSettingsSnapcastProjection {
        state: "Ready",
        enabled: true,
        host: Some("music.local".to_owned()),
        port: Some(1780),
        play_here: true,
        snapclient_host: None,
        snapclient_port: None,
        snapclient_player: mbv_config::Player::Alsa,
        snapclient_mixer: Some(mbv_config::Mixer::Hardware),
        snapclient_soundcard: Some("alsa_output.hdmi".to_owned()),
        snapclient_latency_ms: Some(250),
        tls: false,
        setup: mbv_gui::gui_core::GuiSettingsSnapcastSetupProjection {
            rules: &mbv_client_core::forms::SNAPCAST_SETUP_RULES,
            host: "music.local".to_owned(),
            port: "1780".to_owned(),
            ca_file: String::new(),
            cert_file: String::new(),
            key_file: String::new(),
            committed: Default::default(),
            busy: false,
            error: String::new(),
            refusal: None,
            success: String::new(),
        },
    };

    let card = mbv_gui::bridge::frame::settings::services::GuiSettingsSnapcast::from(&projection);

    assert_eq!(card.snapclient_player, mbv_config::Player::Alsa);
    assert_eq!(card.snapclient_mixer, Some(mbv_config::Mixer::Hardware));
    assert_eq!(
        card.snapclient_soundcard.as_deref(),
        Some("alsa_output.hdmi")
    );
    assert_eq!(card.snapclient_latency_ms, Some(250));
}
