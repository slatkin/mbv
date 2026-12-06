//! The Speaker dropdown's GUI routing (design D8 of `local-audio-output`,
//! spec "Every Speaker control action has key and pointer paths"): the open
//! toggle, the initial cursor, the row keys, the volume step, the mute key,
//! the device choice by stable `node.name`, and the cursor's use-time clamp
//! against the live sink list.

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use mbv_audio_output::{AudioOutputCommand, AudioOutputSnapshot, OutputDevice};
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::stub_app_for_gui_client;
use mbv_ctrl::{CtrlCmd, WireCommand};
use mbv_ui_msg::{Key, KeyEvent, KeyModifiers, Msg, PlaybackRequest};
use rstest::rstest;

use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiOverlay;

const FIIO: &str = "alsa_output.usb-fiio";
const BUILT_IN: &str = "alsa_output.pci-built-in";

/// One routed key, delivered through the GUI entry.
fn gui_key(core: &mut GuiCore, key: Key) {
    core.route_gui_input(KeyEvent::new(key, KeyModifiers::NONE), None);
}

/// A GUI core whose recording output worker receives what its device acts
/// send, over an isolated state directory: the volume intent saves its
/// preference, and no test reaches the user's own files.
fn speaker_core(
    chosen: Option<&str>,
) -> (
    GuiCore,
    Receiver<CtrlCmd>,
    Arc<Mutex<Vec<AudioOutputCommand>>>,
    TestStateDirGuard,
) {
    let guard = TestStateDirGuard::new();
    let (app, cmd_rx, _events) = stub_app_for_gui_client(1);
    let mut core = GuiCore::new(app);
    core.app_mut()
        .seed_audio_output_snapshot_for_test(snapshot(chosen));
    let commands = core.app_mut().install_audio_output_worker_for_test();
    (core, cmd_rx, commands, guard)
}

/// This machine's two sinks, with the built-in one the system default: the
/// List the dropdown paints beside its volume and mute rows.
fn snapshot(chosen: Option<&str>) -> AudioOutputSnapshot {
    AudioOutputSnapshot {
        sinks: vec![
            OutputDevice {
                name: FIIO.to_string(),
                description: "FiiO K7".to_string(),
            },
            OutputDevice {
                name: BUILT_IN.to_string(),
                description: "Built-in Audio".to_string(),
            },
        ],
        default_sink: Some(BUILT_IN.to_string()),
        chosen: chosen.map(str::to_string),
    }
}

/// The open dropdown's cursor.
fn cursor(core: &GuiCore) -> usize {
    match &core.gui.overlay {
        Some(GuiOverlay::SpeakerDropdown(dropdown)) => dropdown.cursor,
        other => panic!("the Speaker dropdown is not open: {other:?}"),
    }
}

/// The volumes the shown Player owner received, in arrival order.
fn volumes(cmd_rx: &Receiver<CtrlCmd>) -> Vec<i64> {
    cmd_rx
        .try_iter()
        .filter_map(|cmd| match cmd {
            CtrlCmd::PlayerCmd(WireCommand::SetVolume(volume)) => Some(volume),
            _ => None,
        })
        .collect()
}

/// The mute states the shown Player owner received, in arrival order.
fn mutes(cmd_rx: &Receiver<CtrlCmd>) -> Vec<bool> {
    cmd_rx
        .try_iter()
        .filter_map(|cmd| match cmd {
            CtrlCmd::PlayerCmd(WireCommand::SetMute(muted)) => Some(muted),
            _ => None,
        })
        .collect()
}

/// The device choices the output worker received, in arrival order.
fn choices(commands: &Arc<Mutex<Vec<AudioOutputCommand>>>) -> Vec<Option<String>> {
    commands
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter_map(|command| match command {
            AudioOutputCommand::Choose { sink_name } => Some(sink_name.clone()),
            AudioOutputCommand::SetSnapclientMatch(_) => None,
        })
        .collect()
}

