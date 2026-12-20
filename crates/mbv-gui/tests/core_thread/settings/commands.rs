//! The Settings screen's F2-row commands (`add-gui-settings-screen` rows 5.1
//! to 5.6 and 9.2): each `settings` command reaches the shared `App` effect it
//! names, and the frame carries the result. The Settings screen's open, close,
//! and key-routing contracts stay in the parent module
//! (`tests/core_thread/settings.rs`). Mocked channel, mocked frame sink, and
//! the in-memory Emby transport only (design D13): no
//! live Owner.

use super::*;
use mbv_gui::gui_core::test_support::GuiStateSeams;

// ── Rows 5.1 to 5.6: the command arms ────────────────────────────────────

/// Send one Settings command and run one tick: the Client's production path
/// (`CoreInput::Settings`), which the core thread's input phase applies.
fn send_settings(test: &mut TestCore, command: mbv_gui::gui_core::GuiSettingsCommand) {
    test.tx.send(CoreInput::Settings(command)).unwrap();
    assert!(test.core.step(), "the core thread never quits mid-command");
}

/// Send one Playlists screen command and run one tick.
fn send_playlists(test: &mut TestCore, command: mbv_gui::gui_core::GuiPlaylistsCommand) {
    test.tx.send(CoreInput::Playlists(command)).unwrap();
    assert!(test.core.step(), "the core thread never quits mid-command");
}

/// Send one key press and run one tick.
fn send_key(test: &mut TestCore, key: Key, modifiers: KeyModifiers) {
    test.tx.send(press(key, modifiers)).unwrap();
    assert!(test.core.step(), "the core thread never quits mid-command");
}

/// Open the Settings screen through F2 (the `settings_open` action) and then
/// show `section`, so a command addresses an open screen at that section.
fn open_settings_at(test: &mut TestCore, section: mbv_gui::gui_core::GuiSettingsSection) {
    send_key(test, Key::Function(2), KeyModifiers::NONE);
    assert!(test.core.gui_settings_section_for_test().is_some());
    send_settings(
        test,
        mbv_gui::gui_core::GuiSettingsCommand::SelectSection { section },
    );
    assert_eq!(test.core.gui_settings_section_for_test(), Some(section));
}

/// The newest frame the core emitted.
fn newest_frame(test: &mut TestCore) -> crate::Held {
    test.held()
}

/// The Settings content the newest frame carries.
fn settings_content(frame: &crate::Held) -> &mbv_gui::bridge::frame::settings::GuiSettingsContent {
    &frame
        .settings()
        .as_ref()
        .expect("the frame carries the Settings screen")
        .content
}

/// One Keys row of the frame by action id: its effective chords.
fn key_row_chords(frame: &crate::Held, action: &str) -> Vec<String> {
    let mbv_gui::bridge::frame::settings::GuiSettingsContent::Keys { rows, .. } =
        settings_content(frame)
    else {
        panic!("the Keys section carries Keys content");
    };
    rows.iter()
        .find(|row| row.id == action)
        .map(|row| row.chords.clone())
        .unwrap_or_default()
}

/// An `activate` of a toggle runs the shared activation: the configuration
/// changes and the deferred save is armed (the spec's *Toggling by key*).
#[test]
fn an_activate_of_a_toggle_changes_the_config_and_arms_the_save() {
    use mbv_ui_model::settings::SettingKey;

    let _guard = mbv_config::TestStateDirGuard::new();
    let mut test = test_core_with(stub_app_with_queue(2));
    open_settings_at(&mut test, mbv_gui::gui_core::GuiSettingsSection::Queue);
    let before = test
        .core
        .app_mut()
        .settings_config_for_test()
        .always_play_next;

    send_settings(
        &mut test,
        mbv_gui::gui_core::GuiSettingsCommand::Activate {
            setting: SettingKey::AlwaysPlayNext,
        },
    );

    let app = test.core.app_mut();
    assert_eq!(
        app.settings_config_for_test().always_play_next,
        !before,
        "the toggle flipped the stored flag"
    );
    assert!(
        app.settings_save_armed_for_test(),
        "the accepted activation armed the deferred save"
    );
}

