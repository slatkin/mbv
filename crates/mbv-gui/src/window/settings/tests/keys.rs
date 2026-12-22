//! The Settings screen's key router (the contracts of `keys.test.ts`, plus
//! the pick-menu key contracts of `SettingsPickButton.test.ts`): an active
//! capture swallows its key and sends `keysCapture`, Esc cancels a capture
//! without a send, Esc walks the pane ladder (content to sidebar, then
//! `close`), Space on the sidebar stays the core's play/pause, Enter on a
//! pick row opens its menu, and the open menu's Enter sends `setValue` while
//! its Esc closes with no send.

use dioxus_native::prelude::*;
use mbv_config::Mixer;
use mbv_ui_model::output_priority::{OutputDeviceId, OutputPriorityCard, OutputPriorityRow};
use mbv_ui_msg::{Key, KeyModifiers};
use rstest::rstest;

use crate::bridge::frame::settings::rows::GuiSettingRow;
use crate::bridge::frame::settings::services::{
    GuiSettingsSetup, GuiSettingsSnapcast, GuiSettingsSnapcastSetup,
};
use crate::bridge::frame::settings::{GuiSettingsContent, GuiSettingsFrame, GuiSettingsSection};
use crate::gui_core::GuiSettingsCommand;
use crate::window::settings::entries::{entry_id, settings_entries};
use crate::window::settings::service_setup::{
    SNAPCLIENT_MIXER_FIELD, SNAPCLIENT_PLAYER_FIELD, SetupCard,
};
use crate::window::settings::state::{
    SettingsPane, SettingsState, current_settings_entries, entry_id_string,
};

use super::{Facts, dom, frame, press, press_key, run, settings_commands, toggle_row};

/// A Services-section Snapcast card with no saved setup.
fn snapcast() -> GuiSettingsSnapcast {
    GuiSettingsSnapcast {
        state: "Not configured".to_owned(),
        enabled: true,
        host: None,
        port: None,
        play_here: false,
        snapclient_host: None,
        snapclient_port: None,
        snapclient_player: mbv_config::Player::Pulse,
        snapclient_mixer: None,
        snapclient_soundcard: None,
        snapclient_latency_ms: None,
        tls: false,
        saved: 0,
        setup: GuiSettingsSnapcastSetup::default(),
    }
}

/// A settings frame over the Queue section: the sidebar's full section list
/// and a two-row content.
fn settings() -> GuiSettingsFrame {
    frame(
        GuiSettingsSection::Queue,
        &[
            GuiSettingsSection::Services,
            GuiSettingsSection::Playback,
            GuiSettingsSection::Queue,
            GuiSettingsSection::Actions,
            GuiSettingsSection::Keys,
        ],
        GuiSettingsContent::Rows {
            rows: vec![
                toggle_row("consumeAudio", "Consume audio", true),
                toggle_row("alwaysPlayNext", "Always play next", false),
            ],
        },
    )
}

/// A settings frame over the Playback section with one pick row.
fn pick_settings() -> GuiSettingsFrame {
    frame(
        GuiSettingsSection::Playback,
        &[GuiSettingsSection::Playback],
        GuiSettingsContent::Rows {
            rows: vec![GuiSettingRow {
                key: "subtitleLanguage".to_owned(),
                label: "Subtitle language".to_owned(),
                kind: crate::bridge::frame::settings::rows::GuiSettingRowKind::Pick,
                value: "English".to_owned(),
                flag: None,
                choices: None,
                choices_kind: None,
                values: Some(vec![
                    String::new(),
                    "English".to_owned(),
                    "French".to_owned(),
                ]),
            }],
        },
    )
}

/// Contract (`keys.test.ts`): a capture swallows F2 and sends keysCapture —
/// F2 is its candidate, not the core's settings toggle, and the sent command
/// carries the capture target and the raw DOM key.
#[test]
fn a_capture_swallows_f2_and_sends_keys_capture() {
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        state.start_keys_capture("next_track");
        press(state, facts, "f2", "F2", &settings());
    });
    assert_eq!(facts, vec!["f2=Handled"]);
    assert_eq!(
        settings_commands(&rx),
        vec![crate::gui_core::GuiSettingsCommand::KeysCapture {
            target: "next_track".to_owned(),
            key: mbv_ui_msg::KeyEvent::new(Key::Function(2), KeyModifiers::NONE),
        }],
    );
}

