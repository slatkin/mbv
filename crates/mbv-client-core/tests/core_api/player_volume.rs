//! Design D5 of `local-audio-output`: the dropdown's volume slider sends an
//! absolute volume intent to the shown Player owner, clamped to the maximum
//! that owner reports.

use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::{live_owner_channel, make_app_stub};
use mbv_ctrl::{CtrlCmd, WireCommand};

/// The slider's intent reaches the shown owner at the owner's own maximum, not
/// at the value the slider painted (the stub owner reports 100).
#[test]
fn set_player_volume_sends_the_clamped_volume_to_the_shown_owner() {
    let _guard = TestStateDirGuard::new();
    let mut app = make_app_stub();
    let cmd_rx = live_owner_channel(&mut app);

    app.set_player_volume(500);

    assert!(matches!(
        cmd_rx.try_recv(),
        Ok(CtrlCmd::PlayerCmd(WireCommand::SetVolume(100)))
    ));
}
