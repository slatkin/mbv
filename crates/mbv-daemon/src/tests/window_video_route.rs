//! The window video route on the Owner's ctrl path (add-gui-inline-video tasks
//! 5.1, 5.2): the offer and withdrawal the ctrl handler records, and the role
//! gate the packaged owner puts in front of all four route commands. The route
//! value's own behavior — the core request, its reply, and the withdrawal — is
//! asserted in `ctrl/tests.rs`.

use super::cast_playback::select_cast_output;
use super::r#loop::{TestLoop, test_loop_with_queue};
use super::*;
use crate::window_video::WindowVideoCoreOutcome;
use mbv_cast::CastStatus;

/// Connects one local Client that advertised `window-video-route`, returning its
/// id and the receiver of the events the Owner sends it.
pub(super) fn connect_route_host(
    clients: &mut CtrlClients,
) -> (crate::CtrlClientId, mpsc::Receiver<CtrlOutbound>) {
    connect_route_peer(clients, CtrlTransport::Local)
}

/// Connects one Controller that advertised `window-video-route` over
/// `transport`. A remote (TCP) Controller advertises the route but hosts no
/// window, so it is the peer whose route command the Owner ignores
/// (add-gui-inline-video design D6).
pub(super) fn connect_route_peer(
    clients: &mut CtrlClients,
    transport: CtrlTransport,
) -> (crate::CtrlClientId, mpsc::Receiver<CtrlOutbound>) {
    let (tx, rx) = mpsc::channel();
    let id = clients.connect_with_role(
        tx,
        transport,
        false,
        false,
        crate::ctrl::PeerHelloCapabilities {
            window_video_route: crate::ctrl::Capability::Supported,
            ..crate::ctrl::PeerHelloCapabilities::default()
        },
        crate::ctrl::CtrlConnectionRole::Client,
    );
    (id, rx)
}

/// One Controller connection that advertised `window-video-route`, with the
/// registry and Owner state a route command runs against.
struct RouteHarness {
    player: mbv_player::Player,
    client: Arc<Mutex<EmbyClient>>,
    owner: DaemonPlayerOwner,
    shared_queue: SharedQueueState,
    registry: Arc<Mutex<CtrlClients>>,
    client_id: crate::CtrlClientId,
    merged_tx: mpsc::Sender<DaemonEvent>,
    reply_tx: mpsc::Sender<CtrlOutbound>,
    reply_rx: mpsc::Receiver<CtrlOutbound>,
    /// The holder's own connection: kept open for the length of a test, so the
    /// core request reaches it.
    holder_rx: mpsc::Receiver<CtrlOutbound>,
    role: crate::DaemonRole,
}

impl RouteHarness {
    /// A harness whose one attached Client holds the route capability.
    fn new(role: crate::DaemonRole) -> Self {
        let (merged_tx, _merged_rx) = mpsc::channel::<DaemonEvent>();
        let registry = Arc::new(Mutex::new(test_clients(merged_tx.clone())));
        let (client_id, holder_rx) = connect_route_host(&mut registry.lock().unwrap());
        let (reply_tx, reply_rx) = mpsc::channel();
        Self {
            player: cold_player(),
            client: Arc::new(Mutex::new(EmbyClient::new(Config::default()))),
            owner: DaemonPlayerOwner::default(),
            shared_queue: shared_queue_state(),
            registry,
            client_id,
            merged_tx,
            reply_tx,
            reply_rx,
            holder_rx,
            role,
        }
    }

    /// Runs one route command through the role-gated ctrl handler.
    fn run(&mut self, cmd: CtrlCmd) {
        handle_ctrl_for_role(
            cmd,
            CtrlContext {
                reply_tx: &self.reply_tx,
                client_id: self.client_id,
                client: &self.client,
                player: &self.player,
                audio_only: false,
                owner: &mut self.owner,
                shared_queue: &self.shared_queue,
                ctrl_clients: &self.registry,
                audiobookshelf: None,
                subsonic: None,
                snapclient: None,
                merged_tx: &self.merged_tx,
                owner_settings: crate::owner_settings::fixed_reader(false),
                role: self.role,
                op: std::cell::Cell::new(None),
                filesystem_share: None,
            },
        );
    }

    /// Whether the Owner holds a route.
    fn route_held(&self) -> bool {
        self.registry.lock().unwrap().window_video_route.is_some()
    }