// Spec "The Queue header carries the Speaker control": a press opens the
// dropdown, and a second press closes it.
#[test]
fn the_icon_press_toggles_the_dropdown() {
    let (mut core, _cmd_rx, _commands, _guard) = speaker_core(None);

    core.toggle_gui_speaker_dropdown();
    assert!(matches!(
        core.gui.overlay,
        Some(GuiOverlay::SpeakerDropdown(_))
    ));

    core.toggle_gui_speaker_dropdown();
    assert!(core.gui.overlay.is_none());
}

// Spec "The dropdown lists the output devices of this machine": the cursor
// opens on the checked row — the chosen sink's, or "System default" while mbv
// has made no choice.
#[rstest]
#[case(None, 2)]
#[case(Some(FIIO), 3)]
fn the_cursor_opens_on_the_checked_device_row(
    #[case] chosen: Option<&str>,
    #[case] expected: usize,
) {
    let (mut core, _cmd_rx, _commands, _guard) = speaker_core(chosen);

    core.toggle_gui_speaker_dropdown();

    assert_eq!(cursor(&core), expected);
}

// The row keys move through the focusable logical rows in paint order, and
// they wrap at both ends.
#[test]
fn up_and_down_wrap_over_the_focusable_rows() {
    let (mut core, _cmd_rx, _commands, _guard) = speaker_core(Some(FIIO));
    core.toggle_gui_speaker_dropdown();

    gui_key(&mut core, Key::Down);
    assert_eq!(cursor(&core), 4, "the last sink row");
    gui_key(&mut core, Key::Down);
    assert_eq!(cursor(&core), 0, "wrapped to the volume row");
    gui_key(&mut core, Key::Up);
    assert_eq!(cursor(&core), 4, "wrapped back to the last row");
}

// Spec "The device part is disabled when the audio is not local": the device
// rows take no cursor while a Cast receiver plays, so the cursor wraps over
// the volume and mute rows only.
#[test]
fn the_device_rows_take_no_cursor_while_the_audio_is_remote() {
    let (mut core, _cmd_rx, _commands, _guard) = speaker_core(Some(FIIO));
    core.app_mut()
        .seed_playback_output_for_test(Some(mbv_ctrl::OutputState::Cast {
            receiver_id: "receiver-1".to_string(),
            name: "Living Room".to_string(),
            connection: mbv_ctrl::OutputConnection::Connected,
        }));
    core.toggle_gui_speaker_dropdown();

    assert_eq!(cursor(&core), 0, "the volume row, not a device row");
    gui_key(&mut core, Key::Down);
    assert_eq!(cursor(&core), 1, "the mute row");
    gui_key(&mut core, Key::Down);
    assert_eq!(
        cursor(&core),
        0,
        "two rows wrap, so no device row is reachable"
    );
}

// Spec "Every Speaker control action has key and pointer paths": Left and
// Right step the volume by exactly 5 percentage points through the absolute
// intent, which clamps to the shown owner's maximum. Each step reads the
// owner's reported volume, so the second one starts from what the first
// asked for (the stub applies no command to its own status).
#[test]
fn left_and_right_step_the_volume_by_five() {
    let (mut core, cmd_rx, _commands, _guard) = speaker_core(None);
    core.app_mut().seed_played_volume_for_test(40);
    core.toggle_gui_speaker_dropdown();

    gui_key(&mut core, Key::Right);
    core.app_mut().seed_played_volume_for_test(45);
    gui_key(&mut core, Key::Left);

    assert_eq!(volumes(&cmd_rx), vec![45, 40]);
}

// Spec "The dropdown controls the player volume and mute": Left and
// Right step the level while the owner is muted too, as the volume keys do.
// The mute is its own row, so the steps start from the reported volume and
// not from the 0 a muted owner would otherwise paint (review finding, PR
// 1097: the row read 0, so a step changed nothing the user could see).
#[test]
fn left_and_right_step_the_level_while_the_owner_is_muted() {
    let (mut core, cmd_rx, _commands, _guard) = speaker_core(None);
    core.app_mut().seed_played_volume_for_test(40);
    core.app_mut().seed_played_mute_for_test(true);
    core.toggle_gui_speaker_dropdown();

    gui_key(&mut core, Key::Right);

    assert_eq!(volumes(&cmd_rx), vec![45]);
}