/// Contract (`keys.test.ts`): Esc cancels a capture and sends nothing.
#[test]
fn esc_cancels_a_capture_and_sends_nothing() {
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        state.start_keys_capture("next_track");
        press(state, facts, "escape", "Escape", &settings());
        let held = state.ui.peek().capture.is_none();
        facts
            .lock()
            .expect("facts")
            .push(format!("captureCleared={held}"));
    });
    assert_eq!(facts, vec!["escape=Handled", "captureCleared=true"]);
    assert_eq!(
        settings_commands(&rx),
        [] as [crate::gui_core::GuiSettingsCommand; 0]
    );
}

/// Contract (`keys.test.ts`): the Esc ladder — content hands the keyboard
/// back to the sidebar, and the sidebar's Esc closes the screen.
#[test]
fn esc_moves_content_to_the_sidebar_then_sends_close() {
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        let mut ui = state.ui;
        ui.with_mut(|ui| {
            ui.pane = SettingsPane::Content;
            ui.section = Some(GuiSettingsSection::Queue);
        });
        press(state, facts, "esc1", "Escape", &settings());
        let pane = state.ui.peek().pane;
        facts.lock().expect("facts").push(format!("pane={pane:?}"));
        press(state, facts, "esc2", "Escape", &settings());
    });
    assert_eq!(facts, vec!["esc1=Handled", "pane=Sidebar", "esc2=Handled"],);
    assert_eq!(
        settings_commands(&rx),
        vec![crate::gui_core::GuiSettingsCommand::Close],
    );
}

/// Contract (`keys.test.ts`): Space on the sidebar goes to the core.
#[test]
fn space_on_the_sidebar_goes_to_the_core() {
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        let mut ui = state.ui;
        ui.with_mut(|ui| {
            ui.pane = SettingsPane::Sidebar;
            ui.section = Some(GuiSettingsSection::Queue);
        });
        press(state, facts, "space", " ", &settings());
    });
    assert_eq!(facts, vec!["space=Core(None)"]);
    assert_eq!(
        settings_commands(&rx),
        [] as [crate::gui_core::GuiSettingsCommand; 0]
    );
}

/// Contract (`keys.test.ts`): Enter on a pick row opens its value list (the
/// spec's *Value settings are picked from their list*) and sends nothing;
/// the menu's own choice sends `setValue`.
#[test]
fn enter_on_a_pick_row_opens_its_menu_and_sends_nothing() {
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        let mut ui = state.ui;
        ui.with_mut(|ui| ui.pane = SettingsPane::Content);
        press(state, facts, "enter", "Enter", &pick_settings());
        let menu = state.pick_menu.peek().clone();
        facts
            .lock()
            .expect("facts")
            .push(format!("menu={:?}", menu.map(|menu| menu.setting)));
    });
    assert_eq!(
        facts,
        vec!["enter=Handled", "menu=Some(\"subtitleLanguage\")"]
    );
    assert_eq!(
        settings_commands(&rx),
        [] as [crate::gui_core::GuiSettingsCommand; 0]
    );
}

