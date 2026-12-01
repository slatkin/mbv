// Unit tests for the extracted `DaemonLoop` (change split-daemon-event-loop,
// §3). These build a loop with a recording store so the per-pass persistence
// can be asserted without touching real state files, and drive one event at a
// time through `handle_event` so the process never exits.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

pub(super) type Persisted = Rc<RefCell<Vec<RecordedSnapshot>>>;

/// The Named-queue states the loop persisted, as the state file holds them: each
/// write recorded as its JSON value, so a test can reload it as a restart does.
pub(super) type PersistedNamed = Rc<RefCell<Vec<serde_json::Value>>>;

/// Cloneable projection of a persisted snapshot (`StayAliveQueueState` is not
/// `Clone`), holding the fields these tests assert on.
pub(super) struct RecordedSnapshot {
    item_ids: Vec<String>,
    source: QueueSource,
    cursor: usize,
}

impl RecordedSnapshot {
    /// The persisted queue's item ids, for assertions outside this module.
    pub(super) fn item_ids(&self) -> &[String] {
        &self.item_ids
    }

    fn of(state: &StayAliveQueueState) -> Self {
        Self {
            item_ids: state
                .queue
                .items
                .iter()
                .map(|i| i.id().to_string())
                .collect(),
            source: state.queue.source.clone(),
            cursor: state.queue.cursor,
        }
    }
}

pub(super) struct TestLoop {
    pub(super) event_loop: DaemonLoop,
    pub(super) persisted: Persisted,
    pub(super) persisted_named: PersistedNamed,
    pub(super) settings: Arc<Mutex<OwnerSettings>>,
    pub(super) merged_rx: mpsc::Receiver<DaemonEvent>,
    /// Counts the pinned-panel toggle requests the loop ran.
    pub(super) panel_toggles: Arc<AtomicUsize>,
}

pub(super) fn test_loop_with_role(role: crate::DaemonRole) -> TestLoop {
    test_loop_with_queue(role, Vec::new(), 0)
}

/// A `TrayState` whose hook never produces a Tray: for loops whose events
/// never reach the tray path.
fn null_tray() -> TrayState {
    let (tray_tx, _tray_rx) = mpsc::sync_channel(1);
    TrayState::new(Box::new(|_| None), tray_tx)
}

#[test]
fn audiobookshelf_acknowledged_progress_is_followed_by_queue_broadcast() {
    let mut fixture =
        test_loop_with_queue(crate::DaemonRole::Local, vec![abs_qi("li_1", "ep_1")], 0);
    let generation = SetupGeneration::new(1);
    fixture.event_loop.audiobookshelf_runtime = Some(AudiobookshelfOwnerContext {
        setup: mbv_config::AudiobookshelfSetup::default(),
        device_id: "test-device".into(),
        generation,
    });
    let (_client_id, client_rx) =
        connect_client(&mut fixture.event_loop.ctrl_clients.lock().unwrap());

    fixture
        .event_loop
        .handle_event(DaemonEvent::AudiobookshelfProgress(
            AudiobookshelfProgressUpdate {
                generation,
                library_item_id: "li_1".into(),
                episode_id: "ep_1".into(),
                current_time_seconds: 30.0,
                duration_seconds: 100.0,
                is_finished: false,
            },
        ));

    assert!(matches!(
        recv_event(&client_rx),
        CtrlEvent::AudiobookshelfProgress(_)
    ));
    match recv_event(&client_rx) {
        CtrlEvent::UnifiedQueueState(state) => {
            assert_eq!(
                state.slots[0]
                    .item
                    .as_audiobookshelf()
                    .unwrap()
                    .position_ticks,
                30 * mbv_emby_model::TICKS_PER_SECOND
            );
        }
        _ => panic!("expected updated owner queue broadcast"),
    }
}