// The dropdown's own `m` rule, the path a rebound mute key falls through to:
// the default binding resolves as a router command first, so this calls the
// overlay's key entry itself.
#[test]
fn m_toggles_the_mute_through_the_dropdown_path() {
    let (mut core, cmd_rx, _commands, _guard) = speaker_core(None);
    core.toggle_gui_speaker_dropdown();

    core.apply_gui_overlay_key(KeyEvent::new(Key::Char('m'), KeyModifiers::NONE));

    assert_eq!(mutes(&cmd_rx), vec![true]);
    assert!(matches!(
        core.gui.overlay,
        Some(GuiOverlay::SpeakerDropdown(_))
    ));
}

// The routing snapshot reports the dropdown as its own overlay situation
// (`local-audio-output` design D8), so the default mute binding resolves as a
// router command while it is open instead of being blocked as a generic
// overlay's chord.
#[test]
fn the_routed_mute_key_reaches_the_owner_while_the_dropdown_is_open() {
    let (mut core, cmd_rx, _commands, _guard) = speaker_core(None);
    core.toggle_gui_speaker_dropdown();

    gui_key(&mut core, Key::Char('m'));

    assert_eq!(mutes(&cmd_rx), vec![true]);
}

// Spec "Choosing a device by key": Enter on a device row chooses that sink by
// its stable `node.name` and closes the dropdown.
#[test]
fn enter_chooses_the_device_and_closes() {
    let (mut core, _cmd_rx, commands, _guard) = speaker_core(Some(FIIO));
    core.toggle_gui_speaker_dropdown();

    gui_key(&mut core, Key::Enter);

    assert_eq!(choices(&commands), vec![Some(FIIO.to_string())]);
    assert!(core.gui.overlay.is_none());
}

// Spec "Every Speaker control action has key and pointer paths" binds Enter
// to the device row under the cursor: on the volume and mute rows it does
// nothing, and the dropdown stays open.
#[test]
fn enter_on_the_volume_and_mute_rows_does_nothing() {
    let (mut core, _cmd_rx, commands, _guard) = speaker_core(None);
    core.app_mut()
        .seed_playback_output_for_test(Some(mbv_ctrl::OutputState::Cast {
            receiver_id: "receiver-1".to_string(),
            name: "Living Room".to_string(),
            connection: mbv_ctrl::OutputConnection::Connected,
        }));
    core.toggle_gui_speaker_dropdown();

    gui_key(&mut core, Key::Enter);
    gui_key(&mut core, Key::Down);
    gui_key(&mut core, Key::Enter);

    assert_eq!(choices(&commands), Vec::new());
    assert!(matches!(
        core.gui.overlay,
        Some(GuiOverlay::SpeakerDropdown(_))
    ));
}

// Spec "The device part is disabled when the audio is not local", review defect
// of 2026-12-06: a cursor left on a device row stays there when the audio
// leaves this machine. Enter over it then moves nothing and the dropdown stays
// open, as a press on that row does, instead of closing on a choice no gate
// applies.
#[test]
fn enter_over_a_stranded_device_row_does_nothing() {
    let (mut core, _cmd_rx, commands, _guard) = speaker_core(Some(FIIO));
    core.toggle_gui_speaker_dropdown();
    core.app_mut()
        .seed_playback_output_for_test(Some(mbv_ctrl::OutputState::Cast {
            receiver_id: "receiver-1".to_string(),
            name: "Living Room".to_string(),
            connection: mbv_ctrl::OutputConnection::Connected,
        }));

    assert_eq!(
        cursor(&core),
        3,
        "the cursor stays on the chosen sink's row"
    );
    gui_key(&mut core, Key::Enter);

    assert_eq!(choices(&commands), Vec::new());
    assert!(
        matches!(core.gui.overlay, Some(GuiOverlay::SpeakerDropdown(_))),
        "the dropdown stays open"
    );
}