/// A Snapcast page frame over a configured Snapcast card whose saved mixer is
/// `mixer` and saved player is `player`: its committed values name the same
/// choices, so the fill seeds the form's picks with them.
fn snapcast_pick_settings(mixer: Option<Mixer>, player: mbv_config::Player) -> GuiSettingsFrame {
    let mut card = GuiSettingsSnapcast {
        state: "Ready".to_owned(),
        host: Some("music.local".to_owned()),
        port: Some(1780),
        snapclient_player: player,
        snapclient_mixer: mixer,
        ..snapcast()
    };
    card.setup.committed = [
        "music.local".to_owned(),
        "1780".to_owned(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        player.as_str().to_owned(),
        mixer.map_or_else(String::new, |mixer| mixer.as_str().to_owned()),
    ];
    frame(
        GuiSettingsSection::ServiceSnapcast,
        &[GuiSettingsSection::ServiceSnapcast],
        GuiSettingsContent::ServiceSnapcast {
            snapcast: Box::new(card),
        },
    )
}

/// Put the content cursor on the pick `field` names, open it, walk it down one
/// row, choose that row, then reopen and close it with Esc, recording the open
/// menu after each step. The frame and the field are the caller's.
fn walk_snapclient_pick(
    carried: &GuiSettingsFrame,
    field: &'static str,
    facts: &Facts,
    state: &SettingsState,
) {
    state.sync_settings_frame(Some(carried));
    let entries = settings_entries(&carried.content, &[], None, None);
    let id = entry_id::service_field(SetupCard::Snapcast, field);
    let index = entries
        .iter()
        .position(|entry| entry_id_string(entry) == id)
        .expect("the pick is a content entry");
    let mut ui = state.ui;
    ui.with_mut(|ui| {
        ui.pane = SettingsPane::Content;
        ui.content_cursor = index;
    });
    press(state, facts, "open", "Enter", carried);
    let menu = state
        .ui
        .peek()
        .choice_menu
        .map(|menu| (menu.field, menu.cursor));
    facts
        .lock()
        .expect("facts")
        .push(format!("opened={menu:?}"));
    press(state, facts, "down", "ArrowDown", carried);
    press(state, facts, "choose", "Enter", carried);
    let open = state.ui.peek().choice_menu;
    facts
        .lock()
        .expect("facts")
        .push(format!("chosen={open:?}"));
    press(state, facts, "reopen", "Enter", carried);
    press(state, facts, "escape", "Escape", carried);
    let open = state.ui.peek().choice_menu;
    facts
        .lock()
        .expect("facts")
        .push(format!("closed={open:?}"));
    facts.lock().expect("facts").push(format!(
        "form={:?}",
        state.setup_field_values(SetupCard::Snapcast)
    ));
}

/// The open pick after each step, as [`walk_snapclient_pick`] records it: the
/// pick's field, the row it opens on, and the form the choice left.
fn pick_walk_facts(field: &str, opened: usize, form: &str) -> Vec<String> {
    vec![
        "open=Handled".to_owned(),
        format!("opened=Some((\"{field}\", {opened}))"),
        "down=Handled".to_owned(),
        "choose=Handled".to_owned(),
        "chosen=None".to_owned(),
        "reopen=Handled".to_owned(),
        "escape=Handled".to_owned(),
        "closed=None".to_owned(),
        format!("form={form}"),
    ]
}

/// Contract (change `unify-service-setup-lifecycle` row 7.2, design D2, spec
/// `snapcast-snapclient` *A typed change or a pick SHALL save nothing until the
/// user presses the form's Save*): Enter on the mixer entry opens its menu on the
/// mixer the form shows, Up and Down walk the values, Enter chooses the cursor's
/// value into the form's own field, and Esc closes the menu. The pick sends
/// nothing, so the Save is what carries the mixer to the core.
#[test]
fn the_keyboard_chooses_the_snapclient_mixer_into_the_form_and_sends_nothing() {
    let carried = snapcast_pick_settings(Some(Mixer::Software), mbv_config::Player::Pulse);
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        walk_snapclient_pick(&carried, SNAPCLIENT_MIXER_FIELD, facts, state);
    });

    assert_eq!(
        facts,
        pick_walk_facts(
            SNAPCLIENT_MIXER_FIELD,
            1,
            r#"["music.local", "1780", "", "", "", "", "", "", "", "pulse", "hardware"]"#
        ),
        "the menu opens on the form's mixer, and the chosen row is the form's"
    );
    assert!(
        settings_commands(&rx).is_empty(),
        "a pick's choice sends nothing: the form carries it to the Save"
    );
}

/// Contract (design D2): the player pick rides the same keyboard ladder as the
/// mixer pick, opening on the player the form shows and writing the chosen one
/// into the form.
#[test]
fn the_keyboard_chooses_the_snapclient_player_into_the_form() {
    let carried = snapcast_pick_settings(None, mbv_config::Player::Pulse);
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        walk_snapclient_pick(&carried, SNAPCLIENT_PLAYER_FIELD, facts, state);
    });

    assert_eq!(
        facts,
        pick_walk_facts(
            SNAPCLIENT_PLAYER_FIELD,
            0,
            r#"["music.local", "1780", "", "", "", "", "", "", "", "alsa", ""]"#
        ),
        "the menu opens on the form's player, and the chosen row is the form's"
    );
    assert!(
        settings_commands(&rx).is_empty(),
        "a pick's choice sends nothing: the form carries it to the Save"
    );
}

