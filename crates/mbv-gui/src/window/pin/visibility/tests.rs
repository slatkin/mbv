use super::{FrameGate, PanelVisibility};

/// Contract (`gui-pin-window` design D12, the live show-after-hide freeze): a
/// hide stops the pinned window's frames, so no frame waits on a hidden
/// surface.
#[test]
fn a_hide_stops_the_pinned_window_frames() {
    let mut visibility = PanelVisibility::default();

    visibility.toggle();

    assert_eq!(
        visibility.gate(true, true),
        FrameGate {
            presents: false,
            redraw: false,
        }
    );
}

/// Contract (`gui-pin-window` design D12): a show triggers a fresh frame.
#[test]
fn a_show_triggers_a_fresh_frame() {
    let mut visibility = PanelVisibility::default();
    visibility.toggle();

    visibility.toggle();

    assert_eq!(
        visibility.gate(true, false),
        FrameGate {
            presents: true,
            redraw: true,
        }
    );
}

/// Contract (`gui-pin-window` design D12): an unpinned window presents while
/// the host keeps the panel hidden: the re-created window starts presenting.
#[test]
fn an_unpinned_window_presents_while_the_panel_is_hidden() {
    let mut visibility = PanelVisibility::default();
    visibility.toggle();

    assert_eq!(
        visibility.gate(false, true),
        FrameGate {
            presents: true,
            redraw: false,
        }
    );
}