/// An `activate` of a setting whose scope is not `AllClients` is refused: the
/// TUI-only mouse support row changes neither the configuration nor the save
/// (design D4's client scope, design D5's refusal).
#[test]
fn an_activate_of_mouse_support_changes_nothing() {
    use mbv_ui_model::settings::SettingKey;

    let _guard = mbv_config::TestStateDirGuard::new();
    let mut test = test_core_with(stub_app_with_queue(2));
    open_settings_at(
        &mut test,
        mbv_gui::gui_core::GuiSettingsSection::ServiceEmby,
    );
    let before = test.core.app_mut().settings_config_for_test().mouse_support;

    send_settings(
        &mut test,
        mbv_gui::gui_core::GuiSettingsCommand::Activate {
            setting: SettingKey::MouseSupport,
        },
    );

    let app = test.core.app_mut();
    assert_eq!(
        app.settings_config_for_test().mouse_support,
        before,
        "a TUI-only setting is refused"
    );
    assert!(
        !app.settings_save_armed_for_test(),
        "a refused activation arms no save"
    );
}

/// A `setupSave` command fills the `App`'s setup form with the carried fields
/// and submits it: a setup generation starts for the carried server URL
/// (design D5).
#[test]
fn an_emby_setup_command_starts_a_generation_with_the_carried_server_url() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let mut test = test_core_with(stub_app_with_queue(2));
    open_settings_at(
        &mut test,
        mbv_gui::gui_core::GuiSettingsSection::ServiceEmby,
    );

    send_settings(
        &mut test,
        mbv_gui::gui_core::GuiSettingsCommand::SetupSave {
            service: mbv_gui::gui_core::GuiSetupService::Emby,
            fields: vec![
                mbv_gui::gui_core::SetupSecret::new(TEST_URL.to_string()),
                mbv_gui::gui_core::SetupSecret::new("user".to_string()),
                mbv_gui::gui_core::SetupSecret::new("secret".to_string()),
                mbv_gui::gui_core::SetupSecret::new(
                    mbv_client_core::forms::LAYOUT_GROUPED.to_string(),
                ),
            ],
        },
    );

    let app = test.core.app_mut();
    assert_eq!(
        app.setup_server_url_for_test().as_deref(),
        Some(TEST_URL),
        "the form carries the command's server URL"
    );
    assert!(app.setup_busy_for_test(), "the validation is in progress");
    assert!(
        app.setup_generation_started_for_test(),
        "the submit started a setup generation"
    );
}

/// A `serviceAction` of `RemoveEmby` raises the TUI's removal confirmation
/// (design D5): the Emby page's Clear reaches the same confirm the TUI's `d`
/// key does.
#[test]
fn a_remove_emby_action_raises_the_removal_confirm() {
    use mbv_ui_model::settings::ServiceActionIntent;

    let _guard = mbv_config::TestStateDirGuard::new();
    let mut test = test_core_with(stub_app_with_queue(2));
    test.core
        .app_mut()
        .set_gui_emby_service_state_for_test(mbv_core::service_runtime::ServiceState::Ready);
    open_settings_at(
        &mut test,
        mbv_gui::gui_core::GuiSettingsSection::ServiceEmby,
    );

    send_settings(
        &mut test,
        mbv_gui::gui_core::GuiSettingsCommand::ServiceAction {
            action: ServiceActionIntent::RemoveEmby,
        },
    );

    match newest_frame(&mut test).overlay() {
        Some(mbv_gui::bridge::frame::overlay::GuiOverlayFrame::Confirm { message, .. }) => assert!(
            message.contains("Remove Emby"),
            "the confirmation asks about Emby: {message}"
        ),
        overlay => panic!("the removal confirmation was not raised: {overlay:?}"),
    }
}

