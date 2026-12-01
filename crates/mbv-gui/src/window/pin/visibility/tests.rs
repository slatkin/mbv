use super::PanelVisibility;

/// Contract (`gui-pin-window` design D12, the live show-after-hide freeze): a
/// hide stops the pinned window's frames, so no frame waits on a hidden
/// surface.
#[test]
fn a_hide_stops_the_pinned_window_frames() {
    let mut visibility = PanelVisibility::default();

    visibility.toggle();

    assert!(!visibility.presents(true));
}

/// Contract (`gui-pin-window` design D12, the live show-after-hide EPIPE): a
/// show presents again. The frame waits for the compositor's configure, so the
/// gate asks for no redraw of its own.
#[test]
fn a_show_presents_again() {
    let mut visibility = PanelVisibility::default();
    visibility.toggle();

    visibility.toggle();

    assert!(visibility.presents(true));
}

/// Contract (`gui-pin-window` design D12): an unpinned window presents while
/// the host keeps the panel hidden: the re-created window starts presenting.
#[test]
fn an_unpinned_window_presents_while_the_panel_is_hidden() {
    let mut visibility = PanelVisibility::default();
    visibility.toggle();

    assert!(visibility.presents(false));
}
