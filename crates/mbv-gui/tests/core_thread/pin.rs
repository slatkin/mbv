//! The pin command half of the core-thread contract (design D10 of
//! `add-gui-pin-window`): a refused pin reports the host's reason to the user.

use mbv_client_core::{stub_app_with_local_daemon_events, stub_app_with_queue_and_cmd_rx};
use mbv_gui::bridge::frame::chrome::GuiToastSeverity;
use mbv_gui::core_thread::{CoreInput, PinnedWindowRequest};
use mbv_gui::gui_core::GuiPinCommand;

use crate::{test_core, test_core_with};

/// The Owner's pinned-window toggle reaches the window once (design D12): the
/// active link's toggle fires the forwarding edge, and nothing fires again.
#[test]
fn an_owner_pin_toggle_forwards_once_to_the_window() {
    let (app, events) = stub_app_with_local_daemon_events(2);
    events
        .send(mbv_ctrl::player::PlayerEvent::TogglePinnedWindow)
        .unwrap();
    let mut test = test_core_with(app);
    assert!(test.core.step());
    test.pin_toggles
        .try_recv()
        .expect("the toggle reached the window");
    test.pin_toggles
        .try_recv()
        .expect_err("the toggle forwards once");
}

/// The Owner's pin request reaches the window with its value (design D13): the
/// active link's `SetPinnedWindow` forwards `Set(pinned)`, and nothing else.
#[test]
fn an_owner_set_pin_request_forwards_its_value_to_the_window() {
    let (app, events) = stub_app_with_local_daemon_events(2);
    events
        .send(mbv_ctrl::player::PlayerEvent::SetPinnedWindow { pinned: false })
        .unwrap();
    let mut test = test_core_with(app);
    assert!(test.core.step());
    assert_eq!(
        test.pin_toggles.try_recv(),
        Ok(PinnedWindowRequest::Set(false))
    );
}

/// A pinned fact reaches the local Owner as `ReportPinnedWindow` with the same
/// state (row 12.5 of `add-gui-pin-window`): the Owner records what the window
/// actually shows.
#[test]
fn a_pinned_fact_reports_the_pinned_state_to_the_local_owner() {
    let (app, cmd_rx) = stub_app_with_queue_and_cmd_rx(2);
    let mut test = test_core_with(app);
    test.tx
        .send(CoreInput::Pin(GuiPinCommand::Pinned(true)))
        .unwrap();
    assert!(test.core.step());
    assert!(cmd_rx.try_iter().any(|command| matches!(
        command,
        mbv_ctrl::CtrlCmd::ReportPinnedWindow { pinned: true, .. }
    )));
}

/// A refused pin flashes the host's reason as a warning toast (spec "A refused
/// pin leaves the window as it was"): the window keeps its state, and the user
/// reads why the pin did not take.
/// An accent step saved while pinned flashes a neutral toast that says the
/// accent applies on the next pin (design D9).
#[test]
fn an_accent_step_while_pinned_flashes_the_next_pin_toast() {
    let mut test = test_core(2);
    test.tx
        .send(CoreInput::Pin(GuiPinCommand::AccentDeferred))
        .unwrap();
    assert!(test.core.step());
    let toasts = test
        .held()
        .toasts()
        .0
        .iter()
        .map(|toast| (toast.text.clone(), toast.severity))
        .collect::<Vec<_>>();
    assert_eq!(
        toasts,
        vec![(
            "Accent changes apply on the next pin".to_owned(),
            GuiToastSeverity::Neutral
        )],
    );
}

#[test]
fn a_refused_pin_flashes_the_host_reason_as_a_warning_toast() {
    let mut test = test_core(2);
    test.tx
        .send(CoreInput::Pin(GuiPinCommand::Refused {
            reason: "the compositor refused the panel".to_owned(),
        }))
        .unwrap();
    assert!(test.core.step());
    let toasts = test
        .held()
        .toasts()
        .0
        .iter()
        .map(|toast| (toast.text.clone(), toast.severity))
        .collect::<Vec<_>>();
    assert_eq!(
        toasts,
        vec![(
            "the compositor refused the panel".to_owned(),
            GuiToastSeverity::Warning
        )],
    );
}