/// Contract (`keys.test.ts`): Esc from the sidebar closes the screen even with
/// a setup form open — the form's own steps belong to the content pane (the
/// spec's *Esc closes the screen from the sidebar*).
#[test]
fn esc_from_the_sidebar_with_a_setup_form_open_sends_close() {
    let setup_frame = frame(
        GuiSettingsSection::ServiceEmby,
        &[GuiSettingsSection::ServiceEmby],
        GuiSettingsContent::ServiceEmby {
            state: "Not configured".to_owned(),
            setup: GuiSettingsSetup::default(),
        },
    );
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        press(state, facts, "escape", "Escape", &setup_frame);
    });
    assert_eq!(facts, vec!["escape=Handled"]);
    assert_eq!(
        settings_commands(&rx),
        vec![crate::gui_core::GuiSettingsCommand::Close],
    );
}

/// Contract (`SettingsPickButton.test.ts`): Enter on a menu entry sends
/// setValue with that value, and the menu closes.
#[test]
fn enter_on_a_menu_entry_sends_set_value_with_that_value() {
    let values = vec![String::new(), "English".to_owned(), "French".to_owned()];
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        state.open_pick_menu("subtitleLanguage", "English", &values);
        press(state, facts, "down", "ArrowDown", &pick_settings());
        press(state, facts, "enter", "Enter", &pick_settings());
        let open = state.pick_menu.peek().is_some();
        facts
            .lock()
            .expect("facts")
            .push(format!("menuOpen={open}"));
    });
    assert_eq!(
        facts,
        vec!["down=Handled", "enter=Handled", "menuOpen=false"]
    );
    assert_eq!(
        settings_commands(&rx),
        vec![crate::gui_core::GuiSettingsCommand::SetValue {
            setting: mbv_ui_model::settings::SettingKey::from_name("subtitleLanguage")
                .expect("the fixture names a declared setting"),
            value: "French".to_owned(),
        }],
    );
}

/// Contract (`SettingsPickButton.test.ts`): Esc closes the menu and sends
/// nothing.
#[test]
fn esc_closes_the_menu_and_sends_nothing() {
    let values = vec![String::new(), "English".to_owned(), "French".to_owned()];
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        state.open_pick_menu("subtitleLanguage", "English", &values);
        press(state, facts, "escape", "Escape", &pick_settings());
        let open = state.pick_menu.peek().is_some();
        facts
            .lock()
            .expect("facts")
            .push(format!("menuOpen={open}"));
    });
    assert_eq!(facts, vec!["escape=Handled", "menuOpen=false"]);
    assert_eq!(
        settings_commands(&rx),
        [] as [crate::gui_core::GuiSettingsCommand; 0]
    );
}

/// The `node.name` of the ranked DAC the card's key cases act on.
const FIIO: &str = "alsa_output.usb-fiio";

/// The `node.name` of the present sink no saved entry ranks.
const HEADSET: &str = "alsa_output.usb-headset";

/// One card row naming the sink `name`, this machine present.
fn card_row(name: &str) -> OutputPriorityRow {
    OutputPriorityRow {
        device: OutputDeviceId::Sink(name.to_owned()),
        name: name.to_owned(),
        present: Some(true),
    }
}

/// The Playback frame the card's key cases run over: the DAC ranked, and the
/// headset present and not ranked. One ranked row makes the end of the ranked
/// group the second place, so a rank-last act names position 1.
fn card_settings() -> GuiSettingsFrame {
    frame(
        GuiSettingsSection::Playback,
        &[GuiSettingsSection::Playback],
        GuiSettingsContent::Playback {
            rows: Vec::new(),
            output_priority: OutputPriorityCard {
                ranked: vec![card_row(FIIO)],
                not_ranked: vec![card_row(HEADSET)],
            },
        },
    )
}

/// Put the content cursor on the card row of `device`: the row Up and Down walk
/// to, named by the device's identity and never by its position.
fn cursor_on_card_row(state: &SettingsState, carried: &GuiSettingsFrame, device: &OutputDeviceId) {
    let ui = state.ui.peek().clone();
    let id = entry_id::output_priority_row(device);
    let index = current_settings_entries(&carried.content, &ui)
        .iter()
        .position(|entry| entry_id_string(entry) == id)
        .expect("the card's row is a content entry");
    let mut signal = state.ui;
    signal.with_mut(|ui| {
        ui.pane = SettingsPane::Content;
        ui.content_cursor = index;
    });
}

/// The act one table case expects, in the row's own device terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    /// The row's device leaves the ranking.
    Remove,
    /// The row's device is ranked last.
    RankLast,
}

