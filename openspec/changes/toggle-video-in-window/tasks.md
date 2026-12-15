# Tasks

## 1. Ctrl Protocol and Remote Client (`mbv-ctrl`, `mbv-remote-player`)

- [x] 1.1 Add `CTRL_CAP_WINDOW_VIDEO_HANDOFF = "window-video-handoff"` in `crates/mbv-ctrl/src/protocol.rs` (re-exported in `lib.rs`) and `CtrlCmd::WindowVideoRouteSwitch { in_window: bool }` (`#[serde(rename = "window_video_route_switch")]`) in `crates/mbv-ctrl/src/commands.rs`, wired into `OwnerGate::OwnerOnly(OwnerGateRejection::WindowVideoRoute)` and `mutates_owner_queue() == false`. Extend `crates/mbv-ctrl/tests/ctrl/wire.rs` (pinned wire tag and round-trip contract for `WindowVideoRouteSwitch`) and `crates/mbv-ctrl/tests/ctrl/handshake.rs` (additive capability negotiation contract), bless `protocol/ctrl/v10/` conformance fixtures with `MBV_PROTOCOL_BLESS=1`, and verify with `make test PKG=mbv-ctrl`.
- [x] 1.2 Add `RemotePlayer::send_window_video_route_switch(&self, in_window: bool) -> bool` in `crates/mbv-remote-player/src/window_video.rs` and verify with `make checks PKG=mbv-remote-player`.

## 2. Player Host Tracking and Handoff Overrides (`mbv-player`)

- [x] 2.1 Track `current_is_window_host: Arc<AtomicBool>` on `Player` (`crates/mbv-player/src/controller.rs` and `submit.rs`), set from `route.is_some()` on cold start and exposed via `Player::current_run_is_window_host(&self) -> bool`. Verify with `make test PKG=mbv-player`.
- [x] 2.2 Add one-shot `HandoffOverrides { audio_id: Option<i64>, sub_id: Option<i64>, muted: bool }` on `RunInit` / `PlaybackRun` (`crates/mbv-player/src/submit.rs`, `runtime.rs`, `run/events/restart.rs`, `run/commands.rs`): apply `mute = yes` in `init_volume` when `muted` is true, and on the first file load consume `HandoffOverrides` to apply `aid` and `sid` (`"no"` for `Some(0)`, track id for `Some(id)`) in place of `auto_select_tracks`, leaving later slots on normal `auto_select_tracks`. Add a unit test in `crates/mbv-player/src/tests/` covering the one-shot track and mute override contract, and verify with `make test PKG=mbv-player`.

## 3. Owner Route Switch and Local Video Handoff (`mbv-daemon`)

- [x] 3.1 Advertise `CTRL_CAP_WINDOW_VIDEO_HANDOFF` in `DaemonHelloCaps` for the local Owner only (never packaged `mbvd`) in `crates/mbv-daemon/src/core_ctrl_spawn.rs`. Extend `crates/mbv-daemon/src/core_ctrl_spawn/tests.rs` to assert local-only advertisement and verify with `make test PKG=mbv-daemon`.
- [x] 3.2 Intercept `CtrlCmd::WindowVideoRouteSwitch { in_window }` in `crates/mbv-daemon/src/event_loop/control_events.rs` (logging a no-op warning in `control.rs` matching `SelectPlaybackOutput`) and implement local video handoff in `crates/mbv-daemon/src/output/handoff.rs`: validate connection eligibility, update `window_video_route` and `sync_player_route`, and when `PlaybackOutput::Local` has an active non-audio slot on the opposite host, capture `(slot, position_ticks, paused, audio_id, sub_id, muted, volume)`, stop the old run cleanly, and resume via `submit_queue_slots_for_replace` with `start_position_secs`, `HandoffOverrides`, and the captured volume as `initial_volume` (add an `initial_volume` parameter to `submit_queue_slots_for_replace` in `crates/mbv-daemon/src/core.rs`; existing callers pass `100`) (followed by `set_paused(true)` when paused). Add tests in `crates/mbv-daemon/src/tests/window_video_route.rs` covering (a) eligible switch updating route and handing off an active local video while preserving position/pause/tracks/volume/mute, (b) no interruption for stopped, audio-only (including `show_audio_window`), remote output, same-host, or passive `WindowVideoRouteOffer`, and (c) ineligible peer ignored; verify with `make test PKG=mbv-daemon`.

## 4. Settings Removal and Core Toggle (`mbv-ui-model`, `mbv-client-core`)

- [ ] 4.1 Remove `SettingKey::VideoInWindow` from `crates/mbv-ui-model/src/settings.rs`, `presentation.rs`, and `tests.rs` (keeping `Config::video_in_window` in `mbv-config`), and remove its arms from `crates/mbv-client-core/src/app/dispatch/settings.rs`. Verify with `make test PKG=mbv-ui-model`.
- [ ] 4.2 Add `App::video_in_window(&self) -> bool`, `App::window_video_route_available(&self) -> bool`, and `App::toggle_video_in_window(&mut self)` in `crates/mbv-client-core/src/app/state/window_video.rs`: flip and persist `config.video_in_window`, send `CtrlCmd::WindowVideoRouteSwitch { in_window }` when the Owner advertised `CTRL_CAP_WINDOW_VIDEO_HANDOFF`, and fall back to `sync_window_video_route_offer()` otherwise. Update `crates/mbv-client-core/tests/core_api/window_video_route.rs` to cover toggle persistence, switch command vs fallback, and passive reconnect offer unchanged; verify with `make test PKG=mbv-client-core`.

## 5. GUI Queue Header Toggle and Docs (`mbv-gui`, docs)

- [ ] 5.1 Project `video_in_window: Option<bool>` onto `GuiQueueSummary` (`crates/mbv-gui/src/bridge/frame/queue.rs` and its builder in `crates/mbv-gui/src/sections/`), add `QueueTargetId::ToggleVideoInWindow` (`crates/mbv-gui/src/bridge/layout.rs`), and dispatch its press in `crates/mbv-gui/src/leaves.rs` to `app.toggle_video_in_window()`. Verify with `make checks PKG=mbv-gui`.
- [ ] 5.2 Render the click-only video-in-window `BarSlot::Icon` in `QueueHeader` (`crates/mbv-gui/src/window/components/queue_header.rs`) between `filter` and `BarSlot::Speaker` whenever `summary.video_in_window` is `Some(enabled)`, with tone reflecting `enabled` and omitted when `None`. Add a headless component test covering shown-on, shown-off, and hidden-when-unavailable states, plus a pointer-act dispatch test in `crates/mbv-gui/tests/`; verify with `make test PKG=mbv-gui`.
- [ ] 5.3 Update `docs/architecture/gui-client.md` to document the Queue header video-in-window toggle and live handoff (replacing the Settings row reference). Verify with `make docs-links`.

## 6. Workspace Verification

- [ ] 6.1 Run `make format-check`, `make checks`, `make test`, `make docs-links`, and `make check-code-file-lines`, confirming all gates pass cleanly.
