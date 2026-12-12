use super::*;
use crate::UiConfig;
use mbv_config::PanelConfig;
use rstest::rstest;

/// The `Reserve space` row presents the saved `[panel] reserve` flag: the
/// boolean row's label and the on/off value text of `cfg.panel.reserve`.
#[test]
fn the_reserve_space_row_labels_and_reads_the_saved_reserve() {
    let cfg = mbv_config::Config {
        panel: PanelConfig {
            reserve: false,
            ..PanelConfig::default()
        },
        ..mbv_config::Config::default()
    };

    assert_eq!(setting_label(SettingKey::PanelReserve), "Reserve space");
    assert_eq!(
        setting_value(SettingKey::PanelReserve, &cfg, &UiConfig::default()),
        bool_val(false)
    );
}

/// The `Reserve space` row flips the saved reserve flag in the candidate
/// config, so the next pinned collapse asks for the flipped mode.
#[test]
fn the_reserve_space_row_toggles_the_saved_reserve() {
    let stepped = changed_panel_config(SettingKey::PanelReserve, PanelConfig::default(), 0, None)
        .expect("a Reserve space toggle changes the panel config");

    assert!(!stepped.reserve);
}

/// The `Video in window` row's wire name round-trips through `from_name`, so
/// a stale frame's activate command still names the row it painted, and the
/// row presents and reads the `[mpv] video_in_window` flag (change
/// `add-gui-inline-video`, design D13).
#[test]
fn the_video_in_window_row_names_round_trips_and_reads_the_flag() {
    let cfg = mbv_config::Config {
        video_in_window: true,
        ..mbv_config::Config::default()
    };

    assert_eq!(SettingKey::VideoInWindow.name(), "videoInWindow");
    assert_eq!(
        SettingKey::from_name("videoInWindow"),
        Some(SettingKey::VideoInWindow)
    );
    assert_eq!(setting_label(SettingKey::VideoInWindow), "Video in window");
    assert_eq!(
        setting_kind(SettingKey::VideoInWindow),
        SettingValueKind::Boolean
    );
    assert_eq!(
        setting_value(SettingKey::VideoInWindow, &cfg, &UiConfig::default()),
        bool_val(true)
    );
}

/// The Tray row (labelled `Show systray icon`) shows whether the Tray is
/// enabled, not the stored preference: with stay-alive on the row reads on
/// even when the preference is off (contract `local-daemon-tray` "Row while
/// stay-alive is on").
#[test]
fn tray_row_reads_on_while_stay_alive_is_on() {
    let cfg = mbv_config::Config {
        stay_alive: true,
        show_systray_icon: false,
        ..mbv_config::Config::default()
    };

    let value = setting_value(SettingKey::ShowSysTrayIcon, &cfg, &UiConfig::default());

    assert_eq!(value, bool_val(true));
}

/// The `Accent color` row's cycle contract (issue #875): the row steps through
/// the fixed palette, then through the custom colour the shell holds (if
/// any), then wraps to the palette's first entry — so a custom colour is
/// reachable again after a full round trip.
#[rstest]
#[case::default_steps_to_next_list_entry(
    mbv_config::DEFAULT_PANEL_ACCENT_COLOR,
    None,
    mbv_config::PanelAccentColor([0x7f, 0xc8, 0xda]),
)]
#[case::last_entry_wraps_to_first(
    mbv_config::PanelAccentColor([0xff, 0xff, 0xff]),
    None,
    mbv_config::DEFAULT_PANEL_ACCENT_COLOR,
)]
#[case::custom_steps_to_first(
    mbv_config::PanelAccentColor([0x12, 0x34, 0x56]),
    Some(mbv_config::PanelAccentColor([0x12, 0x34, 0x56])),
    mbv_config::DEFAULT_PANEL_ACCENT_COLOR,
)]
#[case::last_palette_entry_steps_to_custom(
    mbv_config::PanelAccentColor([0xff, 0xff, 0xff]),
    Some(mbv_config::PanelAccentColor([0x12, 0x34, 0x56])),
    mbv_config::PanelAccentColor([0x12, 0x34, 0x56]),
)]
fn accent_color_cycle_steps_through_the_palette_then_the_held_custom_colour(
    #[case] configured: mbv_config::PanelAccentColor,
    #[case] custom: Option<mbv_config::PanelAccentColor>,
    #[case] expected: mbv_config::PanelAccentColor,
) {
    let panel = PanelConfig {
        accent_color: configured,
        ..PanelConfig::default()
    };
    let stepped = changed_panel_config(SettingKey::PanelAccentColor, panel, 1, custom)
        .expect("an Accent color step changes the panel config");
    assert_eq!(stepped.accent_color, expected);
}

/// The GUI Settings screen lists only `AllClients` rows, so the pinned-panel
/// placement, gutter, and accent rows declare `AllClients` (design D9). The
/// Panel page entry stays `TuiOnly`; one unaffected key stands for the rest
/// of the shared set.
#[rstest]
#[case::side_is_shared(SettingKey::PanelSide, SettingScope::AllClients)]
#[case::gutter_is_shared(SettingKey::PanelGutterLeft, SettingScope::AllClients)]
#[case::accent_color_is_shared(SettingKey::PanelAccentColor, SettingScope::AllClients)]
#[case::panel_entry_stays_tui_only(SettingKey::Panel, SettingScope::TuiOnly)]
#[case::unrelated_key_is_shared(SettingKey::StayAlive, SettingScope::AllClients)]
fn setting_scope_declares_the_pinned_panel_rows(
    #[case] key: SettingKey,
    #[case] expected: SettingScope,
) {
    assert_eq!(key.scope(), expected);
}

/// Panel gutter rows step by the press's delta: one per press, and ten with
/// Shift (the interaction's own multiplier).
#[rstest]
#[case::gutter_steps_one(1, 1)]
#[case::gutter_steps_ten_with_shift(10, 10)]
fn panel_gutter_rows_step_by_the_press_delta(#[case] press: i32, #[case] expected_gutter_top: i32) {
    let stepped = changed_panel_config(
        SettingKey::PanelGutterTop,
        PanelConfig::default(),
        press,
        None,
    )
    .expect("a Panel stepper row changes the panel config");

    assert_eq!(stepped.gutter_top, expected_gutter_top);
}