/// A `feedEdit` for an unknown URL changes nothing: the subscriptions are
/// addressed by URL, and an unmatched one has no row to edit (design D5).
#[test]
fn a_feed_edit_for_an_unknown_url_changes_nothing() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let mut app = stub_app_with_queue(2);
    app.seed_gui_feed_subscriptions_for_test(&[("A", "https://a")]);
    let mut test = test_core_with(app);
    open_settings_at(
        &mut test,
        mbv_gui::gui_core::GuiSettingsSection::ServiceFeeds,
    );

    send_settings(
        &mut test,
        mbv_gui::gui_core::GuiSettingsCommand::FeedEdit {
            url: "https://unknown".to_string(),
            name: "Renamed".to_string(),
            kind: mbv_queue::FeedKind::Video,
        },
    );

    let feeds = test.core.gui_settings_feeds_for_test().subscriptions;
    assert_eq!(feeds.len(), 1, "no subscription was added");
    assert_eq!(feeds[0].name, "A", "the known subscription is untouched");
    assert_eq!(feeds[0].url, "https://a");
}

/// A drained successful add result appends the subscription the worker
/// fetched (row 5.3, design D7): the Client's tick host calls the `App` drain,
/// so the saved list grows by one.
#[test]
fn an_injected_feed_add_result_appends_the_subscription() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let mut app = stub_app_with_queue(2);
    app.inject_gui_feed_add_result_for_test("Added", "https://added", mbv_queue::FeedKind::Video);
    let mut test = test_core_with(app);
    open_settings_at(
        &mut test,
        mbv_gui::gui_core::GuiSettingsSection::ServiceFeeds,
    );

    test.tx.send(CoreInput::Wake).unwrap();
    assert!(test.core.step());

    let feeds = test.core.gui_settings_feeds_for_test().subscriptions;
    assert_eq!(feeds.len(), 1, "the applied add appended one subscription");
    assert_eq!(feeds[0].name, "Added");
    assert_eq!(feeds[0].url, "https://added");
}

/// A capture to a free chord is accepted at once: the frame's row carries it,
/// `[keys]` holds it, and the next press of that chord fires the action (the
/// spec's *A rebind fires at once*).
#[test]
fn a_capture_to_a_free_chord_fires_the_action_on_the_next_key() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let (mut test, cmd_rx) = crate::playing_core_with_commands(2);
    open_settings_at(&mut test, mbv_gui::gui_core::GuiSettingsSection::Keys);

    send_settings(
        &mut test,
        mbv_gui::gui_core::GuiSettingsCommand::KeysCapture {
            target: "toggle_play_pause".to_string(),
            key: KeyEvent::new(Key::Char('j'), KeyModifiers::CONTROL),
        },
    );
    let frame = newest_frame(&mut test);
    assert_eq!(
        key_row_chords(&frame, "toggle_play_pause"),
        vec!["Ctrl+j".to_string()],
        "the row shows the accepted chord"
    );
    assert_eq!(
        mbv_client_core::load_config()
            .expect("the configuration the save wrote loads")
            .keybinds
            .router_override("toggle_play_pause")
            .map(|chord| chord.to_string()),
        Some("Ctrl+j".to_string()),
        "`[keys]` holds the edit at once"
    );

    send_key(&mut test, Key::Char('j'), KeyModifiers::CONTROL);

    assert!(
        crate::sent_pause(&cmd_rx),
        "the captured chord fired its action"
    );
}

