# Invariant 44 — A submitted run reports nothing until it loads its file

**Scope:** the playback status a submission seeds (`PlayerStatus::seed_from_item`,
`crates/mbv-ctrl/src/player.rs`) against what the run observes once it starts: the track ids,
`paused`, and `position_ticks` every reader treats as the run's own report. Landed by the PR 1139
review of change `toggle-video-in-window`, where a window video route switch read that seed as an
observation.

## The invariant

A submission's status seed SHALL NOT be read as the run's own observation. Between the submission
and the run's first file load, the seeded `audio_id` and `sub_id` still name the previous run's
tracks, `paused` is `false` whatever the previous pause was, and `position_ticks` is the item's
stored progress rather than anything this run played. A reader that hands those values to another
host, another output, or the user SHALL take them from the run's pending hand-off instead, and
SHALL take the position from the slot's own stored progress.

## Why it matters

The seed exists so the UI shows the right title and position the instant a submission lands,
without waiting for mpv. The same fields drive real decisions. A host switch during the seed
window carried the previous item's track ids into the replacement run (forcing another file's
`aid`, or subtitles off with `sid = 0` and skipping `auto_select_tracks` entirely), dropped a
pause the earlier switch asked for, and wrote the stale seed position back over newer progress the
Emby server had reported. Two toggles within the first second of playback reach it.

## How the code upholds it today

- `Player::run_observed` (`crates/mbv-player/src/controller.rs`) is `false` from every
  `submit_queue_slots_with_handoff` (`crates/mbv-player/src/submit.rs`, where the seed is written)
  and becomes `true` in `PlaybackRun::init_tracks_once`
  (`crates/mbv-player/src/run/events/restart.rs`), which is the first file load and the moment
  the run's own track selection exists.
- `local_video_handoff` (`crates/mbv-daemon/src/output/handoff.rs`) reads the run's status only
  while `run_observed`. Otherwise it carries `DaemonPlayerOwner::pending_window_handoff`, the
  record `continue_slot_on_fresh_run` wrote for the run the switch is replacing: its one-shot
  track overrides and its pause. The record carries the run generation it belongs to, so a later
  submission makes it inapplicable (`pending_handoff` compares generations).
- `unplayed_playback` takes the position from the slot's stored progress while the run reports
  none. The status seed and that progress agree at the submission, and diverge only when newer
  progress arrives — the case the seed loses.
- Mute is the exception and stays read from the status: `init_volume` writes it before any load,
  so it is the `mpv` instance's own state rather than the previous run's
  ([invariant 42](42-the-gui-mute-is-applied-to-the-owner-that-plays.md) covers the mute itself).
- Guard tests: `a_switch_before_the_run_reports_carries_the_pending_handoff`
  (`crates/mbv-daemon/src/tests/window_video_route.rs`) drives a second switch inside the seed
  window with a stale `aid`/`sid` in the status and newer slot progress, and asserts the pending
  selection, the pause, and the stored position; `the_capture_carries_the_runs_position_pause_tracks_volume_and_mute`
  in the same file pins the observed path.

## Where it currently fails

- `capture_local_handoff` for the other outputs (a Cast receiver, an Emby Session) still reads the
  status without asking `run_observed`. Their hand-offs record the captured position on the slot
  the same way, so a selection inside the seed window can write the seed position back there too.
  Not fixed with this invariant: the window video route switch was the reported path.
- `run_observed` is one flag for tracks, pause, and position. The observations arrive at slightly
  different moments (the pause and position properties as soon as mpv reports, the track
  selection on the first file load), so the window between them is treated as unobserved even
  where a pause is already known. That errs toward the pending record, which is the safer side.
- The seed's track ids stay in `PlayerStatus` between runs, so every status reader that is not a
  hand-off (the track chips, the status indicator) shows the previous item's languages until the
  new run loads. That is presentation drift, not a playback decision, and it predates this
  invariant.
