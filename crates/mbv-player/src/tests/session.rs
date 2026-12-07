use super::*;
use crate::run::{ForcedJump, JumpArm, StopAction};

const RUNTIME: i64 = 600 * TICKS_PER_SECOND; // 10-minute episode

mod progress;

#[test]
fn cancel_pending_quit_clears_quit_at_and_shutdown_timeout() {
    // Regression test for a code-review finding: cmd_load_new and
    // queue submission (via the shared cancel_pending_quit helper)
    // must reset shutdown_report_timeout, not just quit_at, when a
    // LoadNew/SubmitQueue command cancels an in-flight quit. Otherwise
    // App::teardown -> Player::stop_for_shutdown sets
    // shutdown_report_timeout = Some(quit_timeout) before sending the
    // stop signal; if that quit then gets cancelled by an
    // already-queued LoadNew/SubmitQueue, shutdown_report_timeout
    // would stay Some for the rest of the session, silently degrading
    // every later track transition to the tight shutdown budget/no-retry
    // path instead of the ordinary one. cmd_load_new/cmd_submit_queue
    // themselves aren't unit-tested directly here since they require a
    // real Mpv handle; this exercises the exact reset logic they share.
    let (mut session, _status) = make_queue_session_for_pos_tests(0);
    session.quit_at = Some(Instant::now());
    *session.shutdown_report_timeout.lock().unwrap() = Some(Duration::from_secs(5));

    session.cancel_pending_quit();

    assert!(session.quit_at.is_none());
    assert!(session.shutdown_report_timeout.lock().unwrap().is_none());
    // progress_join_budget/report_stopped_for_current_context both key off
    // shutdown_report_timeout being None to behave as ordinary mid-playback
    // calls again — asserting the None state above is the load-bearing
    // check; both helpers are exercised directly by other tests.
    assert_eq!(PlaybackRun::progress_join_budget(), Duration::from_secs(30));
}

#[test]
fn playlist_pos_does_not_clobber_pending_initial_playlist_layout() {
    let (mut session, status) = make_queue_session_for_pos_tests(2);

    session.on_playlist_pos_changed(0, 0);

    assert_eq!(session.current_idx, 2);
    assert_eq!(status.lock().unwrap().current_idx, 2);
}

#[test]
fn playlist_pos_does_not_clobber_pending_replace_queue_load() {
    let (mut session, status) = make_queue_session_for_pos_tests(1);
    session.pending_initial_playlist_layout = false;
    session.begin_item_lifecycle(StopAction::NothingPlaying);

    session.on_playlist_pos_changed(0, 0);

    assert_eq!(session.current_idx, 1);
    assert_eq!(status.lock().unwrap().current_idx, 1);
}

#[test]
fn playlist_pos_does_not_clobber_in_flight_jump_to() {
    let (mut session, status) = make_queue_session_for_pos_tests(0);
    session.pending_initial_playlist_layout = false;
    let target = session.slot_id_at(1).unwrap();
    // Rapid Enter on two rows: the in-flight jump also carries its request
    // identity; an intermediate playlist-pos event must not clobber either.
    let transition = crate::transition::Transition::new(42, 1, target);
    session.run_lifecycle.arm_jump(ForcedJump {
        slot_id: target,
        transition: Some(transition),
        resume_ticks: None,
        from_idle: false,
    });

    session.on_playlist_pos_changed(1, 0);

    assert_eq!(session.current_idx, 0);
    assert_eq!(status.lock().unwrap().current_idx, 0);
    let JumpArm::Pending(in_flight) = session.run_lifecycle.jump_arm() else {
        panic!("the in-flight jump must still be pending");
    };
    assert_eq!(in_flight.slot_id, target);
    assert_eq!(
        in_flight.transition.map(|t| (t.request_id, t.target)),
        Some((42, target)),
        "the in-flight jump's request identity survives an intermediate playlist-pos event"
    );
}

