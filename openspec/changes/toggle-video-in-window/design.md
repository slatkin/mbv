# Design

## Context

See `proposal.md` for motivation and scope.

Today, inline video (`[mpv] video_in_window`) is toggled in Settings (`SettingKey::VideoInWindow`). `App::sync_window_video_route_offer` sends `CtrlCmd::WindowVideoRouteOffer` or `CtrlCmd::WindowVideoRouteWithdraw` over the local Owner ctrl connection. `mbv-daemon` updates `CtrlClients.window_video_route` and `Player::set_window_route`, which `Player::cold_start_hosts` only consults when a *new* non-audio run starts. An active video run stays on its current host (`RunHost::Window` in-process `libmpv` with `vo=libmpv` + Wayland subsurface, or `RunHost::Child` external `mpv` child process) until it ends.

Because the two hosts are distinct mpv instances in different processes (ADR 0050), moving an active video between inline and external requires an Owner-coordinated stop-and-resume handoff of the active local video slot onto the new host. No new external dependencies are added.

## Goals / Non-Goals

**Goals:**
- Move the `[mpv] video_in_window` control out of Settings into a click-only Queue header toolbar toggle beside the Speaker control.
- Hand off an active local video run seamlessly between `RunHost::Window` and `RunHost::Child` when toggled, preserving slot, exact position (even below the 1% resume gate), paused state, audio/subtitle track selection (including explicit subtitles-off), volume, and mute.
- Keep `WindowVideoRouteOffer` / `WindowVideoRouteWithdraw` passive so launch, reconnect (including under stay-alive), and window close never interrupt an active run.
- Keep the ctrl protocol change strictly additive within `CTRL_PROTOCOL_VERSION` 10.

**Non-Goals:**
- Zero-frame-drop splicing between `libmpv` and an external `mpv` process (not possible across separate mpv instances without changing ADR 0050; a brief reopen/seek cut is expected).
- Adding a keyboard chord or `mbv-keybinds` action (the toggle is click-only; keyboard chords are slated for a separate overhaul).
- Non-Wayland desktop support (Linux/Wayland only).
- Playback speed preservation (`mbv-player` does not track or expose mpv playback speed in `PlayerStatus`).

## Decisions

### D1: Additive `CtrlCmd::WindowVideoRouteSwitch { in_window: bool }` under `CTRL_CAP_WINDOW_VIDEO_HANDOFF`

- **Choice**: Add a new `CtrlCmd::WindowVideoRouteSwitch { in_window: bool }` variant (`#[serde(rename = "window_video_route_switch")]`) gated by `CTRL_CAP_WINDOW_VIDEO_HANDOFF = "window-video-handoff"`, advertised only by the local Owner in `DaemonHelloCaps` (never by packaged `mbvd`). Keep `WindowVideoRouteOffer` and `WindowVideoRouteWithdraw` unchanged as unit variants.
- **Rationale**: `WindowVideoRouteOffer` and `WindowVideoRouteWithdraw` are unit variants on the wire; adding a field to them would break JSON wire compatibility and require a protocol-version bump. A separate additive command keeps v10 wire compatibility, makes route update + handoff atomic in one message, and preserves passive offer/withdraw semantics for startup, reconnect, and disconnect.
- **Owner gate**: `OwnerGate::OwnerOnly(OwnerGateRejection::WindowVideoRoute)` and `mutates_owner_queue() == false`, matching `WindowVideoRouteOffer`.
- **Fallback**: If a Client connects to an older local Owner that advertised `window-video-route` but not `window-video-handoff`, `App::toggle_video_in_window` falls back to `sync_window_video_route_offer()`.

### D2: Owner-side local video handoff in `mbv-daemon`

- **Choice**: Intercept `CtrlCmd::WindowVideoRouteSwitch { in_window }` in `crates/mbv-daemon/src/event_loop/control_events.rs` (beside `SelectPlaybackOutput` and `SwitchPlaybackOutput`, since it needs `&mut DaemonLoop`) and delegate to a helper in `crates/mbv-daemon/src/output/handoff.rs`.
- **Eligibility & route update**: Check the same connection eligibility as `set_window_video_route` / `clear_window_video_route` (local Unix Controller that advertised `window-video-route`). Ignore ineligible connections without changing route or playback. Update `clients.set_window_video_route(client_id)` when `in_window == true` or `clients.clear_window_video_route(client_id)` when `in_window == false`, then call `sync_player_route(&clients, &daemon.player)`.
- **Handoff guard**: Trigger live handoff only when *all* hold:
  1. `matches!(daemon.owner.output, PlaybackOutput::Local)`
  2. `PlayerStatus.active == true`
  3. The active slot is not audio-only (`!slot.is_audio()`, which also excludes audio played with `show_audio_window = true`)
  4. `daemon.player.current_run_is_window_host() != in_window` (no-op if the active run is already on the requested host)
