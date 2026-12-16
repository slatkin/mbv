# Invariant 22 — The mpv child never outlives the Owner process and never serves two runs

## The invariant

1. One `mpv` child process serves exactly one Playback run at a time. A later
   submission of the same run may reuse the live child; a later run never
   does. Two live runs never share one child.
2. The child never outlives the Owner process. When the run ends, or when the
   Owner process dies, the child exits.

## Why it matters

An mpv child holds the audio device and its IPC socket. An orphan child can
keep the audio device busy after a crash, or answer a later run on a stale
socket. Nothing in the type system prevents this: `std::process::Child` has no
`Drop`, so a forgotten child either stays alive (mpv runs with `--idle=yes`)
or becomes a zombie. The property holds only because every start and every
stop goes through the code below.

## How the code maintains it today

- `Mpv` (`crates/mbv-player/src/mpv_session.rs`) owns the `Child` in its
  `_child` field. The session lives exactly as long as the run, so the child
  does too. `Child::drop` (`crates/mbv-player/src/mpv_session/spawn.rs`)
  kills and reaps the process.
- `start_process` (`mpv_session/spawn.rs`) sets `PR_SET_PDEATHSIG` to
  `SIGKILL` in `pre_exec`. The kernel sends `SIGKILL` to the child when the
  thread that started it ends. An Owner crash cannot leave an mpv child.
- One long-lived `Spawner` thread (`mpv_session/spawn.rs`), owned by the
  player controller (`controller.rs`), starts every child. `pre_warm` and the
  on-demand start in `run_player_thread` both use it. This thread outlives
  every run, so `PR_SET_PDEATHSIG` cannot fire early on a short-lived caller
  thread.
- A submission either goes into the live run or starts a new one, and the
  choice never doubles up the child. `Controller::submit_queue_slots`
  (`submit.rs`) reuses the live run through `submit_into_live_run` when a run
  exists, the headless class matches, no stop was requested (`stop_tx` is
  `Some`), and `run_exited` is unset; the run then takes the submission
  (`PlayerCommand::SubmitQueue`, `run/commands.rs`). The reported playback
  state does not decide this, so an idle or parked run keeps its child. Every
  failed check falls back to the cold start, which calls `stop()` and `join()`
  before it spawns, so the old child is gone before the new one starts.
- `prepare_ipc_socket` (`runtime.rs`) removes a stale socket before each
  spawn. `submit.rs` takes the pre-warmed session once
  (`pre_warmed_mpv.take()`), so no child serves two runs.

## Where it currently fails

No known violation. Known limits:

- `PR_SET_PDEATHSIG` is Linux-specific. On another platform the child relies
  on `Drop` alone.
- `Child::drop` kills and reaps without a `quit`. The exit is not graceful
  when the run's shutdown grace period has not already passed.
- The one-pre-warmed-instance rule is a convention in `submit.rs`, not a type.
  A later call site that clones a session or keeps the pre-warm would break
  it.
- The reuse decision is a check-then-send, not a handshake. `run_exited` (set
  in `PlaybackRun::run` before `drop(mpv)`) narrows the teardown window to one
  loop pass, but a submission accepted in the pass where the loop exits is
  lost ([invariant 24](24-run-ends-when-nothing-can-play.md) names that
  residual window). It never leaves a second child: the next submission
  reads `run_exited` set, cold-starts, and joins the exited run first.

## The window video route

A run on the window video route has no mpv child of the Owner. The GUI
process makes one mpv core per run in the window, and that core ends with
its run ([ADR 0050](../adr/0050-the-gui-window-can-host-a-video-playback-run.md)).
The Owner keeps no handle to it, and the child-process rules above do not
apply to it.

The mechanism differs from a child's, so the property needs its own statement.
A child dies from `Child::drop` whatever ended the run. A window's core owns no
process on this side, so it exits only when something tells it to:
`PlaybackRun::run` calls `Mpv::end_host` before `drop(mpv)`, and that sends
`quit` when the host outlives the run (`RunHost::outlives_the_run`). Every end
path passes that one line, a panic included, because it sits after the loop's
`catch_unwind`; the window's own close ends the core as well. What does **not**
end it is the socket closing: the core runs with `--input-ipc-server` and
`--idle=yes`, so a session that closed without a `quit` left the core, its GL
context and its render thread alive with the run's last frame still in the
stage.

Known limits:

- A start whose socket connect fails after the window answered `ready` leaves a
  core the Owner can no longer address: the protocol has no release event. The
  window ends it at its next run start, or on close.
- One end path has no run to carry it: a core request the Owner withdraws before
  the window answers. `WindowVideoRoute::withdraw`
  (`crates/mbv-daemon/src/window_video.rs`) sends `CtrlEvent::WindowVideoCoreStop`
  to its holder there, and the Client stops its window's video route for that run
  only (`App::withdraw_window_video_core_request`). A holder whose connection
  closed first cannot be told; its core dies with that process.
- The window's `quit` is queued and not acknowledged. A wedged core swallows
  it, and the window's main thread waits on that core's worker without a bound.
