//! The canvas queue's row contracts (add-tauri-gui-client row 6.5, design
//! D8): a press on the header's filter control runs the `/` chord's text
//! entry, the QUEUE list's `Menu` act opens the row menu over that row, and a
//! menu entry's press executes through the Client core. The header's
//! video-in-window toggle's press runs the Client core's own toggle (design D5
//! of `toggle-video-in-window`).

use std::sync::mpsc::Receiver;

use mbv_client_core::{
    App, make_local_daemon_app_stub_with_cmd_rx_and_compat, stub_app_for_gui_client,
    stub_app_with_queue_and_cmd_rx, transport_client_capabilities,
};
use mbv_ctrl::player::PlayerEvent;
use mbv_ctrl::{CTRL_CAP_WINDOW_VIDEO_HANDOFF, CTRL_CAP_WINDOW_VIDEO_ROUTE};
use mbv_gui::bridge::frame::overlay::GuiOverlayFrame;
use mbv_gui::bridge::layout::{QueueTargetId, RegionTarget};
use mbv_queue::NamedQueueId;
use mbv_ui_msg::{Key, KeyEvent, KeyModifiers};

use crate::{measured_layout, menu_act, press_act, queue_key, test_core, test_core_with};

/// An `App` attached to a local Owner that advertises the window video route
/// and its live handoff, with the window reporting that it can host video: the
/// state the header's video-in-window control paints in.
fn video_route_app() -> (App, Receiver<mbv_ctrl::CtrlCmd>) {
    let mut compatibility = mbv_ctrl::CtrlCompatibility::current();
    compatibility.set(CTRL_CAP_WINDOW_VIDEO_ROUTE, true);
    compatibility.set(CTRL_CAP_WINDOW_VIDEO_HANDOFF, true);
    let (mut app, cmd_rx) =
        make_local_daemon_app_stub_with_cmd_rx_and_compat(Vec::new(), compatibility);
    app.set_window_video_route_offer(true);
    // The construction synchronizes this Client's prefs to the Owner it
    // attaches to; the test sees only what its own press sends.
    while cmd_rx.try_recv().is_ok() {}
    (app, cmd_rx)
}

/// The slot moves the Owner received, as `(slot_id, to_index)`.
fn slot_moves(cmd_rx: &std::sync::mpsc::Receiver<mbv_ctrl::CtrlCmd>) -> Vec<(u64, usize)> {
    cmd_rx
        .try_iter()
        .filter_map(|cmd| match cmd {
            mbv_ctrl::CtrlCmd::UnifiedQueueMoveSlot {
                slot_id, to_index, ..
            } => Some((slot_id, to_index)),
            _ => None,
        })
        .collect()
}

/// A row-menu entry's press executes the painted entry through the Client
/// core: the menu the row's `Menu` act opened, Remove from queue, sends the
/// Owner the pressed row's slot removal (add-tauri-gui-client row 6.5's row
/// menu). The menu's entries and its anchor are the frame test's contract.
#[test]
fn a_row_menu_entry_press_removes_its_row() {
    let (app, cmd_rx) = stub_app_with_queue_and_cmd_rx(4);
    let mut test = test_core_with(app);
    test.tx.send(measured_layout(4)).unwrap();
    assert!(test.core.step());
    test.held();

    test.tx.send(menu_act(2)).unwrap();
    assert!(test.core.step());
    assert!(test.held().overlay().is_some());

    test.tx
        .send(press_act(RegionTarget::Queue(QueueTargetId::RowMenuEntry(
            3,
        ))))
        .unwrap();
    assert!(test.core.step());
    let frame = test.held();
    assert!(
        frame.overlay().is_none(),
        "the executed entry closed the menu"
    );
    let removed: Vec<u64> = cmd_rx
        .try_iter()
        .filter_map(|cmd| match cmd {
            mbv_ctrl::CtrlCmd::UnifiedQueueRemoveSlot { slot_id, .. } => Some(slot_id),
            _ => None,
        })
        .collect();
    assert_eq!(removed, vec![2]);
}

/// A press on the header's filter control runs the `/` chord's text entry
/// (add-tauri-gui-client row 6.5): the next frame reports the caret fact.
#[test]
fn a_filter_press_focuses_the_filter_text_entry() {
    let mut test = test_core(3);
    test.tx.send(measured_layout(3)).unwrap();
    assert!(test.core.step());
    test.held();

    test.tx
        .send(press_act(RegionTarget::Queue(QueueTargetId::Filter)))
        .unwrap();
    assert!(test.core.step());
    assert!(test.held().summary().filter_active);
}

/// A press on the header's video-in-window control runs the Client core's
/// toggle (design D5 of `toggle-video-in-window`): the flag flips, the local
/// Owner that advertises the handoff is told the route as one live switch, and
/// the next frame reports the new state.
#[test]
fn a_video_in_window_press_toggles_the_flag_and_states_the_route() {
    let (app, cmd_rx) = video_route_app();
    let mut test = test_core_with(app);
    test.tx.send(measured_layout(3)).unwrap();
    assert!(test.core.step());
    assert_eq!(test.held().summary().video_in_window, Some(false));

    test.tx
        .send(press_act(RegionTarget::Queue(
            QueueTargetId::ToggleVideoInWindow,
        )))
        .unwrap();
    assert!(test.core.step());

    assert_eq!(test.held().summary().video_in_window, Some(true));
    assert!(matches!(
        cmd_rx.try_recv(),
        Ok(mbv_ctrl::CtrlCmd::WindowVideoRouteSwitch { in_window: true })
    ));
}