- **Sequence**:
  1. Capture `LocalVideoHandoff`: `slot`, `position_ticks`, `paused`, `audio_id` (`(status.audio_id > 0).then_some(status.audio_id)`), `sub_id` (`Some(status.sub_id)` — where `0` means subtitles explicitly off), `muted` (`status.muted`), and `volume` (`status.volume`, the perceptual 0–`volume_max` value that `init_volume` takes).
  2. Stop the current local run (`daemon.player.stop()` and wait briefly for teardown ack if needed so the old `libmpv` core or external `mpv` window exits cleanly before the new host starts).
  3. Record `position_ticks` on the slot and call `submit_queue_slots_for_replace` with `start_position_secs = Some(position_ticks as f64 / 10_000_000.0)`, the one-shot `HandoffOverrides { audio_id, sub_id, muted }`, and `initial_volume = volume`. `submit_queue_slots_for_replace` passes a fixed `100` to `Player::submit_queue_slots` today (`core.rs`), and `init_volume` writes that value to mpv on cold start, so give it an `initial_volume` parameter (existing callers keep `100`).
  4. If `paused`, call `daemon.player.set_paused(true)` (matching `continue_slot_on_local`).
  5. Pass no start position for an item that always starts from the beginning (a Twitch stream, an audio track, a Subsonic track): a live stream cannot seek to an elapsed time (PR 1139 review finding 3). Everything else keeps the captured position, which is what bypasses the resume-threshold gate.
  6. Record the submission in `DaemonPlayerOwner::pending_window_handoff` (`generation`, `slot`, `overrides`, `paused`), and use it in the capture while the run reports nothing of its own (PR 1139 review finding 1). A switch before the run's first frame then carries the tracks and pause the previous switch asked for, and takes the position from the slot's stored progress rather than the seed. The record names the slot its switch started, and a `TrackChanged` naming another slot drops it, because an in-run advance or jump bumps no run generation: an advance would otherwise hand the departed item's selection and pause to the item that replaced it (PR 1139 review).
  7. When a withdrawal drops a core request the holder has not answered (`WindowVideoRoute::withdraw`), send `CtrlEvent::WindowVideoCoreStop { run }` to that holder, so the window ends the core it is making instead of holding it with no owner (PR 1139 review finding 4).
- **Alternatives considered**: Putting handoff logic in `control.rs` — rejected because `CtrlContext` does not hold `DaemonLoop` (`owner.output`, `owner.core`, `shared_queue`, `client`), which is the same reason output switches live in `event_loop/control_events.rs`.

### D3: Host tracking and one-shot handoff overrides in `mbv-player`

- **Choice**:
  - Track `current_is_window_host: Arc<AtomicBool>` on `Player` (mirroring `current_is_headless`), set on cold start from `route.is_some()` and exposed via `Player::current_run_is_window_host(&self) -> bool`.
  - Add a small `HandoffTrackOverrides` struct (`audio_id: Option<i64>`, `sub_id: Option<i64>`, `muted: bool`) passed optionally into `Player::submit_queue_slots_with_handoff` (or stored on `RunInit` / `PlaybackRun`).
  - On cold start: `init_volume` writes `mute` only for a run on the window host or a hand-off, and writes the outgoing run's mute there, in both directions (the window's `mpv` outlives a run, so an override-free run must clear a mute an earlier one set). A run on the Owner's own fresh child writes no mute: a write there replaces a `mute=yes` the user's `mpv.conf` sets under `use_mpv_config` (PR 1139 review finding 5). Its observed `mute` property decides the status instead.
  - Track `run_observed: Arc<AtomicBool>` on `Player`, cleared by every submission (including the in-place replacement that reuses a live run) and by the run whenever it clears `tracks_initialized` (`await_track_selection`: a queue advance, a jump, a parked load, a submitted queue), and set by the run's first file load. The Owner reads it before it hands the run's tracks and pause over: a submission seeds the status with the previous run's track ids and `paused = false`, so a switch inside that window carries the hand-off it was submitted with instead (PR 1139 review finding 1).
  - On the first file load (`FileLoaded` / `PlaybackRestart` where `auto_select_tracks` runs): if `HandoffTrackOverrides` is present and names a track (`HandoffOverrides::names_tracks`), take it (`Option::take`) and apply `aid` (when `Some(id)`) and `sid` (`"no"` when `Some(0)`, `id` when `Some(id)`) instead of running `auto_select_tracks`. A hand-off that names no track — a switch before the run reported, with no pending record — runs `auto_select_tracks` like any other load, and the overrides stay for their mute and volume instead. Subsequent slots in the queue use normal `auto_select_tracks`.
  - Report mpv's `mute` property transition as the additive `PlayerEvent::MutedChanged(bool)`, beside `PausedChanged`: the same immediate event relay and progress report. A Client's mirror of the owner's status then carries a mute change as it happens instead of at the next `StatusOnly` broadcast (`daemon_broadcast_ms`, 500 ms by default), so the mute reconcile never decides with a mute the run has already left (PR 1139 review).
- **Rationale**: Keeps `PlayerCommand` and normal playback paths untouched while ensuring mid-run track overrides and mute state survive the host swap without leaking to later queue items.