/// A capture of another action's default chord is refused, the refusal names
/// that action, and the bindings are unchanged (the spec's *A collision names
/// the other action*).
#[test]
fn a_capture_to_another_actions_default_is_refused_naming_that_action() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let mut test = test_core_with(stub_app_with_playing_queue(2));
    open_settings_at(&mut test, mbv_gui::gui_core::GuiSettingsSection::Keys);

    send_settings(
        &mut test,
        mbv_gui::gui_core::GuiSettingsCommand::KeysCapture {
            // `toggle_mute` declares no default chord (a stray `m` muted the
            // shown owner), so the refused capture leaves it unbound.
            target: "toggle_mute".to_string(),
            // `stop`'s declared default chord.
            key: KeyEvent::new(Key::Char('S'), KeyModifiers::SHIFT),
        },
    );

    let frame = newest_frame(&mut test);
    assert_eq!(
        key_row_chords(&frame, "toggle_mute"),
        Vec::<String>::new(),
        "the refused edit bound nothing"
    );
    let mbv_gui::bridge::frame::settings::GuiSettingsContent::Keys { refusal, .. } =
        settings_content(&frame)
    else {
        panic!("the Keys section carries Keys content");
    };
    let refusal = refusal.as_ref().expect("the refusal rides the frame");
    assert_eq!(
        refusal.action, "toggle_mute",
        "the refusal names the edited action"
    );
    assert!(
        refusal.text.contains("stop"),
        "the refusal names the action that owns the chord: {}",
        refusal.text
    );
}

/// The Keys section lists no action without a GUI effect (design D4): the
/// TUI-only `help_open` has no row, so the screen offers no chord the GUI
/// would silently ignore.
#[test]
fn the_keys_frame_lists_no_tui_only_action() {
    let mut test = test_core_with(stub_app_with_queue(2));
    open_settings_at(&mut test, mbv_gui::gui_core::GuiSettingsSection::Keys);

    let frame = newest_frame(&mut test);
    let mbv_gui::bridge::frame::settings::GuiSettingsContent::Keys { rows, .. } =
        settings_content(&frame)
    else {
        panic!("the Keys section carries Keys content");
    };
    assert!(
        rows.iter().all(|row| row.id != "help_open"),
        "no TUI-only action is listed"
    );
}

/// A playlists `Action` of play replaces the empty queue with the playlist's
/// items, and the drained `DismissSidebar(Playlists)` closes the screen so the
/// replaced queue shows.
#[test]
fn a_playlist_play_on_an_empty_queue_closes_the_screen() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let (app, cmd_rx) = mbv_client_core::stub_app_with_queue_and_cmd_rx(0);
    let mut test = test_core_with(app);
    send_playlists(&mut test, mbv_gui::gui_core::GuiPlaylistsCommand::Toggle);
    assert!(test.core.gui_playlists_open_for_test());
    let http = mbv_net::mock_http::MockHttp::new();
    http.respond_when(
        "/Playlists/pl/Items",
        200,
        r#"{"Items":[{"Id":"a","Name":"One","Type":"Audio","MediaType":"Audio"}],"TotalRecordCount":1}"#,
    );
    let app = test.core.app_mut();
    app.set_gui_emby_client_for_test(crate::test_emby_client(&http));
    app.seed_saved_playlists_for_test(&[("pl", "Road Trip")]);

    send_playlists(
        &mut test,
        mbv_gui::gui_core::GuiPlaylistsCommand::Action {
            id: "pl".to_string(),
            action: mbv_ui_msg::MusicTreeAction::Play,
        },
    );

    let replaces: Vec<(usize, mbv_queue::QueueSource)> = cmd_rx
        .try_iter()
        .filter_map(|command| match command {
            mbv_ctrl::CtrlCmd::UnifiedQueueReplace { items, source, .. } => {
                Some((items.len(), source))
            }
            _ => None,
        })
        .collect();
    assert_eq!(replaces.len(), 1, "one queue replacement was sent");
    assert_eq!(replaces[0].0, 1, "the playlist's one playable item");
    assert!(
        matches!(&replaces[0].1, mbv_queue::QueueSource::Playlist { id: Some(id), .. } if id == "pl"),
        "the replacement names the playlist: {:?}",
        replaces[0].1
    );
    assert!(
        !test.core.gui_playlists_open_for_test(),
        "the drained dismissal closed the screen"
    );
}