pub(super) fn test_loop_with_queue(
    role: crate::DaemonRole,
    items: Vec<QueueItem>,
    active: usize,
) -> TestLoop {
    let persisted: Persisted = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&persisted);
    let persisted_named: PersistedNamed = Rc::new(RefCell::new(Vec::new()));
    let recorded_named = Rc::clone(&persisted_named);
    let (merged_tx, merged_rx) = mpsc::channel::<DaemonEvent>();
    let settings = Arc::new(Mutex::new(OwnerSettings::default()));
    let current_settings = Arc::clone(&settings);
    let panel_toggles = Arc::new(AtomicUsize::new(0));
    let toggles = Arc::clone(&panel_toggles);
    let pin_swap = PinSwapState::new(
        Box::new(|_direction| Err("no swap command in tests".to_string())),
        Box::new(|_message| ()),
        merged_tx.clone(),
        std::sync::Arc::new(crate::PendingSwapToken::default()),
    );
    let event_loop = DaemonLoop {
        owner: owner_with(items, active),
        player: cold_player(),
        shared_queue: shared_queue_state(),
        ctrl_clients: Arc::new(Mutex::new(CtrlClients::new(
            merged_tx.clone(),
            Arc::new(mbv_ctrl::AttachedClientsCell::default()),
            Arc::new(crate::PendingSwapToken::default()),
        ))),
        client: Arc::new(Mutex::new(EmbyClient::new(Config::default()))),
        emby_runtime: None,
        audiobookshelf_runtime: None,
        merged_tx,
        ws_send_tx: None,
        direct_commands: Vec::new(),
        owner_settings: Arc::new(move || *current_settings.lock().unwrap()),
        role,
        audio_only: false,
        last_keepalive: Instant::now(),
        last_capabilities: Instant::now(),
        last_queue_resync: Instant::now(),
        store: Box::new(move |state| {
            recorded.borrow_mut().push(RecordedSnapshot::of(state));
            Ok(())
        }),
        named_store: Box::new(move |state| {
            recorded_named
                .borrow_mut()
                .push(serde_json::to_value(&state).unwrap_or(serde_json::Value::Null));
            Ok(())
        }),
        named_queues_saved: None,
        queue_persist_tx: None,
        tray: null_tray(),
        pin_swap,
        toggle_panel: Box::new(move || {
            toggles.fetch_add(1, Ordering::SeqCst);
        }),
        cast_connector: None,
        emby_session_output: false,
        emby_session_worker: None,
    };
    TestLoop {
        event_loop,
        persisted,
        persisted_named,
        settings,
        merged_rx,
        panel_toggles,
    }
}

fn current_run(event_loop: &DaemonLoop) -> mbv_ctrl::PlaybackGeneration {
    event_loop.player.status.lock().unwrap().sequence_generation
}

#[test]
fn transport_next_dispatches_owner_resolved_canonical_jump() {
    let mut t = test_loop_with_queue(
        crate::DaemonRole::Local,
        vec![
            emby_qi("current", "Video", "Movie"),
            emby_qi("next", "Video", "Movie"),
        ],
        0,
    );
    let commands = t.event_loop.player.spy_on_commands();
    let next = t.event_loop.owner.core.queue.slots()[1].slot_id;
    let resume = mbv_player::resume_ticks_for_slot(&t.event_loop.owner.core.queue, next);

    t.event_loop
        .handle_event(DaemonEvent::Transport(mbv_ctrl::TransportCommand::Step(
            mbv_ctrl::Direction::Next,
        )));

    let command = commands.try_recv();
    assert!(
        matches!(
            command,
            Ok(mbv_ctrl::player::PlayerCommand::JumpTo { slot_id, resume_ticks, .. })
                if slot_id == next && resume_ticks == resume
        ),
        "unexpected command: {command:?}"
    );
}