#[test]
fn idle_jump_settles_from_playback_restart_and_emits_the_transition_observation() {
    let (mut session, status, events, http) = make_queue_session_for_pos_tests_with_mock(0);
    session.pending_initial_playlist_layout = false;
    let slot_id = session.slot_id_at(1).unwrap();
    let transition = crate::transition::Transition::new(42, 7, slot_id);
    session.run_lifecycle.arm_jump(ForcedJump {
        slot_id,
        transition: Some(transition),
        resume_ticks: None,
        from_idle: true,
    });
    status.lock().unwrap().active = false;
    // `report_active_item` uses the same mocked Emby transport; supply the
    // expected successful responses so the test stays synchronous and hermetic.
    for body in ["", "{}", "", "{}", ""] {
        http.respond(200, body);
    }

    let settled = session.settle_idle_jump_on_restart(0);
    assert_eq!(settled, Some((slot_id, Some(transition))));
    let (settled_slot, settled_transition) = settled.unwrap();
    session.emit_track_changed(settled_slot, settled_transition);

    assert_eq!(session.current_idx, 1);
    assert!(status.lock().unwrap().active);
    assert!(session.run_lifecycle.jump_arm().is_idle());
    assert!(matches!(
        events.try_recv(),
        Ok(PlayerEvent::TrackChanged {
            slot_id: observed,
            transition: Some((42, 7)),
        }) if observed == slot_id
    ));
}

#[test]
fn idle_jump_to_removed_slot_clears_the_pending_transition() {
    let (mut session, _status, _events) = make_queue_session_for_pos_tests_with_events(0);
    let missing = QueueSlotId::from_raw(u64::MAX);
    let transition = crate::transition::Transition::new(42, 7, missing);
    session.run_lifecycle.arm_jump(ForcedJump {
        slot_id: missing,
        transition: Some(transition),
        resume_ticks: None,
        from_idle: true,
    });

    assert_eq!(session.settle_idle_jump_on_restart(0), None);

    assert!(session.run_lifecycle.jump_arm().is_idle());
}

#[test]
fn playlist_pos_updates_idle_queue_with_valid_mpv_position() {
    let (mut session, status, events, http) = make_queue_session_for_pos_tests_with_mock(0);
    session.pending_initial_playlist_layout = false;
    // Adoption reports the abandoned item stopped, resolves the new item via
    // PlaybackInfo, and starts it — all succeed instantly on the mock (plus
    // slack for any extra bookkeeping calls).
    http.respond(200, "");
    http.respond(200, "{}");
    http.respond(200, "");
    http.respond(200, "{}");
    http.respond(200, "");

    session.on_playlist_pos_changed(2, 0);

    assert_eq!(session.current_idx, 2);
    assert_eq!(status.lock().unwrap().current_idx, 2);
    // Nothing asked for this move, so mpv is authoritative for what is playing
    // now: the adoption has to be announced, or the owner and the UI keep
    // reporting the entry mpv left.
    let announced = events.try_iter().find_map(|event| match event {
        PlayerEvent::TrackChanged {
            slot_id,
            transition,
        } => Some((slot_id, transition)),
        _ => None,
    });
    assert_eq!(
        announced,
        Some((session.slot_id_at(2).unwrap(), None)),
        "an mpv-initiated move is announced as a natural track change"
    );
    // The abandoned item was actually reported stopped, not just left behind.
    assert!(
        http.requests()
            .iter()
            .any(|r| r.starts_with("POST /Sessions/Playing/Stopped")),
    );
}

#[test]
fn append_items_to_queue_extends_queue_without_moving_current_idx() {
    let (mut session, status) = make_queue_session_for_pos_tests(1);
    let appended = make_media_item("ep4");

    session.append_items_to_queue(owner_paired(vec![QueueItem::Emby(Box::new(
        appended.clone(),
    ))]));

    assert_eq!(session.queue_len(), 4);
    assert_eq!(session.current_idx, 1);
    let status = status.lock().unwrap();
    assert_eq!(status.current_idx, 1);
    assert_eq!(status.queue_len, 4);
    assert_eq!(
        session
            .queue
            .slots()
            .last()
            .map(|slot| slot.item.id().to_string()),
        Some(appended.id.clone())
    );
}

#[test]
fn appending_to_a_single_item_run_promotes_standalone_to_queue() {
    // A single-item submission starts a Standalone run; its natural EOF then
    // must advance to the appended item, not end the run (2026-12-07 report:
    // an ABS podcast episode played alone, enqueued a second item, and the
    // run still ended at the first item's EOF).
    let (mut session, _status) = make_queue_session_for_pos_tests(1);
    session.origin = PlaybackOrigin::Standalone;

    session.append_items_to_queue(owner_paired(vec![QueueItem::Emby(Box::new(
        make_media_item("ep4"),
    ))]));

    assert_eq!(session.origin, PlaybackOrigin::Queue);
}

