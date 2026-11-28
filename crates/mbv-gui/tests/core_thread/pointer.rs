//! The pointer half of the core-thread contract (design D8): a pointer act
//! names the semantic target the window painted and the gesture that landed
//! on it, the core routes it to the surface that owns the target, and the leaf
//! emits the same semantic `Msg`s the TUI component's pointer path emits. A
//! press no control claimed arrives as the window's outside press.

use mbv_client_core::{
    ClientTickHost, stub_app_with_cast_target, stub_app_with_prefix_and_toast,
    stub_app_with_track_choices, transport_client_capabilities,
};
use mbv_config::TestStateDirGuard;
use mbv_gui::bridge::frame::chrome::GuiStatusBar;
use mbv_gui::bridge::frame::overlay::{GuiOverlayFrame, GuiTrackChipKind};
use mbv_gui::bridge::frame::queue::GuiQueueRow;
use mbv_gui::bridge::intent::GuiPointerGesture;
use mbv_gui::bridge::layout::{
    LayoutReport, LayoutSize, ListId, ListRows, QueuePlaybackTargetId, QueueTargetId, RegionTarget,
};
use mbv_gui::core_thread::CoreInput;
use mbv_ui_msg::{Key, KeyEvent, KeyModifiers};

use crate::{
    TestCore, measured_layout, outside_press, pointer_act, press_act, queue_key, test_core,
    test_core_with, wheel_act,
};

/// Send one input, run one core step, and take the frame it emitted: the
/// core's one-input-one-frame contract, stated once for the tests that send a
/// short sequence.
fn step_input(test: &mut TestCore, input: CoreInput) {
    test.tx.send(input).unwrap();
    assert!(test.core.step());
    test.held();
}

/// A report that carries a new container size re-binds the capacity (task row
/// 6.3, design D10): the window's container resize painted a new layout, so
/// the report's whole rows replace the Queue viewport's height and the frame
/// carries the rows the new height fits.
#[test]
fn a_reported_container_size_rebinds_the_capacity() {
    let mut test = test_core(20);
    test.tx.send(measured_layout(14)).unwrap();
    assert!(test.core.step());
    assert_eq!(test.held().queue().rows.len(), 14);

    // The container resize painted a shorter list: the next report carries
    // the new layout.
    test.tx
        .send(CoreInput::Layout(LayoutReport {
            lists: vec![ListRows {
                list: ListId::Queue,
                whole_rows: 3,
            }],
            container_size: LayoutSize {
                width: 300.0,
                height: 200.0,
            },
        }))
        .unwrap();
    assert!(test.core.step());
    assert_eq!(test.held().queue().rows.len(), 3);
}

/// A press on the play/pause target dispatches the playback request while the
/// Queue panel holds focus (task row 2.4, design D4): the act routes to the
/// surface that owns the target, not to the focused one.
#[test]
fn a_press_on_the_play_pause_target_dispatches_the_playback_request() {
    let mut test = test_core(3);
    test.tx.send(measured_layout(3)).unwrap();
    assert!(test.core.step());
    test.held();

    test.tx
        .send(press_act(RegionTarget::QueuePlayback(
            QueuePlaybackTargetId::PlayPause,
        )))
        .unwrap();
    assert!(test.core.step());
    let frame = test.held();
    let toast = frame
        .newest_toast()
        .cloned()
        .expect("the toggle flashed a toast");
    assert_eq!(toast.text, "Pause requested");
}

/// The wheel over a queue row moves the viewport by the uniform wheel step and
/// leaves the selection alone (spec `gui-client`: the wheel moves over the
/// Queue panel by the uniform wheel step).
#[test]
fn the_wheel_over_a_row_moves_the_viewport_by_the_wheel_step() {
    let mut test = test_core(20);
    test.tx.send(measured_layout(14)).unwrap();
    assert!(test.core.step());
    test.held();

    step_input(
        &mut test,
        wheel_act(RegionTarget::Queue(QueueTargetId::Slot(2)), -1.0),
    );
    let frame = test.held();
    let GuiQueueRow::Item { slot, .. } = &frame.queue().rows[0] else {
        panic!("the first viewport row is an item row");
    };
    // One wheel notch is the uniform three-row step: the viewport's first
    // row moves from slot 1 to slot 4.
    assert_eq!(*slot, 4);
    assert_eq!(frame.queue().cursor, Some(1));
}

/// A press that lands on no painted control cancels an armed prefix: the
/// window reports it as its outside press, which runs the same silent disarm
/// every pointer event applies in the TUI (regression for the 9104ddaa5
/// review: the resolution drop ran before the disarm, so an untargeted press
/// left the prefix armed).
#[test]
fn an_untargeted_pointer_press_cancels_an_armed_prefix() {
    let mut test = test_core_with(stub_app_with_prefix_and_toast("prefix armed"));
    test.tx.send(outside_press()).unwrap();
    assert!(test.core.step());
    let frame = test.held();
    assert!(!frame.status().prefix_armed);
    // The toast rides the `Toasts` section now (task row 2.1 of
    // `gui-floating-toasts`), so the Status bar carries the armed prefix
    // alone.
    assert_eq!(
        *frame.status(),
        GuiStatusBar {
            prefix_armed: false
        }
    );
    assert_eq!(
        frame
            .toasts()
            .0
            .iter()
            .map(|toast| toast.text.as_str())
            .collect::<Vec<_>>(),
        vec!["prefix armed"],
    );
}

