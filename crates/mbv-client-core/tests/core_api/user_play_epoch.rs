//! The user-play epoch moves on an accepted user play (design D7 of
//! `add-gui-pin-window`).

use mbv_client_core::make_app_stub;

#[test]
fn collapse_after_play_moves_the_user_play_epoch_when_unpinned() {
    let mut app = make_app_stub();
    let before = app.user_play_epoch();
    app.collapse_pinned_view_after_play_for_test();
    assert_eq!(app.user_play_epoch(), before + 1);
}