    /// The next reply the Owner sent the requesting connection.
    fn recv(&self) -> CtrlEvent {
        recv_event(&self.reply_rx)
    }
}

/// Contract: add-gui-inline-video design D5, D6 — a Local offer records the
/// route, and the withdrawal clears it.
#[test]
fn a_local_offer_then_a_withdrawal_leaves_no_route() {
    let mut harness = RouteHarness::new(crate::DaemonRole::Local);

    harness.run(CtrlCmd::WindowVideoRouteOffer);
    assert!(harness.route_held());

    harness.run(CtrlCmd::WindowVideoRouteWithdraw);
    assert!(!harness.route_held());
}

/// Contract: add-gui-inline-video design D6 — the route ends with its holder's
/// connection, so an offer followed by that connection's close leaves no route.
#[test]
fn an_offer_ends_when_the_holder_connection_closes() {
    let mut harness = RouteHarness::new(crate::DaemonRole::Local);
    harness.run(CtrlCmd::WindowVideoRouteOffer);
    assert!(harness.route_held());

    harness.registry.lock().unwrap().remove(harness.client_id);

    assert!(!harness.route_held());
}

/// Contract: add-gui-inline-video design D6 — the route is a local-Owner
/// feature, so a packaged `mbvd` refuses every one of its commands with one
/// reason and records no route. The switch belongs to that set even though the
/// local Owner intercepts it on the event loop (change `toggle-video-in-window`
/// design D2): the packaged role has no window to hand a video to.
#[test]
fn the_packaged_owner_refuses_every_route_command() {
    for cmd in [
        CtrlCmd::WindowVideoRouteOffer,
        CtrlCmd::WindowVideoRouteWithdraw,
        CtrlCmd::WindowVideoRouteSwitch { in_window: true },
        CtrlCmd::WindowVideoCoreReady { run: 1 },
        CtrlCmd::WindowVideoCoreFailed {
            run: 1,
            reason: "no GL renderer".to_string(),
        },
    ] {
        let mut harness = RouteHarness::new(crate::DaemonRole::Packaged);
        harness.run(cmd);

        let reply = harness.recv();
        let CtrlEvent::CommandRejected(reason) = reply else {
            panic!("expected a rejection, got {reply:?}");
        };
        assert_eq!(
            reason,
            "the window video route is supported only by the Stay-alive owner"
        );
        assert!(!harness.route_held());
    }
}

/// Contract: add-gui-inline-video design D3, D6 — the core request reaches the
/// holder's own connection, and the `ready` command it answers with reaches the
/// waiting start.
#[test]
fn the_ready_command_reaches_the_waiting_start() {
    let mut harness = RouteHarness::new(crate::DaemonRole::Local);
    harness.run(CtrlCmd::WindowVideoRouteOffer);
    let route = harness
        .registry
        .lock()
        .unwrap()
        .window_video_route
        .clone()
        .expect("the offer holds the route");
    let wait = route
        .request_core("/run/mpv.sock".to_string(), Vec::new())
        .expect("the holder receives the core request");
    let run = wait.run();

    let held = harness
        .holder_rx
        .try_recv()
        .expect("the holder receives the core request");
    let CtrlOutbound::Event(json) = held else {
        panic!("expected a control event");
    };
    let request: CtrlEvent = serde_json::from_str(&json).unwrap();
    assert!(
        matches!(request, CtrlEvent::WindowVideoCoreRequest { run: asked, .. } if asked == run),
        "the holder receives the request for run {run}, got {request:?}"
    );

    harness.run(CtrlCmd::WindowVideoCoreReady { run });

    assert_eq!(
        wait.replies()
            .recv()
            .expect("the start receives the reply")
            .outcome,
        WindowVideoCoreOutcome::Ready
    );
}

/// Drops the whole registry — its connections and the route it records — so the
/// only thing left that can keep the holder's channel open is the Player's copy
/// of the route.
fn drop_registry(harness: &mut RouteHarness) {
    let registry = std::mem::take(&mut *harness.registry.lock().unwrap());
    drop(registry);
}