impl Act {
    /// The command the act sends for `device`.
    fn command(self, device: &OutputDeviceId) -> GuiSettingsCommand {
        match self {
            Self::Remove => GuiSettingsCommand::RemoveOutputDevice {
                device: device.clone(),
            },
            Self::RankLast => GuiSettingsCommand::RankOutputDevice {
                device: device.clone(),
                position: 1,
            },
        }
    }
}

/// Contract (`output-priority` design D8, the spec's *Removing a device by key*
/// and *The card ranks, reorders, and removes devices by pointer and key*):
/// Alt+J on the last ranked row removes it from the ranking, Enter on a
/// not-ranked row ranks it last, and Enter on a ranked row removes it. Every act
/// names the row's device.
#[rstest]
#[case::alt_j_on_the_last_ranked_row("j", true, FIIO, Act::Remove)]
#[case::enter_on_a_not_ranked_row("Enter", false, HEADSET, Act::RankLast)]
#[case::enter_on_a_ranked_row("Enter", false, FIIO, Act::Remove)]
fn the_cards_keys_rank_and_remove_the_row_they_rest_on(
    #[case] pressed: &'static str,
    #[case] alt: bool,
    #[case] addressed: &'static str,
    #[case] expected: Act,
) {
    let carried = card_settings();
    let device = OutputDeviceId::Sink(addressed.to_owned());
    let sent = expected.command(&device);
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        cursor_on_card_row(state, &carried, &device);
        let mut key = dom(pressed);
        key.modifiers.alt_key = alt;
        press_key(state, facts, pressed, &key, &carried);
    });
    assert_eq!(facts, vec![format!("{pressed}=Handled")]);
    assert_eq!(settings_commands(&rx), vec![sent]);
}

/// The Playback frame the act of the FIIO row brings: the DAC leaves the ranking,
/// and its row sits after the headset's, one place below where it rested.
fn card_after_the_remove() -> GuiSettingsFrame {
    frame(
        GuiSettingsSection::Playback,
        &[GuiSettingsSection::Playback],
        GuiSettingsContent::Playback {
            rows: Vec::new(),
            output_priority: OutputPriorityCard {
                ranked: Vec::new(),
                not_ranked: vec![card_row(HEADSET), card_row(FIIO)],
            },
        },
    )
}

/// Contract (`output-priority` design D8): the content cursor lands on the card
/// row an act moved in the frame that shows the move, and a frame that arrives
/// first and still paints the ranking the act was sent over leaves the follow
/// waiting (review of PR 1097).
#[test]
fn the_cursor_follows_its_row_on_the_frame_that_shows_the_act() {
    let sent = card_settings();
    let before = card_settings();
    let moved = card_after_the_remove();
    let device = OutputDeviceId::Sink(FIIO.to_owned());
    let (facts, _rx) = run(move |state: &SettingsState, facts: &Facts| {
        state.sync_settings_frame(Some(&sent));
        cursor_on_card_row(state, &sent, &device);
        let mut key = dom("j");
        key.modifiers.alt_key = true;
        press_key(state, facts, "j", &key, &sent);

        state.sync_settings_frame(Some(&before));
        facts.lock().expect("facts").push(format!(
            "waiting={}",
            state.ui.peek().pending_cursor.is_some()
        ));

        state.sync_settings_frame(Some(&moved));
        facts.lock().expect("facts").push(format!(
            "cursor={} pending={}",
            state.ui.peek().content_cursor,
            state.ui.peek().pending_cursor.is_some()
        ));
    });
    assert_eq!(
        facts,
        vec!["j=Handled", "waiting=true", "cursor=1 pending=false"]
    );
}

/// Contract (`output-priority` design D8): a card act waits for its frame, so a
/// repeat press sends nothing instead of naming the same position twice (review
/// of PR 1097).
#[test]
fn a_repeat_press_while_the_first_act_is_pending_sends_nothing() {
    let carried = card_settings();
    let device = OutputDeviceId::Sink(FIIO.to_owned());
    let act = GuiSettingsCommand::RemoveOutputDevice {
        device: device.clone(),
    };
    let (facts, rx) = run(move |state: &SettingsState, facts: &Facts| {
        cursor_on_card_row(state, &carried, &device);
        let mut key = dom("j");
        key.modifiers.alt_key = true;
        press_key(state, facts, "first", &key, &carried);
        press_key(state, facts, "second", &key, &carried);
    });
    assert_eq!(facts, vec!["first=Handled", "second=Handled"]);
    assert_eq!(settings_commands(&rx), vec![act]);
}