#[test]
fn transport_stop_stops_the_player_and_clears_slot_jumps() {
    // A transport stop (MPRIS/tray) mirrors `CtrlCmd::Stop`: a stop makes
    // every awaited transition identity unobservable, so an in-flight jump
    // must not survive it and settle against a later run.
    let mut t = test_loop_with_queue(
        crate::DaemonRole::Local,
        vec![
            emby_qi("current", "Video", "Movie"),
            emby_qi("next", "Video", "Movie"),
        ],
        0,
    );
    let commands = t.event_loop.player.spy_on_commands();
    t.event_loop
        .handle_event(DaemonEvent::Transport(mbv_ctrl::TransportCommand::Step(
            mbv_ctrl::Direction::Next,
        )));
    let dispatched = commands.try_recv();
    assert!(
        matches!(
            dispatched,
            Ok(mbv_ctrl::player::PlayerCommand::JumpTo { .. })
        ),
        "unexpected dispatch: {dispatched:?}"
    );
    assert!(t.event_loop.owner.core.transitions.in_flight().is_some());

    t.event_loop
        .handle_event(DaemonEvent::Transport(mbv_ctrl::TransportCommand::Stop));

    assert!(t.event_loop.owner.core.transitions.in_flight().is_none());
    assert!(t.event_loop.owner.queued_transition_origin.is_none());
}

/// The next control event a test channel holds, without blocking.
fn try_event(rx: &mpsc::Receiver<CtrlOutbound>) -> Option<CtrlEvent> {
    match rx.try_recv().ok()? {
        CtrlOutbound::Event(json) => serde_json::from_str(&json).ok(),
        CtrlOutbound::Flush(_) => None,
    }
}

/// Connects a GUI Client that advertised `pinned-window` at Hello.
fn connect_pinned_window(
    event_loop: &DaemonLoop,
) -> (crate::ctrl::CtrlClientId, mpsc::Receiver<CtrlOutbound>) {
    let (tx, rx) = mpsc::channel();
    let id = event_loop.ctrl_clients.lock().unwrap().connect_with_role(
        tx,
        CtrlTransport::Local,
        false,
        false,
        crate::ctrl::PeerHelloCapabilities {
            pinned_window: crate::ctrl::PinnedWindow::Supported,
            ..Default::default()
        },
        false,
        crate::ctrl::CtrlConnectionRole::Client,
    );
    (id, rx)
}

/// Contract: add-gui-pin-window D12 — the Tray's pinned toggle runs the panel
/// hook for a pinned TUI panel (tray-panel-toggle design D1).
#[test]
fn transport_toggle_panel_runs_the_hook_for_a_pinned_tui_panel() {
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    let (client_tx, _client_rx) = mpsc::channel();
    t.event_loop.ctrl_clients.lock().unwrap().connect_with_role(
        client_tx,
        CtrlTransport::Local,
        false,
        false,
        crate::ctrl::PeerHelloCapabilities::default(),
        true,
        crate::ctrl::CtrlConnectionRole::Client,
    );

    t.event_loop.handle_event(DaemonEvent::Transport(
        mbv_ctrl::TransportCommand::TogglePanel,
    ));
    assert_eq!(t.panel_toggles.load(Ordering::SeqCst), 1);
}

/// Contract: add-gui-pin-window D12 — a pinned GUI window that reported its
/// pin gets the toggle event, and the Owner runs no panel hook.
#[test]
fn transport_toggle_sends_the_event_to_a_pinned_gui_window() {
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    let (window_id, window_rx) = connect_pinned_window(&t.event_loop);
    t.event_loop.handle_event(DaemonEvent::Ctrl(
        mbv_ctrl::CtrlCmd::ReportPinnedWindow {
            pinned: true,
            hidden: false,
        },
        window_id,
        mpsc::channel().0,
    ));

    t.event_loop.handle_event(DaemonEvent::Transport(
        mbv_ctrl::TransportCommand::TogglePanel,
    ));
    assert!(matches!(
        try_event(&window_rx),
        Some(CtrlEvent::TogglePinnedWindow)
    ));
    assert_eq!(t.panel_toggles.load(Ordering::SeqCst), 0);
}

/// Contract: add-gui-pin-window D12 — with no pinned surface, the
/// `toggle-panel` Owner action refuses with the stated reason and runs no hook.
#[test]
fn owner_action_toggle_refuses_when_no_pinned_mbv_window_is_open() {
    let mut t = test_loop_with_queue(crate::DaemonRole::Local, Vec::new(), 0);
    let (requester_id, _requester_rx) =
        connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();

    t.event_loop.handle_event(DaemonEvent::Ctrl(
        mbv_ctrl::CtrlCmd::RunOwnerAction(mbv_ctrl::OwnerAction::TogglePanel),
        requester_id,
        reply_tx,
    ));

    assert!(matches!(
        try_event(&reply_rx),
        Some(CtrlEvent::OwnerActionRefused { reason }) if reason == "no pinned mbv window is open"
    ));
    assert_eq!(t.panel_toggles.load(Ordering::SeqCst), 0);
}