#[test]
fn deferred_stop_keeps_the_slot_observed_at_end_file_not_the_one_now_at_that_index() {
    // The Queue+Quit end-file defers its Stopped emit
    // until the mpv Shutdown event. A QueueMove drained in between must not
    // change which occurrence the event names. `stop_slot` is the identity
    // captured when the stop was first observed; here it points at ep2 while
    // the ordinal it used to occupy now holds ep3's slot.
    let (mut session, _status, events) = make_queue_session_for_pos_tests_with_events(1);
    let observed = session.active_slot_id().expect("active slot at end-file");
    let displaced = session.slot_id_at(2).expect("slot at index 2");
    session.stop_slot = Some(observed); // captured in on_end_file's Queue+Quit path
    session.mark_reported(StopReport::Sent); // skip the reporter side effects
    let mut progress = noop_progress();

    // QueueMove drained between the end-file and the Shutdown event.
    assert!(session.queue.move_slot(observed, 2));
    assert_eq!(session.slot_id_at(1), Some(displaced));

    session.on_shutdown(&mut progress);

    let event = events.recv().unwrap();
    let PlayerEvent::Stopped { slot_id, .. } = event else {
        panic!("expected Stopped event");
    };
    assert_eq!(slot_id, Some(observed));
}

/// Regression for the spec scenario "Quit after a failed replacement": a
/// failed active-file replacement reports its one `Stopped` with the error
/// and parks the run; the user's quit must then not report the same run
/// identity a second time.
#[test]
fn quit_after_a_failed_active_file_replacement_sends_no_second_stopped() {
    let (mut session, _status, events, http) = make_queue_session_for_pos_tests_with_mock(0);
    // The submitted Audiobookshelf episodes fail preparation with no active
    // context (Unavailable); the outgoing item's stopped report needs the
    // mock response.
    http.respond(200, "");
    http.respond(200, "");
    let (ours, _peer) = std::os::unix::net::UnixStream::pair().expect("socket pair");
    let mpv =
        Mpv::for_test(crate::mpv_session::ipc::IpcSession::from_stream(ours).expect("session"));
    let mut progress = noop_progress();

    session.handle_command(
        PlayerCommand::SubmitQueue {
            items: owner_paired(vec![abs_item(), abs_item()]),
            start_idx: 0,
            start_position_secs: None,
        },
        &mpv,
        &mut progress,
    );

    let PlayerEvent::Stopped { error, .. } = events
        .try_recv()
        .expect("the failed replacement reports one Stopped")
    else {
        panic!("expected the failed replacement's Stopped");
    };
    assert!(
        error.is_some(),
        "a failed replacement's stop must carry the error"
    );

    // A stop request pins the quit (handle_stop_request's marker) before the
    // mpv Shutdown the user's quit produces; on_shutdown drives the deferred
    // emit on the same run identity.
    session.quit_at = Some(Instant::now());
    session.stop_slot = session.active_slot_id();
    session.stop_runtime = Some(0);
    session.on_shutdown(&mut progress);

    let repeat = events
        .try_iter()
        .filter(|event| matches!(event, PlayerEvent::Stopped { .. }))
        .count();
    assert_eq!(
        repeat, 0,
        "the quit must not report the ended run identity a second time"
    );
}

/// Contract: a queue replacement that carries a start position seeds the run's
/// status position from the carried seconds, not the item's stored ticks
/// (queue-handoff-and-take review P2): a take at 3600s must not briefly
/// report the stored 0 until the first playback observation.
#[test]
fn a_replace_with_a_start_position_seeds_the_status_position_from_the_carried_seconds() {
    let (mut session, status, _events, http) = make_queue_session_for_pos_tests_with_mock(0);
    // The outgoing item's stopped report is the one reporting call the
    // replacement makes before the new queue's start.
    http.respond(200, "");
    let (ours, _peer) = std::os::unix::net::UnixStream::pair().expect("socket pair");
    let mpv =
        Mpv::for_test(crate::mpv_session::ipc::IpcSession::from_stream(ours).expect("session"));
    let mut progress = noop_progress();

    session.handle_command(
        PlayerCommand::SubmitQueue {
            items: owner_paired(vec![
                QueueItem::Feed(make_feed_entry("feed-a", "Episode A")),
                QueueItem::Feed(make_feed_entry("feed-b", "Episode B")),
            ]),
            start_idx: 1,
            start_position_secs: Some(3600.0),
        },
        &mpv,
        &mut progress,
    );

    assert_eq!(
        status.lock().unwrap().position_ticks,
        3600 * TICKS_PER_SECOND,
        "the seeded status position is the carried position"
    );
}