/// The header's playback-target press opens the chooser, and a chooser row's
/// press selects that output (add-tauri-gui-client row 6.4): the press
/// resolves the choice's index against the live target list and the selection
/// reaches the Owner as the `SelectPlaybackOutput` the TUI's F3 selection
/// sends.
#[test]
fn the_target_press_opens_the_chooser_and_a_choice_selects_it() {
    let (app, cmd_rx) = stub_app_with_cast_target();
    let mut test = test_core_with(app);
    test.tx.send(measured_layout(3)).unwrap();
    assert!(test.core.step());
    test.held();

    step_input(
        &mut test,
        press_act(RegionTarget::QueuePlayback(
            QueuePlaybackTargetId::PlaybackTarget,
        )),
    );
    let frame = test.held();
    let Some(GuiOverlayFrame::TargetChooser {
        cursor, choices, ..
    }) = &frame.overlay()
    else {
        panic!("the target press opened the chooser: {:?}", frame.overlay());
    };
    assert_eq!(*cursor, 0);
    assert_eq!(choices.len(), 2, "the local row leads the remote target");
    assert_eq!(choices[1].label, "Living Room");

    // Nothing is active on the Owner by the press (#1031: the stub's unset
    // endpoint is the local Owner), so the selection skips the hand-off question.
    test.core
        .app_mut()
        .edit_player_status_for_test(|status| status.active = false);
    step_input(
        &mut test,
        press_act(RegionTarget::QueuePlayback(
            QueuePlaybackTargetId::TargetChoice(1),
        )),
    );
    let frame = test.held();
    assert!(
        frame.overlay().is_none(),
        "the selection closed the chooser"
    );
    let selections: Vec<_> = cmd_rx
        .try_iter()
        .filter(|cmd| matches!(cmd, mbv_ctrl::CtrlCmd::SelectPlaybackOutput(_)))
        .collect();
    assert_eq!(selections.len(), 1);
    assert!(matches!(
        selections[0],
        mbv_ctrl::CtrlCmd::SelectPlaybackOutput(mbv_ctrl::OutputSelection::Cast {
            ref receiver_id,
            ..
        }) if receiver_id == "receiver-1"
    ));
}

/// The back and forward controls press the same command the `seek_back_10`
/// and `seek_forward_30` chords send (the `gui-client` spec's "back 10 s,
/// forward 30 s": the buttons and the chords do the same work).
#[test]
fn the_seek_back_and_forward_presses_send_the_chords_seeks() {
    let (mut app, cmd_rx) = stub_app_with_cast_target();
    app.set_client_capabilities_for_test(transport_client_capabilities());
    let mut test = test_core_with(app);
    test.tx.send(measured_layout(3)).unwrap();
    assert!(test.core.step());
    test.held();

    // One step per input: the seek-back press, the seek-forward press, and
    // the two chords each land their own command.
    step_input(
        &mut test,
        press_act(RegionTarget::QueuePlayback(QueuePlaybackTargetId::SeekBack)),
    );
    step_input(
        &mut test,
        press_act(RegionTarget::QueuePlayback(
            QueuePlaybackTargetId::SeekForward,
        )),
    );
    step_input(
        &mut test,
        queue_key(KeyEvent::new(Key::Char('['), KeyModifiers::NONE)),
    );
    step_input(
        &mut test,
        queue_key(KeyEvent::new(Key::Char(']'), KeyModifiers::NONE)),
    );

    let seeks: Vec<f64> = cmd_rx
        .try_iter()
        .filter_map(|cmd| match cmd {
            mbv_ctrl::CtrlCmd::PlayerCmd(mbv_ctrl::WireCommand::Seek(secs)) => Some(secs),
            _ => None,
        })
        .collect();
    assert_eq!(seeks, vec![-10.0, 30.0, -10.0, 30.0]);
}

/// A press on the seekbar seeks to the pressed position (the `gui-client`
/// spec's "a press on the bar SHALL seek"): the act carries the fraction the
/// window's scrubber derived from the painted bar, here the midpoint of the
/// ten-minute stub.
#[test]
fn a_seekbar_press_seeks_to_the_carried_fraction() {
    let (app, cmd_rx) = stub_app_with_cast_target();
    let mut test = test_core_with(app);
    test.tx.send(measured_layout(3)).unwrap();
    assert!(test.core.step());
    test.held();

    step_input(
        &mut test,
        pointer_act(
            RegionTarget::QueuePlayback(QueuePlaybackTargetId::Seekbar),
            GuiPointerGesture::Seek(0.5),
        ),
    );

    let seeks: Vec<f64> = cmd_rx
        .try_iter()
        .filter_map(|cmd| match cmd {
            mbv_ctrl::CtrlCmd::PlayerCmd(mbv_ctrl::WireCommand::SeekAbsolute(secs)) => Some(secs),
            _ => None,
        })
        .collect();
    assert_eq!(seeks, vec![300.0]);
}