#[test]
fn websocket_next_dispatches_owner_resolved_jump_not_run_step() {
    let mut t = test_loop_with_queue(
        crate::DaemonRole::Local,
        vec![
            emby_qi("current", "Video", "Movie"),
            emby_qi("next", "Video", "Movie"),
        ],
        0,
    );
    let commands = t.event_loop.player.spy_on_commands();
    let generation = mbv_core::service_runtime::SetupGeneration::default();
    t.event_loop.emby_runtime = Some(crate::EmbyOwnerContext::from_client(
        t.event_loop.client.lock().unwrap().clone(),
        1,
    ));
    let next = t.event_loop.owner.core.queue.slots()[1].slot_id;
    let resume = mbv_player::resume_ticks_for_slot(&t.event_loop.owner.core.queue, next);

    t.event_loop.handle_ws_event(generation, WsEvent::NextTrack);

    assert!(matches!(
        commands.try_recv(),
        Ok(mbv_ctrl::player::PlayerCommand::JumpTo { slot_id, resume_ticks, .. })
            if slot_id == next && resume_ticks == resume
    ));
}

#[test]
fn daemon_reads_consume_audio_turned_on_during_the_session() {
    let mut t = test_loop_with_queue(
        crate::DaemonRole::Local,
        vec![
            emby_qi("track", "Audio", "Audio"),
            emby_qi("next", "Audio", "Audio"),
        ],
        0,
    );
    t.settings.lock().unwrap().consume.audio = true;
    let slot = t.event_loop.owner.core.queue.slots()[0].slot_id;

    let flow = t
        .event_loop
        .handle_event(DaemonEvent::Player(PlayerEvent::TrackCompleted {
            slot_id: slot,
            run_identity: current_run(&t.event_loop),
            position_ticks: 0,
            played: true,
            consume: true,
        }));

    assert_eq!(flow, LoopFlow::Continue);
    assert_eq!(t.event_loop.owner.core.queue.slots().len(), 1);
    assert_eq!(t.event_loop.owner.core.queue.slots()[0].item.id(), "next");
    assert_eq!(t.persisted.borrow().len(), 1);
    assert_eq!(t.persisted.borrow()[0].item_ids, vec!["next".to_string()]);
    assert_eq!(t.persisted.borrow()[0].cursor, 0);
}

