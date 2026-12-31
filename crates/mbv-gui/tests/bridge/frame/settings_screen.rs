//! The Settings frame section's tests (`add-gui-settings-screen` design D9):
//! the closed screen carries no section, an open F2 section carries its rows
//! with their values, and a failed setup carries its error. Split from
//! `frame.rs` to keep that file under the line limit.

use mbv_client_core::forms::FormRefusal;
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
/// *The sidebar groups the Service pages under Services*): the Service pages
/// follow the group's first row — Subsonic between Audiobookshelf and Filesystem
/// (change `add-subsonic-service`, design D9), Filesystem between Subsonic and
/// OPDS (change `add-filesystem-service`, task 7.5), and OPDS before Feeds
/// (change `add-opds-ebook-reader`, design D3) — each names Services as its
/// parent, and no Service page is listed outside that group.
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
        &grouped[..7],
        &[
            (Wire::ServiceEmby, Some(Wire::Services)),
            (Wire::ServiceAudiobookshelf, Some(Wire::Services)),
            (Wire::ServiceSubsonic, Some(Wire::Services)),
            (Wire::ServiceFilesystem, Some(Wire::Services)),
            (Wire::ServiceOpds, Some(Wire::Services)),
            (Wire::ServiceFeeds, Some(Wire::Services)),
            (Wire::ServiceSnapcast, Some(Wire::Services)),
        ]
    );
    assert_eq!(
        grouped
            .iter()
            .filter(|(_, parent)| parent.is_some())
            .count(),
        7,
        "the seven Service pages are listed once, under Services"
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
        !setup.saved_setup.configured(),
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
    assert!(!setup.saved_setup.configured());
    assert_eq!(state, "Not configured");
}

/// The Emby page while a setup attempt runs carries the attempt fact and no
/// result (`add-gui-settings-screen` design D9, the spec's *A failed setup does
/// not echo the password*; change `unify-service-setup-lifecycle` design D5: a
/// running attempt's progress and its result are toasts, so the frame carries
/// the fact that an attempt runs and no text). That the frame carries no
/// password is the type's own guarantee now: the setup content has no field
/// that could hold one, and the window reads the Rust value directly
/// (`replace-tauri-with-blitz` D18).
#[test]
fn a_running_emby_setup_frame_carries_the_attempt_and_no_password() {
    let mut app = mbv_gui::gui_core::test_support::stub_app_with_running_emby_setup();
    open_settings_at(&mut app, mbv_gui::gui_core::GuiSettingsSection::ServiceEmby);

    let frame = frame_after_tick(&mut app);
    let settings = frame
        .settings()
        .expect("the open screen carries its section");
    let GuiSettingsContent::ServiceEmby { setup, .. } = &settings.content else {
        panic!("the Emby page carries its setup form's facts")
    };
    assert_eq!(
        setup.attempt,
        mbv_gui::gui_core::GuiSetupAttempt::Testing,
        "the frame says a Test runs"
    );
}

