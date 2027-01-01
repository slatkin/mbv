//! The window video route's Client half (`add-gui-inline-video` row 6.2, design
//! D7, and `toggle-video-in-window` rows 4.1–4.2, design D4): the offer follows
//! the Client's reported availability, the `video-in-window` setting, and the
//! Owner's advertised capability; a state the local Owner link was already sent
//! sends nothing again; the toggle persists its flag and states the route as a
//! live switch on an Owner that takes one, or as the passive offer on one that
//! does not; and the Owner's core request is handed out once and answered for
//! its run.

use std::sync::mpsc;

use mbv_client_core::LinkEventSender;
use mbv_client_core::config::TestStateDirGuard;
use mbv_client_core::{
    App, AppCommand, LocalPlaybackTarget, PlaybackIntent, WindowVideoCoreRequest,
    inject_local_events, make_local_daemon_app_stub_with_cmd_rx_and_compat,
};
use mbv_ctrl::player::{PlayerEvent, PlayerStatus};
use mbv_ctrl::{
    CTRL_CAP_WINDOW_VIDEO_HANDOFF, CTRL_CAP_WINDOW_VIDEO_ROUTE, CtrlCmd, CtrlCompatibility,
};
use mbv_queue::{QueueLineage, QueueSource};

/// An `App` attached to a local Owner that advertises (`true`) or hides
/// (`false`) `window-video-route` and `window-video-handoff`, over the command
/// channel the test holds.
fn app_attached_to_owner(route: bool, handoff: bool) -> (App, mpsc::Receiver<CtrlCmd>) {
    let mut compatibility = CtrlCompatibility::current();
    compatibility.set(CTRL_CAP_WINDOW_VIDEO_ROUTE, route);
    compatibility.set(CTRL_CAP_WINDOW_VIDEO_HANDOFF, handoff);
    let (app, cmd_rx) =
        make_local_daemon_app_stub_with_cmd_rx_and_compat(Vec::new(), compatibility);
    // The construction synchronizes this Client's prefs to the Owner it
    // attaches to; the test sees only what its own actions send.
    while cmd_rx.try_recv().is_ok() {}
    (app, cmd_rx)
}

