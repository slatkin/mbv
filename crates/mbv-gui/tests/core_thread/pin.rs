//! The pin command half of the core-thread contract (design D10 of
//! `add-gui-pin-window`): a refused pin reports the host's reason to the user.

use mbv_gui::bridge::frame::chrome::GuiToastSeverity;
use mbv_gui::core_thread::CoreInput;
use mbv_gui::gui_core::GuiPinCommand;

use crate::test_core;

/// A refused pin flashes the host's reason as a warning toast (spec "A refused
/// pin leaves the window as it was"): the window keeps its state, and the user
/// reads why the pin did not take.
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
