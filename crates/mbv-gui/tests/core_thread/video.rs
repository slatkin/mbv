//! The window's video route in the core thread (`mbv_gui::core_thread`):
//! `add-gui-inline-video` design D7. The Owner's request that this window host a
//! run's mpv core is stored on the `App` by the player-event drain and reaches
//! the window as its own event, once. No window, no GL, and no mpv core runs.

use mbv_client_core::WindowVideoCoreRequest;
use mbv_ctrl::player::PlayerEvent;

use crate::test_core_with;

/// The request the Owner sends the window (`add-gui-inline-video` design D6,
/// D7): the run it answers for, the IPC socket the core listens on, and the
/// run's mpv options.
fn core_request(run: u64) -> PlayerEvent {
    PlayerEvent::WindowVideoCoreRequest {
        run,
        socket_path: format!("/run/user/1000/mbv/run-{run}.sock"),
        options: vec![
            "--no-terminal".to_owned(),
            "--script-opts-append=osc-visibility=never".to_owned(),
        ],
    }
}

/// A stored request reaches the window once (design D7): the tick that stores it
/// pushes it to the window's channel, and the next tick finds the App's slot
/// empty — the request is handed out once, so the window starts one core.
#[test]
fn a_stored_core_request_reaches_the_window_once() {
    let (app, events) = mbv_client_core::stub_app_with_local_daemon_events(2);
    events.send(core_request(7)).unwrap();
    let mut test = test_core_with(app);

    assert!(test.core.step());
    let request = test
        .window_video
        .try_recv()
        .expect("the window receives the run the Owner asked for");
    assert_eq!(
        request,
        WindowVideoCoreRequest {
            run: 7,
            socket_path: "/run/user/1000/mbv/run-7.sock".to_owned(),
            options: vec![
                "--no-terminal".to_owned(),
                "--script-opts-append=osc-visibility=never".to_owned(),
            ],
        }
    );

    assert!(test.core.step());
    test.window_video
        .try_recv()
        .expect_err("the request is handed out once");
}