### D4: Remove `SettingKey::VideoInWindow` and add `App::toggle_video_in_window`

- **Choice**:
  - Remove `SettingKey::VideoInWindow` from `crates/mbv-ui-model/src/settings.rs` and `presentation.rs`, and remove its arms from `crates/mbv-client-core/src/app/dispatch/settings.rs`.
  - Keep `Config::video_in_window` in `crates/mbv-config` (`[mpv] video_in_window`) for TOML load/save persistence.
  - Add `App::video_in_window(&self) -> bool`, `App::window_video_route_available(&self) -> bool`, and `App::toggle_video_in_window(&mut self)` on `mbv-client-core`. `toggle_video_in_window` flips `config.video_in_window`, saves config, updates `window_video_route_offered`, and sends `CtrlCmd::WindowVideoRouteSwitch { in_window }` (or falls back to `sync_window_video_route_offer()`).
  - Passive sync (`set_window_video_route_offer`, connect/reconnect) continues calling `sync_window_video_route_offer()` (which sends `WindowVideoRouteOffer` / `WindowVideoRouteWithdraw`).

### D5: Queue header toggle in `mbv-gui`

- **Choice**:
  - Extend `GuiQueueSummary` (in `crates/mbv-gui/src/bridge/frame/queue.rs`) with `video_in_window: Option<bool>` (`None` when `window_video_route_available()` is false, `Some(enabled)` when supported).
  - Add `QueueTargetId::ToggleVideoInWindow` (in `crates/mbv-gui/src/bridge/layout.rs`) and dispatch its `Press` in the Queue leaf (`crates/mbv-gui/src/leaves.rs` / `gui_core`) to `app.toggle_video_in_window()`.
  - In `QueueHeader` (`crates/mbv-gui/src/window/components/queue_header.rs`), when `summary.video_in_window` is `Some(enabled)`, insert a `BarSlot::Icon(BarIcon { ... })` in `trail` between `filter` and `BarSlot::Speaker`, using `ControlGlyph::MonitorPlay` with active/resting tone reflecting `enabled` (matching `IconButtonLook::QueueHeader` and `IconButtonTone::Accent` vs `Look`).
  - No keyboard chord, no `mbv-keybinds` entry, no router gate.

## Risks / Trade-offs

- **[Rapid double-toggle teardown race]** → Stopping the old run before starting the new host prevents two `libmpv` cores or an overlapping `WindowVideoCoreRequest` from racing; `VideoRoute` also handles a new run cleanly once the prior core exits.
- **[Brief rebuffer on remote streams]** → Because `RunHost::Window` and `RunHost::Child` are separate mpv instances, remote Emby/Feed/Twitch streams reopen and seek to `start_position_secs`. Acceptable trade-off of ADR 0050's two-host architecture.
- **[Spurious Emby/ABS stop-then-start report]** → Stopping the old run and starting a new one produces a standard stop/start cycle at the exact captured position, matching existing local-to-remote output handoff behavior; consume-on-finish only fires on EOF, never on stop, so the item is not consumed.

## Related

This is the list `openspec/specs/window-video-route/spec.md` carries in its `## Related` section once this delta is synced. A delta spec carries no `## Related` section (`openspec validate` rejects one), so the list lives here until archive. The paths are relative to this file; at archive the four sibling spec links become `../<spec>/spec.md`.

- [ADR 0032: mpv Runs in a Child Process](../../../docs/adr/0032-mpv-runs-in-a-child-process.md)
- [ADR 0039: The GUI Client Renders With Dioxus Native on Blitz](../../../docs/adr/0039-gui-client-renders-with-dioxus-native-on-blitz.md)
- [ADR 0042: The Client Core Names No Client](../../../docs/adr/0042-the-client-core-names-no-client.md)
- [ADR 0050: The GUI Window Can Host a Video Playback Run](../../../docs/adr/0050-the-gui-window-can-host-a-video-playback-run.md)
- [Window video route](../../../CONTEXT.md#window-video-route)
- [Playback output](../../../CONTEXT.md#playback-output)
- [Playback run](../../../CONTEXT.md#playback-run)
- [Player owner](../../../CONTEXT.md#player-owner)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Client core](../../../CONTEXT.md#client-core)
- [ctrl-protocol](specs/ctrl-protocol/spec.md)
- [gui-queue-chooser](specs/gui-queue-chooser/spec.md)
- [gui-settings-screen](specs/gui-settings-screen/spec.md)
- [owner-playback-output](../../../openspec/specs/owner-playback-output/spec.md)
- [22 The mpv child never outlives the Owner process and never serves two runs](../../../docs/invariants/22-mpv-child-never-outlives-the-owner.md)
- [25 The observed active slot is the slot the output plays](../../../docs/invariants/25-observed-active-slot-follows-the-output.md)
- [36 Start slot follows the run](../../../docs/invariants/36-start-slot-follows-the-run.md)
- [44 A submitted run reports nothing until it loads its file](../../../docs/invariants/44-a-submitted-run-reports-nothing-yet.md)