/// A chip press opens its track popover (the `gui-client` spec's "the audio
/// and subtitle chips SHALL each open a popover"), and the same press on the
/// open popover's chip closes it, as the playback-target press toggles the
/// chooser (add-tauri-gui-client row 6.4).
#[test]
fn a_chip_press_opens_its_popover_and_the_same_press_closes() {
    let (app, _cmd_rx) = stub_app_with_track_choices();
    let mut test = test_core_with(app);
    test.tx.send(measured_layout(3)).unwrap();
    assert!(test.core.step());
    test.held();

    let chip = RegionTarget::QueuePlayback(QueuePlaybackTargetId::AudioChip);
    step_input(&mut test, press_act(chip));
    let frame = test.held();
    let Some(GuiOverlayFrame::TrackPopover {
        chip: painted,
        choices,
        ..
    }) = &frame.overlay()
    else {
        panic!("the chip press opened its popover: {:?}", frame.overlay());
    };
    assert_eq!(*painted, GuiTrackChipKind::Audio);
    assert_eq!(
        choices
            .iter()
            .map(|choice| (choice.id, choice.chosen))
            .collect::<Vec<_>>(),
        vec![(1, true)]
    );

    step_input(&mut test, press_act(chip));
    let frame = test.held();
    assert!(
        frame.overlay().is_none(),
        "the same press closed the popover"
    );
}

/// A track popover row's press selects that choice through the popover's
/// Enter execution (add-tauri-gui-client row 6.4, the `gui-client` spec's "the
/// chosen track SHALL be sent to the Owner process"): the subtitle popover's
/// track row sends the `SetSub` the keyboard's Enter sends, and the selection
/// closes the popover.
#[test]
fn a_popover_row_press_sends_the_track_switch() {
    // The subtitle choice persists the picked track, so the state dir is
    // the isolated one.
    let _state_dir = TestStateDirGuard::new();
    let (app, cmd_rx) = stub_app_with_track_choices();
    let mut test = test_core_with(app);
    test.tx.send(measured_layout(3)).unwrap();
    assert!(test.core.step());
    test.held();

    step_input(
        &mut test,
        press_act(RegionTarget::QueuePlayback(
            QueuePlaybackTargetId::SubtitleChip,
        )),
    );
    let frame = test.held();
    let Some(GuiOverlayFrame::TrackPopover { chip, choices, .. }) = &frame.overlay() else {
        panic!(
            "the chip press opened the subtitle popover: {:?}",
            frame.overlay()
        );
    };
    assert_eq!(*chip, GuiTrackChipKind::Subtitles);
    assert_eq!(choices.len(), 2, "Off and the one subtitle track");

    step_input(
        &mut test,
        press_act(RegionTarget::QueuePlayback(
            QueuePlaybackTargetId::TrackPopoverChoice(1),
        )),
    );
    let frame = test.held();
    assert!(
        frame.overlay().is_none(),
        "the selection closed the popover"
    );
    let switches: Vec<i64> = cmd_rx
        .try_iter()
        .filter_map(|cmd| match cmd {
            mbv_ctrl::CtrlCmd::PlayerCmd(mbv_ctrl::WireCommand::SetSub(id)) => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(switches, vec![2]);
}

/// The chooser's Refresh row press starts the playback-target discovery and
/// keeps the chooser open: the row maps to the F3 sidebar's refresh request,
/// and the target it names belongs to the open overlay, so the press is never
/// an outside press that would close it.
#[test]
fn the_refresh_row_press_starts_the_discovery_and_keeps_the_chooser_open() {
    let (app, _cmd_rx) = stub_app_with_cast_target();
    let mut test = test_core_with(app);
    test.tx.send(measured_layout(3)).unwrap();
    assert!(test.core.step());
    test.held();

    step_input(
        &mut test,
        press_act(RegionTarget::QueuePlayback(
            QueuePlaybackTargetId::PlaybackTarget,
        )),
    );

    step_input(
        &mut test,
        press_act(RegionTarget::QueuePlayback(
            QueuePlaybackTargetId::RefreshTargets,
        )),
    );
    let frame = test.held();
    assert!(
        matches!(frame.overlay(), Some(GuiOverlayFrame::TargetChooser { .. })),
        "the refresh press keeps the chooser open"
    );
    // The open and the refresh each asked for a discovery; the stub holds no
    // Emby client, so the request waits for the tick that has one.
    assert!(
        test.core.playback_target_refresh_requested_for_test(),
        "the open and the refresh ask for a discovery"
    );
}