/// A shutdown request is rejected while stay-alive is on, and the decision
/// reads the settings closure at request time (spawn config stays off).
#[test]
fn daemon_reads_stay_alive_at_shutdown_decision_time_and_rejects_while_on() {
    let mut t = test_loop_with_role(crate::DaemonRole::Local);
    *t.settings.lock().unwrap() = OwnerSettings {
        stay_alive: true,
        ..Default::default()
    };
    let (client_id, _client_rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    let (reply_tx, reply_rx) = mpsc::channel();

    let flow = t.event_loop.handle_event(DaemonEvent::Ctrl(
        CtrlCmd::RequestShutdown,
        client_id,
        reply_tx,
    ));

    assert_eq!(flow, LoopFlow::Continue);
    assert!(matches!(
        recv_event(&reply_rx),
        CtrlEvent::ShutdownRejected { reason } if reason == "daemon is in stay-alive mode"
    ));
    assert!(matches!(
        t.merged_rx.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
}

#[test]
fn ordinary_disconnect_is_not_shutdown_local_role_persists_and_shuts_down_when_stay_alive_is_off() {
    let mut t = test_loop_with_queue(
        crate::DaemonRole::Local,
        vec![emby_qi("persist-on-disconnect", "Audio", "Audio")],
        0,
    );
    let (client_id, _client_rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    t.event_loop.ctrl_clients.lock().unwrap().remove(client_id);
    let event = t.merged_rx.recv().unwrap();

    assert!(matches!(event, DaemonEvent::LastClientGone));
    assert_eq!(t.event_loop.handle_event(event), LoopFlow::Shutdown);
    assert_eq!(t.persisted.borrow().len(), 1);
}

#[test]
fn ordinary_disconnect_is_not_shutdown_when_reader_says_stay_alive() {
    let mut t = test_loop_with_role(crate::DaemonRole::Local);
    *t.settings.lock().unwrap() = OwnerSettings {
        stay_alive: true,
        ..Default::default()
    };
    let (client_id, _client_rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    t.event_loop.ctrl_clients.lock().unwrap().remove(client_id);
    let event = t.merged_rx.recv().unwrap();

    assert_eq!(t.event_loop.handle_event(event), LoopFlow::Continue);
    assert!(t.persisted.borrow().is_empty());
}

#[test]
fn ordinary_disconnect_is_not_shutdown_for_packaged_role() {
    let mut t = test_loop_with_role(crate::DaemonRole::Packaged);
    let (client_id, _client_rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    t.event_loop.ctrl_clients.lock().unwrap().remove(client_id);
    let event = t.merged_rx.recv().unwrap();

    assert_eq!(t.event_loop.handle_event(event), LoopFlow::Continue);
    assert!(t.persisted.borrow().is_empty());
}

#[test]
fn packaged_daemon_reads_stay_alive_as_true_regardless_of_spawn_config() {
    let config = Config {
        stay_alive: false,
        ..Config::default()
    };
    let settings = crate::owner_settings::reader(crate::DaemonRole::Packaged, &config);

    assert!((settings)().stay_alive);
}

#[test]
fn playback_resolved_current_request_replaces_queue_and_persists_once() {
    let mut t = test_loop_with_queue(
        crate::DaemonRole::Local,
        vec![emby_qi("old", "Video", "Movie")],
        0,
    );
    // Keep the player on its submit fast path (status already active) so the
    // replacement seeds state without spawning a real mpv thread.
    t.event_loop.player.status.lock().unwrap().active = true;
    let (client_id, _rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    let (request_id, generation) = (11, 3);
    t.event_loop.owner.intents.accept(
        client_id,
        PlaybackIntent {
            request_id,
            generation,
            action: PlaybackIntentAction::Play {
                item_ids: vec!["new".into()],
                start_idx: 0,
                start_ticks: 0,
                source: QueueSource::Album,
            },
        },
        false,
    );

    let flow = t.event_loop.handle_event(DaemonEvent::PlaybackResolved {
        start_idx: 0,
        start_ticks: 0,
        source: QueueSource::Album,
        client_id,
        request_id,
        generation,
        fetched: Ok(vec![item("new", "Video", "Movie")]),
    });

    assert_eq!(flow, LoopFlow::Continue);
    assert_eq!(t.event_loop.owner.core.queue.slots()[0].item.id(), "new");
    assert_eq!(t.event_loop.owner.core.source, QueueSource::Album);
    assert_eq!(t.persisted.borrow().len(), 1);
    assert_eq!(t.persisted.borrow()[0].item_ids, vec!["new".to_string()]);
    assert_eq!(t.persisted.borrow()[0].source, QueueSource::Album);
}

#[test]
fn playback_resolved_stale_request_persists_nothing() {
    let mut t = test_loop_with_queue(
        crate::DaemonRole::Local,
        vec![emby_qi("old", "Video", "Movie")],
        0,
    );
    t.event_loop.player.status.lock().unwrap().active = true;
    let (client_id, _rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    t.event_loop.owner.intents.accept(
        client_id,
        PlaybackIntent {
            request_id: 11,
            generation: 3,
            action: PlaybackIntentAction::Play {
                item_ids: vec!["new".into()],
                start_idx: 0,
                start_ticks: 0,
                source: QueueSource::Album,
            },
        },
        false,
    );

    let flow = t.event_loop.handle_event(DaemonEvent::PlaybackResolved {
        start_idx: 0,
        start_ticks: 0,
        source: QueueSource::Album,
        client_id,
        request_id: 12,
        generation: 3,
        fetched: Ok(vec![item("new", "Video", "Movie")]),
    });

    assert_eq!(flow, LoopFlow::Continue);
    assert_eq!(t.event_loop.owner.core.queue.slots()[0].item.id(), "old");
    assert_eq!(t.event_loop.owner.core.source, QueueSource::Unknown);
    assert!(t.persisted.borrow().is_empty());
}

#[test]
fn playback_resolved_failure_line_carries_intent_client_and_request() {
    // Rejoin-correlation contract (structured-logging): a failed
    // `PlaybackResolved` handled on the event loop logs a line carrying the
    // intent's `client` and `request`, rebuilt from the event's ids.
    let mut t = test_loop_with_queue(
        crate::DaemonRole::Local,
        vec![emby_qi("old", "Video", "Movie")],
        0,
    );
    let (client_id, _rx) = connect_client(&mut t.event_loop.ctrl_clients.lock().unwrap());
    let (request_id, generation) = (11, 3);
    t.event_loop.owner.intents.accept(
        client_id,
        PlaybackIntent {
            request_id,
            generation,
            action: PlaybackIntentAction::Play {
                item_ids: vec!["new".into()],
                start_idx: 0,
                start_ticks: 0,
                source: QueueSource::Album,
            },
        },
        false,
    );

    let lines = mbv_core::applog::test_support::capture_log_lines(|| {
        t.event_loop.handle_event(DaemonEvent::PlaybackResolved {
            start_idx: 0,
            start_ticks: 0,
            source: QueueSource::Album,
            client_id,
            request_id,
            generation,
            fetched: Err(crate::DaemonLibError::owner_context("lookup failed")),
        });
    });

    assert!(
        lines.iter().any(|line| {
            line.contains("event=ctrl.intent.failed")
                && line.contains(&format!("client={client_id}"))
                && line.contains(&format!("request={request_id}"))
        }),
        "no failure line carrying the intent ids: {lines:?}"
    );
}

mod persistence;

// The canonical queue is the authority and mpv is only its projection, so a
// `QueueDesynced` (the run's playlist and its queue copy diverged) must
// resubmit the canonical queue to the player: the run's copy and mpv's
// playlist are rebuilt from the same slots, and the identity → index mapping
// every slot-addressed mpv operation reads is restored. Before this the
// owner relayed the event to clients and repaired nothing, so the deleted
// items kept playing after a divergence (local-daemon.log
// 2026-11-08T19:33:53, the GUI queue fix).
#[test]
fn a_queue_desync_resubmits_the_canonical_queue_to_the_player() {
    let mut fixture = test_loop_with_queue(
        crate::DaemonRole::Local,
        vec![
            emby_qi("a", "Video", "Movie"),
            emby_qi("b", "Video", "Movie"),
        ],
        0,
    );
    // The cooldown window opens the loop's clock at construction; move it
    // into the past so the first desync resubmits.
    fixture.event_loop.last_queue_resync -= std::time::Duration::from_secs(3);

    fixture
        .event_loop
        .handle_event(DaemonEvent::Player(PlayerEvent::QueueDesynced(
            "test divergence".into(),
        )));

    // The inhibited test player keeps the submit's seeding: the run the
    // resubmit drives starts from the canonical queue's active slot.
    let status = fixture.event_loop.player.status.lock().unwrap().clone();
    assert!(status.active);
    assert_eq!(status.queue_len, 2);
    assert_eq!(status.current_idx, 0);
    // The canonical queue itself is untouched: the resync repairs the
    // projection, never the authority.
    assert_eq!(
        fixture
            .event_loop
            .owner
            .core
            .queue
            .slots()
            .iter()
            .map(|slot| slot.item.id().to_string())
            .collect::<Vec<_>>(),
        vec!["a", "b"],
    );

    // A drift burst reports several observations for one surgery: the ones
    // inside the cooldown coalesce, so the resubmit cannot loop.
    let after_first = fixture.event_loop.last_queue_resync;
    fixture
        .event_loop
        .handle_event(DaemonEvent::Player(PlayerEvent::QueueDesynced(
            "burst repeat".into(),
        )));
    assert_eq!(fixture.event_loop.last_queue_resync, after_first);
}