#[test]
fn load_new_serde_roundtrip() {
    let cmd = PlayerCommand::LoadNew {
        url: "http://emby.local/Videos/ep1/stream".into(),
        start_pos: 0.0,
        item: Box::new(make_media_item("ep1")),
    };
    let json = serde_json::to_string(&cmd).unwrap();
    let decoded: PlayerCommand = serde_json::from_str(&json).unwrap();
    assert!(matches!(decoded, PlayerCommand::LoadNew { .. }));
}

#[test]
fn shutdown_stop_sets_timeout_without_changing_plain_stop() {
    let (event_tx, _event_rx) = mpsc::channel();
    let player = Player::new(
        String::new(),
        String::new(),
        false,
        false,
        false,
        false,
        SubtitlePrefs::default(),
        event_tx,
        None,
    );

    let (plain_tx, plain_rx) = mpsc::channel();
    *player.stop_tx.lock().unwrap() = Some(plain_tx);
    player.stop();
    plain_rx.recv_timeout(Duration::from_millis(50)).unwrap();
    assert!(player.shutdown_report_timeout.lock().unwrap().is_none());

    let (shutdown_tx, shutdown_rx) = mpsc::channel();
    *player.stop_tx.lock().unwrap() = Some(shutdown_tx);
    player.stop_for_shutdown(Duration::from_secs(7));
    shutdown_rx.recv_timeout(Duration::from_millis(50)).unwrap();
    assert_eq!(
        *player.shutdown_report_timeout.lock().unwrap(),
        Some(Duration::from_secs(7))
    );
}

#[test]
fn end_file_quit_uses_shutdown_aware_stop_report_context() {
    assert_eq!(
        end_file_stop_report_context(EndFileReason::Quit),
        StopReportContext::ShutdownAware
    );
    assert_eq!(
        end_file_stop_report_context(EndFileReason::Eof),
        StopReportContext::Ordinary
    );
}

#[test]
fn superseded_jump_end_file_is_dropped_without_a_pending_transition() {
    let slot_id = QueueSlotId::from_raw(2);
    // A settled jump keeps only its resume ticks; an in-flight one still
    // carries the transition marker waiting for its own end-file.
    let settled_resume = JumpArm::ResumeOnly {
        slot_id,
        resume_ticks: 42,
    };
    let in_flight = JumpArm::Pending(ForcedJump {
        slot_id,
        transition: Some(crate::transition::Transition::new(42, 1, slot_id)),
        resume_ticks: Some(42),
        from_idle: false,
    });

    assert!(is_superseded_jump_end_file(
        EndFileReason::Stop,
        JumpArm::Idle,
        false
    ));
    assert!(is_superseded_jump_end_file(
        EndFileReason::Redirect,
        JumpArm::Idle,
        false
    ));
    assert!(is_superseded_jump_end_file(
        EndFileReason::Stop,
        settled_resume,
        false
    ));
    assert!(!is_superseded_jump_end_file(
        EndFileReason::Stop,
        in_flight,
        false
    ));
    // A finished track (EOF/near-end/next-up) always advances.
    assert!(!is_superseded_jump_end_file(
        EndFileReason::Stop,
        JumpArm::Idle,
        true
    ));
    assert!(!is_superseded_jump_end_file(
        EndFileReason::Eof,
        JumpArm::Idle,
        false
    ));
}

#[test]
fn progress_guard_stop_and_join_bounded_when_thread_hangs() {
    let (stop_tx, _stop_rx) = mpsc::channel();
    let handle = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(5));
    });
    let mut guard = ProgressGuard {
        stop_tx,
        handle: Some(handle),
    };

    let started = std::time::Instant::now();
    // Small budget on purpose: the bound is enforced by recv_timeout, so any
    // budget proves boundedness; a small one keeps the test fast. The 5s hang
    // still exceeds the 1s assertion, so an unbounded-join regression fails
    // instead of passing slowly.
    guard.stop_and_join(Duration::from_millis(20));
    let elapsed = started.elapsed();

    assert!(
        elapsed < Duration::from_secs(1),
        "stop_and_join should return near its 20ms budget, took {elapsed:?}"
    );
    assert!(
        guard.handle.is_none(),
        "handle should be taken regardless of outcome"
    );
}