/// Contract: change `toggle-video-in-window` review finding 4 — a withdrawal
/// while the holder still makes a run's core tells the holder to end it, so the
/// window holds no core and no render thread that no run will ever connect.
#[test]
fn a_withdrawn_core_request_tells_the_holder_to_stop_the_core() {
    let mut harness = RouteHarness::new(crate::DaemonRole::Local);
    harness.run(CtrlCmd::WindowVideoRouteOffer);
    let route = harness
        .registry
        .lock()
        .unwrap()
        .window_video_route
        .clone()
        .expect("the offer holds the route");
    let wait = route
        .request_core("/run/mpv.sock".to_string(), Vec::new())
        .expect("the holder receives the core request");
    let run = wait.run();
    let _request = harness
        .holder_rx
        .try_recv()
        .expect("the holder receives the core request");

    harness.run(CtrlCmd::WindowVideoRouteWithdraw);

    let CtrlOutbound::Event(json) = harness
        .holder_rx
        .try_recv()
        .expect("the holder is told to stop the core")
    else {
        panic!("expected a control event");
    };
    let stopped: CtrlEvent = serde_json::from_str(&json).unwrap();
    assert!(
        matches!(stopped, CtrlEvent::WindowVideoCoreStop { run: named } if named == run),
        "the holder stops the core of run {run}, got {stopped:?}"
    );
}

/// Contract: add-gui-inline-video design D5 — an offer installs the route on the
/// Player, so the Owner's next video run starts on that window instead of an mpv
/// child. The Player's copy of the route holds the holder's sender, so the still
/// open channel is the observable.
#[test]
fn a_local_offer_installs_the_route_on_the_player() {
    let mut harness = RouteHarness::new(crate::DaemonRole::Local);

    harness.run(CtrlCmd::WindowVideoRouteOffer);

    drop_registry(&mut harness);
    assert!(holder_connected(&harness.holder_rx));
}

/// Contract: add-gui-inline-video design D5, D6 — a withdrawal clears the Player's
/// route, so a run after it spawns its own child instead of asking a window that
/// withdrew.
#[test]
fn a_withdrawal_clears_the_player_route() {
    let mut harness = RouteHarness::new(crate::DaemonRole::Local);
    harness.run(CtrlCmd::WindowVideoRouteOffer);

    harness.run(CtrlCmd::WindowVideoRouteWithdraw);

    drop_registry(&mut harness);
    assert!(!holder_connected(&harness.holder_rx));
}

/// The position every route-switch test hands off: 42 s into the item.
const CAPTURED_TICKS: i64 = 42 * mbv_emby_model::TICKS_PER_SECOND;

/// A loop playing one queued item, with the Controller that sends the route
/// command attached. The Controller's event channel stays open for the length of
/// a test: a broadcast the hand-off sends drops a connection whose receiver is
/// gone, and the route it holds ends with that connection.
struct RouteSwitch {
    t: TestLoop,
    client_id: crate::CtrlClientId,
    _host_rx: mpsc::Receiver<CtrlOutbound>,
}

impl RouteSwitch {
    /// A local loop playing `items`' first slot at [`CAPTURED_TICKS`] in pause
    /// state `paused`, with a local Controller holding `window-video-route`.
    fn playing(items: Vec<QueueItem>, paused: bool) -> Self {
        Self::over(items, paused, CtrlTransport::Local)
    }

    /// The same loop, with the Controller connected over `transport`.
    fn over(items: Vec<QueueItem>, paused: bool, transport: CtrlTransport) -> Self {
        let mut t = test_loop_with_queue(crate::DaemonRole::Local, items, 0);
        presenting(&mut t, CAPTURED_TICKS, paused);
        let (client_id, host_rx) =
            connect_route_peer(&mut t.event_loop.ctrl_clients.lock().unwrap(), transport);
        Self {
            t,
            client_id,
            _host_rx: host_rx,
        }
    }

    /// Delivers one route command as the attached Controller sent it.
    fn send(&mut self, cmd: CtrlCmd) {
        let (reply_tx, _reply_rx) = mpsc::channel();
        self.t
            .event_loop
            .handle_event(DaemonEvent::Ctrl(cmd, self.client_id, reply_tx));
    }

    /// The `WindowVideoRouteSwitch` the toggle sends.
    fn switch(&mut self, in_window: bool) {
        self.send(CtrlCmd::WindowVideoRouteSwitch { in_window });
    }

    /// Whether the attached Controller holds the route the Owner records.
    fn route_held(&self) -> bool {
        self.t
            .event_loop
            .ctrl_clients
            .lock()
            .unwrap()
            .window_video_route
            .as_ref()
            .is_some_and(|route| route.holds(self.client_id))
    }