/// The reset returns the GUI to Home with no kept album, expands the
/// panel, leaves the queue's slots alone, rises the reset counter, and deletes
/// the saved launch location (design D10, the spec's *Reset returns to
/// Home*).
#[test]
fn a_reset_returns_to_home_and_clears_the_launch_location() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let mut app = stub_app_with_queue(2);
    app.set_client_capabilities_for_test(transport_client_capabilities());
    app.seed_gui_music_library_tab_for_test();
    app.seed_gui_music_albums_for_test(0, "grp-soul", &[("alb-3ft", "3 Feet High")]);
    app.pick_gui_album_for_test(0, "alb-3ft");
    mbv_config::save_gui_launch_state(&mbv_config::first_launch())
        .expect("the saved launch location is written");
    // A fresh `App` carries epoch 0, and the panel section reaches the window
    // only through a build, so the reset's rise is what the frame shows.
    let epoch_before = 0;
    let mut test = test_core_with(app);
    open_settings_at(&mut test, mbv_gui::gui_core::GuiSettingsSection::Actions);
    send_key(&mut test, Key::Char('z'), KeyModifiers::NONE);
    send_key(&mut test, Key::Char('q'), KeyModifiers::NONE);
    let toggles = test.core.gui_panel_toggles_for_test();
    assert!(
        toggles.collapsed && toggles.queue_folded,
        "the toggles were on before the reset"
    );

    send_settings(
        &mut test,
        mbv_gui::gui_core::GuiSettingsCommand::ResetUiState,
    );

    let frame = newest_frame(&mut test);
    assert!(frame.settings().is_none(), "the reset closed the screen");
    assert_eq!(
        frame.queue().rows.len(),
        2,
        "the queue's slots are unchanged"
    );
    assert_eq!(
        frame.panel().ui_reset_epoch,
        epoch_before + 1,
        "the reset counter rode the panel section and rose"
    );
    let app = test.core.app_mut();
    assert_eq!(
        app.tab_for_test(),
        mbv_ui_model::tab_selection::TabSelection::Home,
        "the Library shows Home"
    );
    assert!(
        app.gui_music_kept_album_for_test(0).is_none(),
        "no kept album survives the reset"
    );
    let toggles = test.core.gui_panel_toggles_for_test();
    assert!(
        !toggles.collapsed && !toggles.queue_folded,
        "the panel toggles are off"
    );
    assert!(
        !mbv_config::gui_launch_state_path().exists(),
        "the saved launch location is gone"
    );
}

/// The Emby `VirtualFolders` response that carries one Music library: every
/// views path the Library section's load reads answers with it.
const MUSIC_VIEWS: &str = r#"[{"ItemId":"lib-music","Name":"Music","CollectionType":"music"}]"#;

/// The Emby unfiltered `/Sessions` response that carries one peer `mbv` device
/// advertising a direct-connect port, so the routes list has one routable
/// candidate to name.
const PEER_SESSIONS: &str = r#"[{"Id":"sess-1","DeviceId":"device-peer",
    "DeviceName":"Living Room","Client":"mbv","UserName":"ada",
    "RemoteEndPoint":"192.168.1.20:8096","SupportsRemoteControl":true,
    "SupportedCommands":["mbv-direct-tcp-port:47788"],"PlayState":{}}]"#;

