# Invariant 42 — The GUI's mute is applied to the owner that plays

**Scope:** the Client's mute (`App::mute_on`) against the shown Player owner's own report: the
status-adoption sites in `crates/mbv-client-core/src/app/dispatch/session/player_event.rs` and
`crates/mbv-client-core/src/app/dispatch/queue/queue_op.rs`. Landed by a user report: the GUI showed
muted, a stop and play played audibly, and playing an album into the running queue was silent.

## The invariant

When the shown Player owner reports a mute that disagrees with the Client's `mute_on`, the Client
SHALL send `SetMute(mute_on)` to that owner, once per run generation. A Client that shows muted
never leaves an owner audible, and a Client that shows unmuted never leaves one silent.

## Why it matters

The post-play `SetMute` alone does not hold. A queue replacement that cold-starts the owner stops
and joins the old run, so the command races the teardown and is dropped: the fresh `mpv` comes up
unmuted while the GUI still shows muted. The owner then reports `active` with `muted: false`, and
without a reconcile nothing ever corrects it — the GUI and the speaker disagree until the user
notices. The mirror case is just as bad: a stale mute carried into the next play silenced a packaged
`mbvd` for an album, with the position advancing and the log clean, which read as "playing with no
sound".

## How the code upholds it today

- `App::push_mute_to_owner`
  (`crates/mbv-client-core/src/app/state/playback_target/local.rs`) is the one
  code path that sends `SetMute(mute_on)` to an owner. `App::reconcile_owner_mute`
  calls it. Its memo and once-per-generation rule are unchanged. The post-play
  pushes call it too: `play_items_routed`, `play_series_continuation`,
  `play_single_item`, `submit_queue_item`, `start_pending_queue_playback`, and
  `play_subsonic_music`. The `m` key and the remote-sent mute and toggle arms in
  `ws_event.rs` call it as well.
- The post-play push stays. A cold start can drop it. The reconcile runs only
  after the owner's first active status. `start_pending_queue_playback` targets
  the playing queue's owner; the reconcile checks the active link only.
- `App::reconcile_owner_mute` runs at every adoption of the shown owner's status. It pushes only
  when the owner's report disagrees, and only for the active link, so a background owner's mirror
  never takes a command meant for the shown one.
- `App::mute_reconcile` remembers `(sequence_generation, wanted)`: one push per run generation. A
  report that still carries the old state never becomes a per-snapshot command storm, and a later
  user mute or unmute moves `mute_on` first, so the next report agrees and sends nothing.
- The mute is pushed at the owner rather than seeded into the run, because a remote owner's
  submission does not carry the Client's audio state (`mbv-remote-player` drops the volume seed
  today), so only the ctrl command reaches a packaged `mbvd`.
- A run's mute change reaches the Client's mirror of that owner's status as it happens: the run
  loop emits `PlayerEvent::MutedChanged` on mpv's `mute` property change
  (`crates/mbv-player/src/run/run_loop.rs`), the Owner relays it, and `mbv-remote-player`'s read
  loop writes it into the mirror beside `PausedChanged`. Without it the mirror moved only on the
  periodic status broadcast (`daemon_broadcast_ms`, 500 ms by default), so a window video route
  switch taken inside that window decided with the mute the run had already left.
- `App::arm_handoff_mute_adoption` (`crates/mbv-client-core/src/app/state/window_video.rs`) is the
  one place the Client takes a mute it did not ask for. A window video route switch carries the
  outgoing run's mute to the replacement run, and that mute may come from an `mpv` window or from
  an Emby remote that reached the Owner directly — neither passes through `mute_on`. The switch
  arms the run generation it was sent from, and `App::reconcile_owner_mute` then answers the
  replacement run's report by adopting its mute and pushing nothing, so this invariant's push never
  undoes the mute the switch has to preserve. The adopted value is the run's own report rather than
  `mute_on`: that preference is the Client's own, so a mute the GUI never asked for would be pushed
  back over. Nothing plays means nothing is handed off, so nothing is armed; nor is anything armed
  for a local audio slot, which a switch hands nothing off for.
- `App::disarm_handoff_mute_adoption` ends the armed adoption whenever the user asks for a mute of
  their own: the `m` key (`toggle_command_mute`) and the remote-sent `SetMute` and `ToggleMute` arms
  of `ws_event.rs`. That mute is newer than the switch, so the replacement run's report must not
  answer it.

## Where it still fails

- An owner that reports no status at all gets no reconcile; the post-play command is all it has.
- Two Clients attached to one owner with different mute states still fight, one push per generation
  each.
- A switch the Owner refuses (a slot it cannot start, a player rejection) and a switch on a run that
  already plays on the requested host answer the Client nothing, so the adoption those arm stays
  armed until the next run reports or the user asks for a mute. The next run the user starts is then
  adopted rather than corrected once. The Client cannot tell those cases apart without the Owner
  answering the switch.
- The Owner carries the mute it read from the run's status, so a change the run has not reported
  yet is carried as the older value; the Client's adoption makes the two agree rather than fixing
  the value the run starts with. Reading the live `mpv` property at capture time needs a query the
  Owner has no seam for: the `mpv` handle lives in the player thread
  (`crates/mbv-player/src/submit/player_thread.rs`) and the Owner only sees `PlayerStatus`.
- The memo lives in the Client process, so a Client restart repeats the push once per run — correct,
  but it means the log carries one extra `SetMute` after every restart with a muted GUI.