    /// The playback generation the run reports: a new run advances it, so a test
    /// reads whether playback was restarted.
    fn generation(&self) -> u64 {
        self.t
            .event_loop
            .player
            .status
            .lock()
            .unwrap()
            .sequence_generation
    }

    /// The presented status of the local run.
    fn status(&self) -> mbv_ctrl::player::PlayerStatus {
        self.t.event_loop.player.status.lock().unwrap().clone()
    }
}

/// Presents the loop's first slot as the local run's active playback at
/// `position_ticks` in pause state `paused`, with audio track 2, subtitles
/// explicitly off, muted, and volume 84 — the presentation a host hand-off must
/// carry across.
fn presenting(t: &mut TestLoop, position_ticks: i64, paused: bool) {
    let slot = t.event_loop.owner.core.queue.slots()[0].slot_id;
    t.event_loop
        .owner
        .core
        .note_observed_active_slot(Some(slot));
    let mut status = t.event_loop.player.status.lock().unwrap();
    status.active = true;
    status.position_ticks = position_ticks;
    status.paused = paused;
    status.audio_id = 2;
    status.sub_id = 0;
    status.muted = true;
    status.volume = 84;
    drop(status);
    // The run these fields describe has begun playing, so a switch reads them as
    // its own report (review finding 1).
    t.event_loop.player.note_run_observed();
}

/// Contract: change `toggle-video-in-window` design D2 — a switch to the window
/// hands the active local video over: the route follows the switching Client,
/// the run restarts on the requested host at the captured position, the slot
/// keeps that position as its progress, and the captured pause follows the
/// fresh run (a cold start cannot begin paused).
#[test]
fn a_route_switch_hands_the_active_local_video_to_the_window() {
    let mut switch = RouteSwitch::playing(vec![video_feed_qi("a")], true);
    let slot = switch.t.event_loop.owner.core.queue.slots()[0].slot_id;
    let generation = switch.generation();
    let commands = switch.t.event_loop.player.spy_on_commands();

    switch.switch(true);

    assert!(switch.route_held(), "the switching Client holds the route");
    assert_ne!(
        switch.generation(),
        generation,
        "the run restarts on the other host"
    );
    assert_eq!(
        mbv_player::resume_ticks_for_slot(&switch.t.event_loop.owner.core.queue, slot),
        Some(CAPTURED_TICKS),
        "the slot resumes at the position the old host stopped at"
    );
    let status = switch.status();
    assert!(
        status.active && status.position_ticks == CAPTURED_TICKS,
        "the fresh run presents the handed-off slot at the captured position"
    );
    assert_eq!(
        switch.t.event_loop.owner.core.queue.active_slot_id(),
        Some(slot)
    );
    assert_eq!(
        commands
            .try_recv()
            .map(|command| matches!(command, PlayerCommand::TogglePause)),
        Ok(true),
        "the captured pause reaches the fresh run"
    );
}

/// Contract: change `toggle-video-in-window` design D2 — the captured hand-off
/// carries the presented position, pause state, audio and subtitle track ids,
/// mute, and volume, maps a run with no audio track to no audio override, and
/// keeps subtitles explicitly off as `Some(0)` rather than "unset".
#[test]
fn the_capture_carries_the_runs_position_pause_tracks_volume_and_mute() {
    let switch = RouteSwitch::playing(vec![video_feed_qi("a")], false);
    let slot = switch.t.event_loop.owner.core.queue.slots()[0].slot_id;

    let captured = crate::output::handoff::local_video_handoff(&switch.t.event_loop, true)
        .expect("an active local video on the other host hands off");

    assert_eq!(captured.playback.slot, slot);
    assert_eq!(captured.playback.start_ticks, CAPTURED_TICKS);
    assert!(!captured.playback.paused, "the run was playing");
    assert_eq!(captured.overrides.audio_id, Some(2));
    assert_eq!(
        captured.overrides.sub_id,
        Some(0),
        "subtitles explicitly off survive the hand-off"
    );
    assert!(captured.overrides.muted);
    assert_eq!(captured.volume, 84);

    switch.t.event_loop.player.status.lock().unwrap().audio_id = 0;
    let captured = crate::output::handoff::local_video_handoff(&switch.t.event_loop, true)
        .expect("the run still hands off");
    assert_eq!(
        captured.overrides.audio_id, None,
        "a run with no audio track overrides no audio track"
    );
}

