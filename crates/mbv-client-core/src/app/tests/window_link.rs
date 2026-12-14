//! The window link (`add-gui-inline-video` design D7, D19): the Owner's
//! requests to this Client's window arrive on the local Owner's link, which is
//! the suspended home link while a peer holds the active link.
//!
//! The local Owner keeps this Client's window as its one GUI window whether or
//! not a peer is the playback target, so its two window requests are the
//! suspended link's to deliver. A drain that only classified the pinned-window
//! events dropped both, and the window never hosted a run's core and never came
//! forward.

use super::named_queues::inject_home_events;
use super::*;

/// Contract: `add-gui-inline-video` design D7, D19. While a peer holds the
/// active link, the suspended home link still stores the Owner's request that
/// the window host a run's mpv core and its request that the window come
/// forward, so the Client's window takes both after the tick.
#[test]
fn the_suspended_home_link_delivers_both_window_requests() {
    let (mut app, _home_cmd_rx, _peer_cmd_rx) = app_with_connected_peer();
    let tx = inject_home_events(&mut app);
    let socket = "/run/user/1000/mbv/window-video-3.sock".to_owned();
    tx.send(PlayerEvent::WindowVideoCoreRequest {
        run: 3,
        socket_path: socket.clone(),
        options: vec![format!("--input-ipc-server={socket}")],
    })
    .expect("the injected home link is open");
    tx.send(PlayerEvent::FocusWindow {
        activation_token: Some("launch-token-7c".to_owned()),
    })
    .expect("the injected home link is open");

    while app.drain_home_event() != HomeEventDrain::Empty {}

    let request = app
        .take_window_video_core_request()
        .expect("the window takes the Owner's core request");
    assert_eq!(request.run, 3);
    assert_eq!(request.socket_path, socket);
    assert_eq!(
        app.take_focus_window_request()
            .expect("the window takes the Owner's focus request")
            .activation_token
            .as_deref(),
        Some("launch-token-7c")
    );
}
