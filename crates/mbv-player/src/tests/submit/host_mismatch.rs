//! The reuse path's host check (change `toggle-video-in-window`, design D3):
//! a run keeps the host it started on until it ends, so a submission that
//! wants the other host cold-starts there with `host_mismatch` instead of
//! reusing a live or parked run on the host it no longer plays on.

use super::*;

/// The stub for one host mismatch direction: a live run hosted per
/// `window_hosted`, the Owner holding `route`, and the stub's stop and command
/// channels.
fn host_mismatch_stub(
    window_hosted: bool,
    route: Option<WindowRoute>,
) -> (
    Player,
    Option<mpsc::Receiver<()>>,
    Option<mpsc::Receiver<PlayerCommand>>,
) {
    let (player, stop_rx, cmd_rx) = submit_stub_player(StopState::Armed, Commands::Spy);
    player.current_is_headless.store(false, Ordering::Relaxed);
    player
        .current_is_window_host
        .store(window_hosted, Ordering::Relaxed);
    player.set_window_route(route);
    (player, stop_rx, cmd_rx)
}

/// The one decision event a host-mismatch submission logs: a video slot,
/// submitted with the headless class the stub run already has.
fn submit_one_video(player: &Player) -> String {
    let lines = mbv_core::applog::test_support::capture_log_lines(|| {
        let accepted = player.submit_queue_slots(
            vec![ExecSlot {
                slot_id: QueueSlotId::from_raw(1),
                item: QueueItem::Emby(Box::new(make_media_item("mismatch"))),
            }],
            0,
            None,
            None,
            false,
            100,
        );
        assert!(accepted, "the submission is accepted");
    });
    let decisions: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("event=player.submit."))
        .collect();
    assert_eq!(
        decisions.len(),
        1,
        "exactly one decision event per submission: {lines:?}"
    );
    decisions[0].clone()
}

/// The decision a host mismatch must log: a cold start naming its reason, and
/// no command into the run on the opposite host — the stub's command spy stays
/// empty because a cold start sends nothing into the old run.
fn assert_cold_start_on_host_mismatch(
    decision: &str,
    cmd_rx: Option<mpsc::Receiver<PlayerCommand>>,
) {
    assert!(
        decision.contains("event=player.submit.cold_started")
            && decision.contains("reason=host_mismatch"),
        "cold start with the host mismatch reason: {decision}"
    );
    assert!(
        cmd_rx
            .expect("the stub installed the command spy")
            .try_recv()
            .is_err(),
        "the opposite-host run receives no command"
    );
}

/// A run keeps its host until it ends (design D3): a submission the withdrawn
/// route no longer hosts in the window cold-starts on the run's own `mpv` child
/// instead of reusing the window-hosted run.
#[test]
fn a_window_hosted_run_cold_starts_on_the_child_once_the_route_is_withdrawn() {
    let (player, stop_rx, cmd_rx) = host_mismatch_stub(true, None);

    let decision = submit_one_video(&player);

    assert_cold_start_on_host_mismatch(&decision, cmd_rx);
    assert!(
        stop_rx.expect("the stub armed stop_tx").try_recv().is_ok(),
        "the host mismatch stops the old run"
    );
}

/// The mirror: a run on the player's own child cold-starts on the window when
/// the Owner holds a live route for the video, so a later run plays its picture
/// in the window instead of the run staying on the child.
#[test]
fn a_child_hosted_run_cold_starts_on_the_window_once_the_route_is_held() {
    let (player, _stop_rx, cmd_rx) = host_mismatch_stub(false, Some(WindowRoute::new(|_, _| None)));

    let decision = submit_one_video(&player);

    assert_cold_start_on_host_mismatch(&decision, cmd_rx);
}