/// A `routeDevices` command for a loaded route library fills that library's
/// device candidates in the frame (row 5.1, design D9's Library content, the
/// spec's *Selecting a library lists its devices*).
#[test]
fn a_route_devices_command_fills_the_library_device_candidates() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let http = mbv_net::mock_http::MockHttp::new();
    // Every request answers by path (never a consumed script): the frame's
    // section loads run in no fixed order, so a count script runs dry and
    // the unscripted request stalls the step.
    http.respond_when("/Sessions", 200, PEER_SESSIONS);
    http.respond_when(" /", 200, MUSIC_VIEWS);
    let mut test = test_core_with(stub_app_with_queue(2));
    // The client lands after the core's construction, as the playlist arm's
    // test seeds it: the shared startup step is not this arm's subject.
    test.core
        .app_mut()
        .set_gui_emby_client_for_test(crate::test_emby_client(&http));
    open_settings_at(&mut test, mbv_gui::gui_core::GuiSettingsSection::Library);

    send_settings(
        &mut test,
        mbv_gui::gui_core::GuiSettingsCommand::RouteDevices {
            library: "music".to_string(),
        },
    );

    let frame = newest_frame(&mut test);
    let mbv_gui::bridge::frame::settings::GuiSettingsContent::Library {
        selected, devices, ..
    } = settings_content(&frame)
    else {
        panic!("the Library section carries the Library content");
    };
    assert_eq!(selected.as_deref(), Some("music"), "the frame names it");
    let devices = devices
        .as_ref()
        .expect("the candidates ride the frame after the fetch");
    assert_eq!(devices.len(), 1, "the one routable peer device");
    assert_eq!(devices[0].name, "Living Room");
    assert_eq!(
        devices[0].endpoint.as_deref(),
        Some("tcp://192.168.1.20:47788"),
        "the candidate carries its direct-connect endpoint"
    );
}

/// The Library section projects its choice rows and routes only: the
/// `LibraryRoutes` F2 row is absent, because its TUI popup's work lives inline
/// in this section and its activation would raise an overlay the GUI drops
/// (design D9). Each choice-list row carries its `applyChoices` kind, so the
/// window never derives it from the row's name (design D11 *Choice kind*).
#[test]
fn the_library_section_projects_no_library_routes_row() {
    let _guard = mbv_config::TestStateDirGuard::new();
    let http = mbv_net::mock_http::MockHttp::new();
    // Every request answers by path (see the routeDevices arm's test): the
    // section's loads interleave, so a count script cannot cover them all.
    http.respond_when(" /", 200, MUSIC_VIEWS);
    let mut test = test_core_with(stub_app_with_queue(2));
    // The client lands after the core's construction, as the playlist arm's
    // test seeds it: the shared startup step is not this row's subject.
    test.core
        .app_mut()
        .set_gui_emby_client_for_test(crate::test_emby_client(&http));
    open_settings_at(&mut test, mbv_gui::gui_core::GuiSettingsSection::Library);

    let frame = newest_frame(&mut test);
    let mbv_gui::bridge::frame::settings::GuiSettingsContent::Library { rows, routes, .. } =
        settings_content(&frame)
    else {
        panic!("the Library section carries the Library content");
    };
    let keys: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(keys, ["hiddenLibraries", "feedViewLibraries"]);
    assert_eq!(
        rows[0].choices_kind,
        Some(mbv_gui::bridge::settings::GuiChoicesKind::HiddenLibraries),
        "the Hidden libraries row carries its apply kind"
    );
    assert_eq!(
        rows[1].choices_kind,
        Some(mbv_gui::bridge::settings::GuiChoicesKind::FeedViewLibraries),
        "the Feed view libraries row carries its apply kind"
    );
    assert!(
        routes
            .as_ref()
            .is_some_and(|routes| routes.iter().any(|route| route.library == "music")),
        "the routable libraries ride the frame's routes"
    );
}