/// Contract: change `toggle-video-in-window` review finding 3 — a switch passes
/// the captured position as the fresh run's start position, and none for an item
/// that always starts from the beginning, because a live stream cannot seek to
/// an elapsed time.
#[test]
fn a_switch_passes_no_start_position_for_a_live_stream() {
    let live = RouteSwitch::playing(vec![twitch_qi("live")], false);
    let video = RouteSwitch::playing(vec![video_feed_qi("a")], false);

    assert_eq!(
        crate::output::handoff::handoff_start_position_secs(
            &live.t.event_loop,
            captured_handoff(&live)
        ),
        None,
        "a live stream starts from the beginning"
    );
    assert_eq!(
        crate::output::handoff::handoff_start_position_secs(
            &video.t.event_loop,
            captured_handoff(&video)
        ),
        Some(mbv_emby_model::ticks_to_seconds(CAPTURED_TICKS)),
        "a video resumes where the old host stopped"
    );
}

/// The hand-off a switch captures from `switch`'s presented run: the active
/// slot at [`CAPTURED_TICKS`], playing.
fn captured_handoff(switch: &RouteSwitch) -> crate::output::handoff::HandoffPlayback {
    crate::output::handoff::HandoffPlayback {
        slot: switch.t.event_loop.owner.core.queue.slots()[0].slot_id,
        start_ticks: CAPTURED_TICKS,
        paused: false,
    }
}

/// Contract: change `toggle-video-in-window` review finding 1 — a switch while
/// the fresh run still has not initialized its tracks carries the hand-off that
/// started it: the pending track selection and pause, and the slot's own stored
/// position. The submission's seed carries the previous run's track ids and no
/// pause, so reading it would force another item's tracks on the switch, skip
/// the auto-selection, unpause a paused video, and push a stale position back
/// over newer progress.
#[test]
fn a_switch_before_the_run_reports_carries_the_pending_handoff() {
    let newer_ticks = 90 * mbv_emby_model::TICKS_PER_SECOND;
    let mut switch = RouteSwitch::playing(vec![video_feed_qi("a")], true);
    let slot = switch.t.event_loop.owner.core.queue.slots()[0].slot_id;
    switch.switch(true);
    // The fresh run has reported nothing, and newer progress arrived from the
    // server meanwhile; the seeded status still names the other run's tracks.
    let _ = switch
        .t
        .event_loop
        .owner
        .core
        .queue
        .apply_progress(slot, newer_ticks, false);
    {
        let mut status = switch.t.event_loop.player.status.lock().unwrap();
        status.audio_id = 9;
        status.sub_id = 7;
    };

    let captured = crate::output::handoff::local_video_handoff(&switch.t.event_loop, true)
        .expect("the run still hands off before its first frame");

    assert_eq!(
        (captured.overrides.audio_id, captured.overrides.sub_id),
        (Some(2), Some(0)),
        "the switch keeps the selection the hand-off carried"
    );
    assert!(captured.playback.paused, "the handed-off pause survives");
    assert_eq!(
        captured.playback.start_ticks, newer_ticks,
        "the slot's stored progress, not the stale seed, is the position"
    );
}

/// Contract: change `toggle-video-in-window` (PR 1139 review, regression from
/// `d5eb80bd9`) — the pending hand-off describes the slot its switch started, so
/// a run that advanced (or jumped) to another slot carries nothing of it. That
/// advance bumps no run generation, so the record must be fenced by its slot:
/// otherwise the item that now loads inherits the departed item's track
/// selection and its pause.
#[test]
fn a_switch_after_the_run_moved_on_carries_no_pending_handoff() {
    let mut switch = RouteSwitch::playing(vec![video_feed_qi("a"), video_feed_qi("b")], true);
    let next = switch.t.event_loop.owner.core.queue.slots()[1].slot_id;
    switch.switch(true);
    // The handed-off run plays on, item `a` ends, and the run moves to `b`
    // before its first frame: the same generation, another slot.
    switch
        .t
        .event_loop
        .handle_event(DaemonEvent::Player(PlayerEvent::TrackChanged {
            slot_id: next,
            transition: None,
        }));
    assert!(
        !switch.t.event_loop.player.run_observed(),
        "the advanced-to item has not loaded its file yet"
    );

    let captured = crate::output::handoff::local_video_handoff(&switch.t.event_loop, true)
        .expect("the run still hands off");

    assert_eq!(captured.playback.slot, next);
    assert_eq!(
        (captured.overrides.audio_id, captured.overrides.sub_id),
        (None, None),
        "no item's selection is carried onto the item that replaced it"
    );
    assert!(
        !captured.playback.paused,
        "the paused hand-off belonged to the slot that went away"
    );
}
/// The ways a route switch changes no host.
#[derive(Clone, Copy)]
enum QuietSwitch {
    /// The local run is stopped: a stopped output hands nothing over.
    Stopped,
    /// The active slot is audio — which is also the `show_audio_window` case,
    /// where audio plays in the window: the slot is still audio.
    AudioOnly,
    /// The run already plays on the host the switch asks for.
    SameHost,
}