/// Assert the Owner received nothing more on its command channel.
fn assert_no_further_command(cmd_rx: &mpsc::Receiver<CtrlCmd>) {
    assert!(matches!(cmd_rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
}

/// The Owner's report for a run playing a video with mute `muted`, run
/// generation `generation`.
fn running_video(muted: bool, generation: u64) -> mbv_ctrl::UnifiedQueueStateData {
    mbv_ctrl::UnifiedQueueStateData {
        queue: None,
        start_slot: None,
        status: PlayerStatus {
            active: true,
            video_height: 1080,
            muted,
            sequence_generation: generation,
            ..PlayerStatus::default()
        },
        slots: Vec::new(),
        active_slot: None,
        revision: 1,
        source: QueueSource::Remote,
        lineage: QueueLineage::default(),
        in_flight_transition: None,
        queued_latest_transition: None,
    }
}

/// Deliver one Owner report through the injected local link, as the drain sees
/// it.
fn report_status(app: &mut App, events: &LinkEventSender, state: mbv_ctrl::UnifiedQueueStateData) {
    events
        .send(PlayerEvent::UnifiedQueueUpdated(Box::new(state)))
        .expect("the fixture's event channel is open");
    app.drain_player_event();
}

/// The toggle flips the `[mpv] video_in_window` flag and persists it, so the
/// next Client starts on the mode the user chose.
#[test]
fn the_toggle_flips_and_persists_the_flag() {
    let _guard = TestStateDirGuard::new();
    let (mut app, _cmd_rx) = app_attached_to_owner(true, true);
    app.set_window_video_route_offer(true);
    assert!(!app.video_in_window());

    app.toggle_video_in_window();

    assert!(app.video_in_window());
    assert!(mbv_config::load_config().unwrap().video_in_window);
}

/// An Owner that takes a live switch gets the route and the handoff in one
/// message, and the switch states the route: the tick after it sends nothing.
#[test]
fn an_owner_that_takes_a_switch_moves_the_route_once() {
    let _guard = TestStateDirGuard::new();
    let (mut app, cmd_rx) = app_attached_to_owner(true, true);
    app.set_window_video_route_offer(true);

    app.toggle_video_in_window();
    app.run_due_deadlines(std::time::Instant::now());

    assert!(matches!(
        cmd_rx.try_recv(),
        Ok(CtrlCmd::WindowVideoRouteSwitch { in_window: true })
    ));
    assert_no_further_command(&cmd_rx);
}

/// An Owner that advertises the route but not the handoff keeps the passive
/// path: the toggle offers the route, and a second toggle withdraws it.
#[test]
fn an_owner_without_the_handoff_capability_gets_the_passive_offer_and_withdraw() {
    let _guard = TestStateDirGuard::new();
    let (mut app, cmd_rx) = app_attached_to_owner(true, false);
    app.set_window_video_route_offer(true);

    app.toggle_video_in_window();
    assert!(matches!(
        cmd_rx.try_recv(),
        Ok(CtrlCmd::WindowVideoRouteOffer)
    ));

    app.toggle_video_in_window();
    assert!(matches!(
        cmd_rx.try_recv(),
        Ok(CtrlCmd::WindowVideoRouteWithdraw)
    ));
    assert_no_further_command(&cmd_rx);
}

/// The toggle has nothing to state on an Owner without the route capability,
/// though the window is available and the flag flips.
#[test]
fn an_owner_without_the_route_capability_is_sent_nothing() {
    let _guard = TestStateDirGuard::new();
    let (mut app, cmd_rx) = app_attached_to_owner(false, false);
    app.set_window_video_route_offer(true);

    app.toggle_video_in_window();
    app.run_due_deadlines(std::time::Instant::now());

    assert!(app.video_in_window());
    assert!(!app.window_video_route_available());
    assert_no_further_command(&cmd_rx);
}

/// The toggle is offered to a Client only once its window reports
/// availability: a Client with no window reports none, so it shows no toggle.
#[test]
fn the_toggle_is_available_only_once_the_window_reports_availability() {
    let _guard = TestStateDirGuard::new();
    let (mut app, _cmd_rx) = app_attached_to_owner(true, false);
    assert!(!app.window_video_route_available());

    app.set_window_video_route_offer(true);

    assert!(app.window_video_route_available());
}

/// An Owner that takes a switch is still sent nothing when this Client's window
/// offers no route: the switch could only state `false`, which is where the
/// link already is (change `toggle-video-in-window` review).
#[test]
fn a_window_without_the_route_is_sent_no_no_op_switch() {
    let _guard = TestStateDirGuard::new();
    let (mut app, cmd_rx) = app_attached_to_owner(true, true);

    app.toggle_video_in_window();
    app.run_due_deadlines(std::time::Instant::now());

    assert!(app.video_in_window());
    assert!(!app.window_video_route_available());
    assert_no_further_command(&cmd_rx);
}

/// Contract: spec `window-video-route` — the switch preserves mute, so a mute
/// this Client never asked for (set in the `mpv` window, or by an Emby remote
/// that reached the Owner directly) survives it. The Client's own last report
/// can predate that mute — the `mpv` window sends no event and a remote one
/// arrives seconds late — so it takes the mute the replacement run reports and
/// answers that report with no `SetMute`, which would undo the mute the new run
/// starts with (review finding 2, PR 1139 review).
#[test]
fn the_switch_keeps_the_mute_the_outgoing_run_plays_with() {
    let _guard = TestStateDirGuard::new();
    let (mut app, cmd_rx) = app_attached_to_owner(true, true);
    app.set_window_video_route_offer(true);
    let events = inject_local_events(&mut app);
    // The Client's last report predates the mute the run plays with.
    report_status(&mut app, &events, running_video(false, 3));
    while cmd_rx.try_recv().is_ok() {}

    app.toggle_video_in_window();
    report_status(&mut app, &events, running_video(true, 4));

    assert!(
        LocalPlaybackTarget::displayed_mute(&app),
        "the GUI keeps the mute the switch carried"
    );
    assert!(matches!(
        cmd_rx.try_recv(),
        Ok(CtrlCmd::WindowVideoRouteSwitch { in_window: true })
    ));
    assert_no_further_command(&cmd_rx);
}

/// Contract: change `toggle-video-in-window` (PR 1139 review, regression from
/// `d5eb80bd9`) — a mute the user asks for after a switch is the user's, so the
/// armed adoption ends with it. Left armed, the next report of the run the
/// switch did not replace adopts that run's mute back over the user's, and the
/// GUI shows the mute the user just left.
#[test]
fn the_users_own_mute_ends_the_armed_adoption() {
    let _guard = TestStateDirGuard::new();
    let (mut app, _cmd_rx) = app_attached_to_owner(true, true);
    app.set_window_video_route_offer(true);
    let events = inject_local_events(&mut app);
    report_status(&mut app, &events, running_video(false, 3));
    app.toggle_video_in_window();
    // The user mutes, and the outgoing run keeps reporting itself unmuted
    // because the switch handed off nothing for the Owner to replace.
    app.dispatch(&AppCommand::Playback(PlaybackIntent::ToggleMute));
    report_status(&mut app, &events, running_video(false, 3));

    assert!(
        LocalPlaybackTarget::displayed_mute(&app),
        "the user's mute is not reverted by an adoption no run answered"
    );
}

/// Contract: change `toggle-video-in-window` review finding 4 — the Owner
/// withdraws a core request before the window answers it, so the window stops the
/// video route it is making instead of holding a core and a render thread no run
/// will connect. A withdrawal for another run leaves this window's request
/// alone.
#[test]
fn a_withdrawn_core_request_stops_the_window_route() {
    let _guard = TestStateDirGuard::new();
    let (mut app, _cmd_rx) = app_attached_to_owner(true, true);
    let events = inject_local_events(&mut app);
    request_core(&mut app, &events, 7);

    events
        .send(PlayerEvent::WindowVideoCoreStop { run: 8 })
        .expect("the fixture's event channel is open");
    app.drain_player_event();
    assert!(
        !app.take_stop_video_route(),
        "another run's withdrawal stops nothing here"
    );

    events
        .send(PlayerEvent::WindowVideoCoreStop { run: 7 })
        .expect("the fixture's event channel is open");
    app.drain_player_event();

    assert!(
        app.take_stop_video_route(),
        "the window stops the core of the run the Owner withdrew"
    );
    assert!(
        app.take_window_video_core_request().is_none(),
        "the withdrawn request is never handed to the window"
    );
}

/// Deliver the Owner's request that this window host run `run`'s core, and let
/// the Client core store it.
fn request_core(app: &mut App, events: &LinkEventSender, run: u64) {
    events
        .send(PlayerEvent::WindowVideoCoreRequest {
            run,
            socket_path: format!("/run/mbv/core-{run}.sock"),
            options: vec!["--vo=libmpv".to_string()],
        })
        .expect("the fixture's event channel is open");
    app.drain_player_event();
}

/// The Owner's core request is stored by the dispatch, handed out once, and the
/// window's answer reaches the Owner for that run.
#[test]
fn the_core_request_is_handed_out_once_and_its_answer_names_the_run() {
    let _guard = TestStateDirGuard::new();
    let (mut app, cmd_rx) = app_attached_to_owner(true, true);
    let events = inject_local_events(&mut app);
    events
        .send(PlayerEvent::WindowVideoCoreRequest {
            run: 7,
            socket_path: "/run/mbv/core-7.sock".to_string(),
            options: vec!["--vo=libmpv".to_string()],
        })
        .expect("the fixture's event channel is open");
    app.drain_player_event();

    assert_eq!(
        app.take_window_video_core_request(),
        Some(WindowVideoCoreRequest {
            run: 7,
            socket_path: "/run/mbv/core-7.sock".to_string(),
            options: vec!["--vo=libmpv".to_string()],
        })
    );
    assert!(app.take_window_video_core_request().is_none());

    assert!(app.reply_window_video_core(7, Err("no GL renderer".to_string())));
    assert!(matches!(
        cmd_rx.try_recv(),
        Ok(CtrlCmd::WindowVideoCoreFailed { run: 7, ref reason }) if reason == "no GL renderer"
    ));
}