/// The Playback pick rows carry their value list, and `setValue` accepts only
/// a listed value (row 9.2, design D13, the spec's *Value settings are picked
/// from their list*): Subtitle language lists `""` (painted as Any) plus My
/// languages, a listed value sets the configuration, and a value the list does
/// not offer changes nothing.
#[test]
fn a_set_value_sets_a_listed_value_and_refuses_an_unlisted_one() {
    use mbv_ui_model::settings::SettingKey;

    let _guard = mbv_config::TestStateDirGuard::new();
    let mut test = test_core_with(stub_app_with_queue(2));
    test.core
        .app_mut()
        .seed_gui_my_languages_for_test(&["English", "Chinese"]);
    open_settings_at(&mut test, mbv_gui::gui_core::GuiSettingsSection::Playback);

    let frame = newest_frame(&mut test);
    let mbv_gui::bridge::frame::settings::GuiSettingsContent::Playback { rows, .. } =
        settings_content(&frame)
    else {
        panic!("the Playback section carries the F2 rows");
    };
    let row = rows
        .iter()
        .find(|row| row.key == "subtitleLanguage")
        .expect("the Playback section projects its Subtitle language row");
    assert_eq!(
        row.kind,
        mbv_gui::bridge::frame::settings::rows::GuiSettingRowKind::Pick,
        "the value row is a pick"
    );
    let listed: Vec<&str> = row
        .values
        .as_ref()
        .expect("the pick row carries its value list")
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(listed, ["", "English", "Chinese"], "Any, then My languages");

    send_settings(
        &mut test,
        mbv_gui::gui_core::GuiSettingsCommand::SetValue {
            setting: SettingKey::SubtitleLanguage,
            value: "Chinese".to_string(),
        },
    );
    assert_eq!(
        test.core.app_mut().settings_config_for_test().subtitle_lang,
        "Chinese",
        "a listed value is set"
    );

    send_settings(
        &mut test,
        mbv_gui::gui_core::GuiSettingsCommand::SetValue {
            setting: SettingKey::SubtitleLanguage,
            value: "Klingon".to_string(),
        },
    );
    assert_eq!(
        test.core.app_mut().settings_config_for_test().subtitle_lang,
        "Chinese",
        "a value outside the list changes nothing"
    );
}

/// A rank act names its device, never an index, and reaches the core intent
/// (design D8 of `output-priority`): the device leaves the not-ranked group and
/// enters the ranked group at the position the act carries, and the frame
/// carries the result.
#[test]
fn a_rank_act_ranks_the_device_at_its_position() {
    use mbv_config::{OutputPriority, PriorityDevice};
    use mbv_ui_model::output_priority::OutputDeviceId;

    /// The `node.name` of the ranked USB DAC.
    const FIIO: &str = "alsa_output.usb-fiio";
    /// The `node.name` of the present sink no entry ranks.
    const BUILT_IN: &str = "alsa_output.pci-built-in";

    let _guard = mbv_config::TestStateDirGuard::new();
    let mut test = test_core_with(stub_app_with_queue(2));
    test.core
        .app_mut()
        .seed_output_priority_for_test(OutputPriority {
            devices: vec![PriorityDevice::Sink {
                name: FIIO.to_owned(),
                label: "FiiO K7".to_owned(),
            }],
        });
    test.core
        .app_mut()
        .seed_audio_output_snapshot_for_test(mbv_ctrl::OutputDevicesState {
            sinks: vec![
                mbv_ctrl::OutputSink {
                    name: FIIO.to_owned(),
                    description: "FiiO K7".to_owned(),
                    bluetooth_address: None,
                },
                mbv_ctrl::OutputSink {
                    name: BUILT_IN.to_owned(),
                    description: "Built-in Audio".to_owned(),
                    bluetooth_address: None,
                },
            ],
            default_sink: Some(BUILT_IN.to_owned()),
            chosen: None,
            paired_bluetooth: Vec::new(),
            pipewire: mbv_ctrl::PipewireReach::Reachable,
        });
    open_settings_at(&mut test, mbv_gui::gui_core::GuiSettingsSection::Playback);

    send_settings(
        &mut test,
        mbv_gui::gui_core::GuiSettingsCommand::RankOutputDevice {
            device: OutputDeviceId::Sink(BUILT_IN.to_owned()),
            position: 0,
        },
    );

    let frame = newest_frame(&mut test);
    let mbv_gui::bridge::frame::settings::GuiSettingsContent::Playback {
        output_priority, ..
    } = settings_content(&frame)
    else {
        panic!("the Playback section carries the Output priority card");
    };
    let ranked: Vec<&str> = output_priority
        .ranked
        .iter()
        .map(|row| row.name.as_str())
        .collect();
    assert_eq!(
        ranked,
        ["Built-in Audio", "FiiO K7"],
        "the rank act reached the core intent at the position it named"
    );
    assert!(
        output_priority.not_ranked.is_empty(),
        "the ranked device left the not-ranked group"
    );
}