#[test]
fn progress_guard_stop_and_join_fast_when_thread_finishes_quickly() {
    let (stop_tx, _stop_rx) = mpsc::channel();
    let handle = std::thread::spawn(|| {});
    let mut guard = ProgressGuard {
        stop_tx,
        handle: Some(handle),
    };

    let started = std::time::Instant::now();
    guard.stop_and_join(Duration::from_secs(30));
    let elapsed = started.elapsed();

    assert!(
        elapsed < Duration::from_secs(1),
        "a thread that finishes immediately should not add latency, took {elapsed:?}"
    );
}

#[test]
fn player_join_or_timeout_does_not_wait_for_a_stuck_run() {
    let (event_tx, _event_rx) = mpsc::channel();
    let player = Player::new(
        String::new(),
        String::new(),
        false,
        false,
        false,
        false,
        SubtitlePrefs::default(),
        event_tx,
        None,
    );
    *player.thread_handle.lock().unwrap() = Some(std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(5));
    }));

    let started = Instant::now();
    // Small budget on purpose: the bound is a recv_timeout, so any budget
    // proves boundedness; a small one keeps the test fast. The 5s hang
    // still exceeds the 1s assertion, so an unbounded-join regression fails
    // instead of passing slowly.
    player.join_or_timeout(Duration::from_millis(20));

    assert!(
        started.elapsed() < Duration::from_secs(1),
        "player teardown exceeded its bound: {:?}",
        started.elapsed()
    );
}

#[test]
fn subtitle_stream_index_maps_to_mpv_subtitle_id() {
    let status = PlayerStatus {
        active: true,
        sub_tracks: vec![(1, "English".to_string(), false)],
        sub_track_stream_indexes: vec![(1, 2)],
        video_height: 1080,
        ..Default::default()
    };

    assert_eq!(status.subtitle_stream_index_to_mpv_id(2), Some(1));
    assert_eq!(status.subtitle_stream_index_to_mpv_id(-1), Some(0));
    assert_eq!(status.subtitle_stream_index_to_mpv_id(1), None);
}

// ── PlayerStatus::next_idx / previous_idx / toggle_to_reach ──────────────
// (issue #80: single source of truth for next/previous/toggle-play bounds
// and paused-state logic, replacing four near-identical copies.)

#[test]
fn standalone_natural_end_file_marks_status_inactive() {
    // Regression: a daemon's Standalone run reached natural EOF, reported
    // Stopped + mark_played to Emby, and idled — but the shared status
    // snapshot kept active=true at the final position. A client attaching
    // later inherited a "still playing, 1s left" now-playing panel, and
    // every StatusOnly broadcast kept replaying it.
    let (mut session, status, events, http) = make_queue_session_for_pos_tests_with_mock(0);
    session.origin = PlaybackOrigin::Standalone;
    status.lock().unwrap().position_ticks = RUNTIME - TICKS_PER_SECOND;
    // Script the Stopped + mark_played responses the EOF path will send.
    http.respond(200, "");
    http.respond(200, "");
    let mut progress = noop_progress();

    assert!(!session.on_end_file_standalone(EndFileReason::Eof, &mut progress));

    assert!(
        !status.lock().unwrap().active,
        "EOF must deactivate the status snapshot"
    );
    let PlayerEvent::Stopped { played, .. } = events.try_recv().unwrap() else {
        panic!("expected Stopped event");
    };
    assert!(played, "natural video EOF must surface as played");
}

/// A process exit after the run already reported its stop must not send a
/// second `Stopped`. In a standalone run the end-file EOF path reports
/// Stopped; if the child then exits (for example the user closes the mpv
/// window), the socket close must end the run without a duplicate error.
#[test]
fn process_exit_after_a_reported_stop_sends_no_second_stopped() {
    let (mut session, _status, events, http) = make_queue_session_for_pos_tests_with_mock(0);
    session.origin = PlaybackOrigin::Standalone;
    http.respond(200, "");
    http.respond(200, "");
    let mut progress = noop_progress();

    assert!(!session.on_end_file_standalone(EndFileReason::Eof, &mut progress));
    assert!(
        events.try_recv().is_ok(),
        "the EOF path reports one Stopped"
    );
    // The reporter session is gone, so the exit path makes no network calls.
    session.reporter.clear_session();

    assert!(session.on_mpv_error(&MpvFailure::ProcessExited, &mut progress));
    assert!(
        events.try_recv().is_err(),
        "a reported stop must not be followed by a second Stopped"
    );
}