// Esc closes the dropdown, as it closes the playback-target chooser.
#[test]
fn esc_closes_the_dropdown() {
    let (mut core, _cmd_rx, _commands, _guard) = speaker_core(None);
    core.toggle_gui_speaker_dropdown();

    gui_key(&mut core, Key::Esc);

    assert!(core.gui.overlay.is_none());
}

// A chosen sink that leaves the live list clamps the cursor at use time: Enter
// then chooses the row it clamped to, never the device that disappeared.
#[test]
fn the_cursor_clamps_when_the_sink_list_shrinks() {
    let (mut core, _cmd_rx, commands, _guard) = speaker_core(Some(FIIO));
    core.toggle_gui_speaker_dropdown();
    core.app_mut()
        .seed_audio_output_snapshot_for_test(AudioOutputSnapshot {
            sinks: Vec::new(),
            default_sink: None,
            chosen: None,
        });

    gui_key(&mut core, Key::Enter);

    assert_eq!(choices(&commands), vec![None]);
}

/// One window act, delivered through the GUI's message dispatch, as a painted
/// control's request reaches it.
fn gui_act(core: &mut GuiCore, request: PlaybackRequest) {
    core.handle_gui_surface_msg(Msg::Playback(request));
}

// Design D8 of `local-audio-output`: the icon's act opens the dropdown, and a
// second act closes it, exactly as the control's own toggle does.
#[test]
fn the_toggle_act_opens_and_closes_the_dropdown() {
    let (mut core, _cmd_rx, _commands, _guard) = speaker_core(None);

    gui_act(&mut core, PlaybackRequest::ToggleSpeakerDropdown);
    assert!(matches!(
        core.gui.overlay,
        Some(GuiOverlay::SpeakerDropdown(_))
    ));

    gui_act(&mut core, PlaybackRequest::ToggleSpeakerDropdown);
    assert!(core.gui.overlay.is_none());
}

// Spec "The dropdown controls the player volume and mute": the window's
// absolute volume act sends the shown Player owner the volume its row named,
// through the same `SetVolume` the volume keys send.
#[test]
fn the_volume_act_sends_the_absolute_volume() {
    let (mut core, cmd_rx, _commands, _guard) = speaker_core(None);
    core.toggle_gui_speaker_dropdown();

    gui_act(&mut core, PlaybackRequest::SetPlayerVolume(70));

    assert_eq!(volumes(&cmd_rx), vec![70]);
}

// Spec "Choosing a device moves mbv's audio streams": a device row's act sends
// the sink the row painted, by its stable `node.name`, and closes the dropdown
// as Enter does.
#[test]
fn the_device_act_chooses_the_named_sink_and_closes() {
    let (mut core, _cmd_rx, commands, _guard) = speaker_core(Some(FIIO));
    core.toggle_gui_speaker_dropdown();

    gui_act(
        &mut core,
        PlaybackRequest::ChooseAudioOutput(Some(FIIO.to_string())),
    );

    assert_eq!(choices(&commands), vec![Some(FIIO.to_string())]);
    assert!(core.gui.overlay.is_none());
}

// Spec "The device part is disabled when the audio is not local": a device act
// while a Cast receiver plays moves nothing, so a stale row cannot reach the
// worker of a session that is not playing here.
#[test]
fn the_device_act_sends_nothing_while_the_audio_is_remote() {
    let (mut core, _cmd_rx, commands, _guard) = speaker_core(Some(FIIO));
    core.app_mut()
        .seed_playback_output_for_test(Some(mbv_ctrl::OutputState::Cast {
            receiver_id: "receiver-1".to_string(),
            name: "Living Room".to_string(),
            connection: mbv_ctrl::OutputConnection::Connected,
        }));
    core.toggle_gui_speaker_dropdown();

    gui_act(
        &mut core,
        PlaybackRequest::ChooseAudioOutput(Some(FIIO.to_string())),
    );

    assert_eq!(choices(&commands), Vec::new());
}