/// The row menu's frame names the row it opened on (add-tauri-gui-client row
/// 6.5): the context-menu chord opens it over the cursor row, and a right
/// press opens it over the row whose target it named, so the window never
/// guesses the anchor.
#[test]
fn the_row_menu_frame_carries_the_row_it_opened_on() {
    let mut test = test_core(4);
    test.tx.send(measured_layout(4)).unwrap();
    assert!(test.core.step());
    test.held();

    // The context-menu chord opens the menu over the cursor row, slot 1.
    test.tx
        .send(queue_key(KeyEvent::new(Key::Char('.'), KeyModifiers::NONE)))
        .unwrap();
    assert!(test.core.step());
    let frame = test.held();
    let Some(GuiOverlayFrame::RowMenu { anchor_slot, .. }) = frame.overlay() else {
        panic!("the chord opened the row menu: {:?}", frame.overlay());
    };
    assert_eq!(*anchor_slot, 1);

    // Esc dismisses it; the third row's `Menu` act then opens it over that
    // row.
    test.tx
        .send(queue_key(KeyEvent::new(Key::Esc, KeyModifiers::NONE)))
        .unwrap();
    assert!(test.core.step());
    assert!(test.held().overlay().is_none());

    test.tx.send(menu_act(3)).unwrap();
    assert!(test.core.step());
    let frame = test.held();
    let Some(GuiOverlayFrame::RowMenu { anchor_slot, .. }) = frame.overlay() else {
        panic!(
            "the row's Menu act opened the row menu: {:?}",
            frame.overlay()
        );
    };
    assert_eq!(*anchor_slot, 3);
}

/// The GUI-only ``Alt+J``/``Alt+K`` row move addresses the row the window
/// paints selected, not the App's follow cursor (review of row 6.5, finding
/// P1-1): a keyboard move of the surface selection, then the chord, names
/// the moved selection's stable slot.
#[test]
fn a_row_move_chord_moves_the_keyboard_selected_row_review_u65_p1_1() {
    let (mut app, cmd_rx) = stub_app_with_queue_and_cmd_rx(3);
    app.set_client_capabilities_for_test(transport_client_capabilities());
    let mut test = test_core_with(app);
    test.tx.send(measured_layout(3)).unwrap();
    assert!(test.core.step());
    test.held();

    test.tx
        .send(queue_key(KeyEvent::new(Key::Down, KeyModifiers::NONE)))
        .unwrap();
    assert!(test.core.step());
    assert_eq!(
        test.held().queue().cursor,
        Some(2),
        "the key moved the painted cursor to the second slot"
    );

    test.tx
        .send(queue_key(KeyEvent::new(Key::Char('j'), KeyModifiers::ALT)))
        .unwrap();
    assert!(test.core.step());
    test.held();

    assert_eq!(
        slot_moves(&cmd_rx),
        vec![(2, 2)],
        "the move names the painted selection's slot"
    );
}

/// The Owner's answer presents the Queue chooser's name draft in its own tick
/// (review of `decouple-client-core` rows 6.1–6.5, finding P1): the new-queue
/// control's press asks the Owner for a queue, and the Owner's answer opens
/// the draft. The answer arrives as a wake, so that tick routes no key and no
/// pointer act, and only the tick's own hand-off step presents the draft
/// before the frame it sends. Without that step the hand-off waits for a later
/// key press, so a Client driven by the pointer alone never shows the draft.
#[test]
fn an_owner_answer_presents_its_chooser_in_its_own_tick() {
    let (app, cmd_rx, owner) = stub_app_for_gui_client(3);
    let mut test = test_core_with(app);
    assert!(test.core.step());
    test.tx.send(measured_layout(3)).unwrap();
    assert!(test.core.step());
    test.held();
    test.tx
        .send(press_act(RegionTarget::Queue(QueueTargetId::NewQueue)))
        .unwrap();
    assert!(test.core.step());
    let op = cmd_rx
        .try_iter()
        .find_map(|cmd| match cmd {
            mbv_ctrl::CtrlCmd::NamedQueueCreate { op } => Some(op),
            _ => None,
        })
        .expect("the control asks the local Owner for a new queue");

    owner
        .send(PlayerEvent::NamedQueue(mbv_ctrl::NamedQueueEvent::List {
            queues: [
                ("Default", NamedQueueId::from_raw(1), 3),
                ("Queue 2", NamedQueueId::from_raw(3), 0),
            ]
            .into_iter()
            .map(|(name, id, len)| mbv_ctrl::NamedQueueEntry {
                id,
                name: name.to_string(),
                len,
            })
            .collect(),
            current: NamedQueueId::from_raw(1),
        }))
        .unwrap();
    owner
        .send(PlayerEvent::QueueOpResult {
            op,
            outcome: mbv_ctrl::QueueOpOutcome::Applied(Box::new(named_queue_snapshot(
                NamedQueueId::from_raw(3),
            ))),
        })
        .unwrap();
    assert!(test.core.step());
    assert!(test.core.step());

    let overlay = test.held().overlay().cloned();
    assert!(
        matches!(overlay, Some(GuiOverlayFrame::QueueChooser { .. })),
        "the tick presents the draft: {overlay:?}"
    );
}

/// The Owner's snapshot of `queue` with no slots: the answer a create carries.
fn named_queue_snapshot(queue: NamedQueueId) -> mbv_ctrl::UnifiedQueueStateData {
    mbv_ctrl::UnifiedQueueStateData {
        queue: Some(queue),
        start_slot: None,
        status: mbv_ctrl::player::PlayerStatus::default(),
        active_slot: None,
        slots: Vec::new(),
        revision: 1,
        source: mbv_queue::QueueSource::Remote,
        lineage: mbv_queue::QueueLineage::default(),
        in_flight_transition: None,
        queued_latest_transition: None,
    }
}