/// The loop `quiet` switches on, and the host it switches to.
fn quiet_switch(quiet: QuietSwitch) -> (RouteSwitch, bool) {
    match quiet {
        QuietSwitch::Stopped => {
            let switch = RouteSwitch::playing(vec![video_feed_qi("a")], false);
            switch.t.event_loop.player.status.lock().unwrap().active = false;
            (switch, true)
        }
        QuietSwitch::AudioOnly => (
            RouteSwitch::playing(vec![emby_qi("a", "Audio", "Track")], false),
            true,
        ),
        QuietSwitch::SameHost => {
            let mut switch = RouteSwitch::playing(vec![video_feed_qi("a")], false);
            // The Controller holds the route before the switch: the switch ends
            // the route it holds, and the run stays because it already plays on
            // that host.
            switch.send(CtrlCmd::WindowVideoRouteOffer);
            (switch, false)
        }
    }
}

/// Contract: change `toggle-video-in-window` design D2 — a switch that changes
/// no host changes the route and never interrupts playback.
#[rstest]
#[case(QuietSwitch::Stopped)]
#[case(QuietSwitch::AudioOnly)]
#[case(QuietSwitch::SameHost)]
fn a_route_switch_that_changes_no_host_leaves_the_run_alone(#[case] quiet: QuietSwitch) {
    let (mut switch, in_window) = quiet_switch(quiet);
    let generation = switch.generation();

    switch.switch(in_window);

    assert_eq!(switch.generation(), generation, "the run keeps playing");
    assert_eq!(
        switch.route_held(),
        in_window,
        "the route follows the switch"
    );
}

/// Contract: change `toggle-video-in-window` design D2 — only the Local output
/// hands a video to another host, because the Owner hosts that run. A remote
/// output's playback is the device's, so the switch changes the route only.
#[test]
fn a_remote_output_hands_nothing_over() {
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, vec![video_feed_qi("a")], 0);
    let (client_id, host_rx) = connect_route_peer(
        &mut t.event_loop.ctrl_clients.lock().unwrap(),
        CtrlTransport::Local,
    );
    let (_cast_client, _rx, _calls) = select_cast_output(&mut t, CastStatus::idle());
    presenting(&mut t, CAPTURED_TICKS, false);
    let mut switch = RouteSwitch {
        t,
        client_id,
        _host_rx: host_rx,
    };
    let generation = switch.generation();

    switch.switch(true);

    assert_eq!(
        switch.generation(),
        generation,
        "a remote output hands nothing over"
    );
    assert!(switch.route_held());
}

/// Contract: add-gui-inline-video design D5, D6 with change
/// `toggle-video-in-window` design D2 — the passive offer still only records
/// the route: an active local video on the other host keeps playing until a
/// switch asks for it.
#[test]
fn a_passive_offer_hands_nothing_over() {
    let mut switch = RouteSwitch::playing(vec![video_feed_qi("a")], false);
    let generation = switch.generation();

    switch.send(CtrlCmd::WindowVideoRouteOffer);

    assert!(switch.route_held());
    assert_eq!(
        switch.generation(),
        generation,
        "an offer never interrupts the run"
    );
}

/// Contract: change `toggle-video-in-window` design D2 (add-gui-inline-video
/// design D6) — a switch from a peer that hosts no window is ignored: it records
/// no route, and the run the switch would have moved keeps playing.
#[test]
fn an_ineligible_peer_changes_nothing() {
    let mut switch = RouteSwitch::over(vec![video_feed_qi("a")], false, CtrlTransport::Tcp);
    let generation = switch.generation();

    switch.switch(true);

    assert!(!switch.route_held(), "a remote Controller holds no route");
    assert_eq!(switch.generation(), generation, "the run keeps playing");
}