/// Contract (change `per-source-settings-pages`, design D11): a refused Snapcast
/// submit puts the field and its message on the frame as the refusal, and the
/// form carries no progress because no attempt runs.
#[test]
fn a_refused_snapcast_submit_carries_the_refusal_not_the_form_error() {
    let mut app = mbv_client_core::stub_app_with_queue(0);
    open_settings_at(
        &mut app,
        mbv_gui::gui_core::GuiSettingsSection::ServiceSnapcast,
    );
    app.fill_snapcast_setup_form(Default::default());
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
    assert_eq!(
        snapcast.setup.attempt,
        mbv_gui::gui_core::GuiSetupAttempt::Idle,
        "the refusal is not a running attempt"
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
        saved: 0,
        setup: mbv_gui::gui_core::GuiSettingsSnapcastSetupProjection {
            host: "music.local".to_owned(),
            port: "1780".to_owned(),
            ca_file: String::new(),
            cert_file: String::new(),
            key_file: String::new(),
            committed: Default::default(),
            attempt: mbv_gui::gui_core::GuiSetupAttempt::Idle,
            refusal: None,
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

/// The Bluetooth address of the ranked headset the frame test seeds.
const HEADSET: &str = "F4:2B:7D:11:33:6D";

/// The Bluetooth address of a paired device no entry ranks.
const SOUNDBAR: &str = "38:18:4C:06:A8:BD";

/// The `node.name` of the ranked USB DAC.
const FIIO: &str = "alsa_output.usb-fiio";

/// The `node.name` of the present sink no entry ranks.
const BUILT_IN: &str = "alsa_output.pci-built-in";

/// One present sink.
fn sink(name: &str, description: &str) -> mbv_ctrl::OutputSink {
    mbv_ctrl::OutputSink {
        name: name.to_owned(),
        description: description.to_owned(),
        bluetooth_address: None,
    }
}

/// The Playback section carries the Output priority card after its F2 rows
/// (design D8 of `output-priority`, the spec's *The Playback section edits the
/// Output priority*): the ranked group follows the saved ranking with its off
/// fact, and the not-ranked group lists the present sinks no entry ranks
/// before the paired Bluetooth devices that no entry ranks and that are not
/// present.
#[test]
fn the_playback_section_carries_the_output_priority_card() {
    use mbv_config::{OutputPriority, PriorityDevice};
    use mbv_ui_model::output_priority::OutputDeviceId;

    let _guard = mbv_config::TestStateDirGuard::new();
    let mut app = mbv_client_core::stub_app_with_queue(0);
    app.seed_output_priority_for_test(OutputPriority {
        devices: vec![
            PriorityDevice::Bluetooth {
                address: HEADSET.to_owned(),
                label: "Sonys".to_owned(),
            },
            PriorityDevice::Sink {
                name: FIIO.to_owned(),
                label: "FiiO K7".to_owned(),
            },
        ],
    });
    app.seed_audio_output_snapshot_for_test(mbv_ctrl::OutputDevicesState {
        sinks: vec![sink(FIIO, "FiiO K7"), sink(BUILT_IN, "Built-in Audio")],
        default_sink: Some(BUILT_IN.to_owned()),
        chosen: None,
        paired_bluetooth: vec![mbv_ctrl::PairedAudioDevice {
            address: SOUNDBAR.to_owned(),
            name: "Soundbar".to_owned(),
        }],
        pipewire: mbv_ctrl::PipewireReach::Reachable,
    });
    open_settings_at(&mut app, mbv_gui::gui_core::GuiSettingsSection::Playback);

    let frame = frame_after_tick(&mut app);
    let settings = frame
        .settings()
        .expect("the open screen carries its section");
    assert_eq!(settings.section, Wire::Playback);
    let GuiSettingsContent::Playback {
        rows,
        output_priority,
    } = &settings.content
    else {
        panic!("the Playback section carries its F2 rows and the Output priority card")
    };
    assert!(
        !rows.is_empty(),
        "the section keeps its F2 rows before the card"
    );

    let ranked: Vec<OutputDeviceId> = output_priority
        .ranked
        .iter()
        .map(|row| row.device.clone())
        .collect();
    assert_eq!(
        ranked,
        [
            OutputDeviceId::Bluetooth(HEADSET.to_owned()),
            OutputDeviceId::Sink(FIIO.to_owned()),
        ],
        "the ranked group follows the saved ranking"
    );
    let names: Vec<&str> = output_priority
        .ranked
        .iter()
        .map(|row| row.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["Sonys", "FiiO K7"],
        "an absent ranked device keeps its saved label"
    );
    let present: Vec<Option<bool>> = output_priority
        .ranked
        .iter()
        .map(|row| row.present)
        .collect();
    assert_eq!(
        present,
        [Some(false), Some(true)],
        "the off fact rides the row"
    );

    let not_ranked: Vec<OutputDeviceId> = output_priority
        .not_ranked
        .iter()
        .map(|row| row.device.clone())
        .collect();
    assert_eq!(
        not_ranked,
        [
            OutputDeviceId::Sink(BUILT_IN.to_owned()),
            OutputDeviceId::Bluetooth(SOUNDBAR.to_owned()),
        ],
        "the present sinks come before the paired devices that are off"
    );
    let names: Vec<&str> = output_priority
        .not_ranked
        .iter()
        .map(|row| row.name.as_str())
        .collect();
    assert_eq!(names, ["Built-in Audio", "Soundbar"]);
}
