//! The panel projection's user-play counter (design D7 of `add-gui-pin-window`):
//! an accepted user play moves the counter the panel section carries, so the
//! window sees a new value to act on.

use crate::gui_core::GuiCore;
use mbv_client_core::make_app_stub;

#[test]
fn an_accepted_user_play_moves_the_panel_projection_user_play_epoch() {
    let mut core = GuiCore::new(make_app_stub());
    let before = core.panel_toggles_projection().user_play_epoch;
    core.app_mut().collapse_pinned_view_after_play_for_test();
    assert_ne!(core.panel_toggles_projection().user_play_epoch, before);
}