/// Regression (2026-09-28 music queue): an active-file `JumpTo` left the status
/// mirror on the queue's first item, so the playing row kept its duration.
#[test]
fn active_file_jump_points_status_at_jumped_item() {
    let (mut session, status, _events, http) = make_queue_session_for_pos_tests_with_mock(0);
    let (first, target) = (
        session.slot_id_at(0).unwrap(),
        session.slot_id_at(1).unwrap(),
    );
    let target_item = mbv_emby_model::EmbyItem {
        runtime_ticks: 158 * TICKS_PER_SECOND,
        ..make_media_item("ep2")
    };
    session.queue = mbv_queue::ExecutionSequence::from_slot_items(
        vec![
            (first, QueueItem::Emby(Box::new(make_media_item("ep1")))),
            (target, QueueItem::Emby(Box::new(target_item))),
        ],
        Some(target),
    );
    session.current_idx = 1;
    for body in ["", "{}", "", "{}", ""] {
        http.respond(200, body);
    }

    session.report_jumped_item(0, &mut noop_progress());

    assert_eq!(status.lock().unwrap().runtime_ticks, 158 * TICKS_PER_SECOND);
}

// The run's own queue rebuild (an in-run `SubmitQueue` replacement) is not
// external drift: its `stop` and no-play loads move mpv's `playlist-count`
// while the run's queue copy still holds the outgoing queue, and reading
// that as drift deleted the copy's slots the plan was about to replace —
// after which every slot-addressed mpv operation (a `playlist-remove`, a
// jump's `playlist-pos`) addressed the wrong entry and the queue's removed
// items kept playing (local-daemon.log 2026-11-08T19:33:53, the GUI queue
// fix). The count-drift handler shares the transition gate
// `on_playlist_pos_changed` already reads.
#[test]
fn playlist_count_drift_is_suppressed_during_a_pending_queue_rebuild() {
    let (mut session, _status, events) = make_queue_session_for_pos_tests_with_events(0);
    while events.try_recv().is_ok() {}
    let before = session.queue_len();

    // The rebuild's window: the gate the submit arms holds the observation.
    session.pending_initial_playlist_layout = true;
    session.on_playlist_count_changed(before - 1);

    assert_eq!(session.queue_len(), before);
    assert!(
        events.try_recv().is_err(),
        "no desync reported while the gate holds"
    );

    // Outside the gate the same observation is external drift: the handler's
    // best-effort recovery runs and the owner learns of the desync.
    session.pending_initial_playlist_layout = false;

    session.on_playlist_count_changed(before - 1);

    assert_eq!(session.queue_len(), before - 1);
    assert!(matches!(
        events.try_recv(),
        Ok(PlayerEvent::QueueDesynced(_))
    ));
}

// The rebuild's own count sequence drains through the run-loop handler after
// the arming command returned: `stop` empties the playlist (0), the no-play
// loads raise it back to the copy's length (M). The gate must still be up for
// both — a gate disarmed inside the synchronous arming command (the old
// ordering) let the 0 drop delete every slot from the run copy and report a
// desync, which is the deleted-items-keep-playing symptom
// (local-daemon.log 2026-11-08T19:33:53). The first observed count equal to
// the copy's length is the rebuild's settle and disarms the gate; the copy
// and its identity → mpv-index map stay intact throughout.
#[test]
fn a_rebuilds_count_sequence_settles_the_gate_without_desync() {
    let (mut session, _status, events) = make_queue_session_for_pos_tests_with_events(2);
    while events.try_recv().is_ok() {}
    // The submit arms the gate and sets the copy to the new queue inside one
    // synchronous handler; the fixture's construction arms the same field the
    // arming command sets, with the copy already matching the plan.
    assert!(session.pending_initial_playlist_layout);
    let rebuilt = session.queue_len();

    // `stop`: the playlist empties before the loads land.
    session.on_playlist_count_changed(0);
    assert_eq!(session.queue_len(), rebuilt, "the stop's drop is not drift");
    // The loads land: the observed count settles at the copy's length.
    session.on_playlist_count_changed(rebuilt);
    assert_eq!(session.queue_len(), rebuilt);
    assert!(
        !session.pending_initial_playlist_layout,
        "the settle disarmed the gate"
    );
    assert!(
        events.try_recv().is_err(),
        "the rebuild's own sequence reported no desync"
    );
}
