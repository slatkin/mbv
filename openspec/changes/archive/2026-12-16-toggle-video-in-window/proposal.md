# Proposal

## Why

Switching between inline video (the GUI window's Window video route) and an external `mpv` window currently requires digging into Settings (`Mpv -> Video in window`) and only takes effect on the *next* video run. Moving this control to a Queue header toolbar toggle with live playback handoff makes switching between inline and external video immediate and frictionless.

## What Changes

- **Queue header toggle**: Add a click-only video-in-window toggle icon button to the Queue header (`QueueHeader`), on the trailing edge beside the Speaker control. It toggles and persists `[mpv] video_in_window`, shows on Linux/Wayland when the compositor supports the window video route (hidden when the probe fails), and carries no keyboard chord.
- **Remove from Settings**: Remove the `Video in window` row (`SettingKey::VideoInWindow`) from the Settings screen's `Mpv` section. Settings stays for long-term configuration; `[mpv] video_in_window` remains persisted in `config.toml` for the toolbar toggle.
- **Additive ctrl command for live handoff**: Add `CtrlCmd::WindowVideoRouteSwitch { in_window: bool }` gated by a new additive capability `window-video-handoff` (`CTRL_CAP_WINDOW_VIDEO_HANDOFF`) with no protocol-version bump. Existing `WindowVideoRouteOffer` and `WindowVideoRouteWithdraw` remain passive (used on startup, reconnect, and window close so reopening `mbv` never yanks a live external `mpv` window).
- **Seamless local video handoff**: When the Owner receives `WindowVideoRouteSwitch { in_window }` and `PlaybackOutput::Local` has an active local video run on the opposite host (`RunHost::Window` vs `RunHost::Child`), the Owner updates the route, captures live playback state (active slot, exact position bypassing the 1% resume gate, paused state, selected audio/subtitle tracks including explicit subtitles-off, and volume/mute), stops the current run, and resumes the slot on the new host with that state restored. Stopped, audio-only, Cast, and Emby Session playback are not interrupted.

## Capabilities

### New Capabilities

- `window-video-route`: Queue header toggle for `[mpv] video_in_window` and live local video handoff between the GUI window's `libmpv` host and the Owner's external `mpv` child, preserving playback state without interrupting non-video or remote playback.

### Modified Capabilities

- `ctrl-protocol`: Add the additive `WindowVideoRouteSwitch { in_window: bool }` command and `window-video-handoff` capability without bumping `CTRL_PROTOCOL_VERSION`.
- `gui-queue-chooser`: Allow the Queue header's trailing edge to carry the video-in-window toggle alongside the filter and Speaker controls.
- `gui-settings-screen`: Remove `Video in window` from the Settings screen's `Mpv` section while keeping `[mpv] video_in_window` persisted in `config.toml`.

## Impact

- **`crates/mbv-ctrl`**: New `CtrlCmd::WindowVideoRouteSwitch`, `CTRL_CAP_WINDOW_VIDEO_HANDOFF`, handshake/wire tests, and `protocol/ctrl/v10/` schema/fixture bless.
- **`crates/mbv-remote-player`**: New `send_window_video_route_switch(in_window: bool)` helper.
- **`crates/mbv-player`**: Track current `RunHost` kind (`Window` vs `Child`), accept one-shot handoff overrides (`audio_id`, `sub_id`, `muted`) on cold start, and support clean stop-and-replace handoff.
- **`crates/mbv-daemon`**: Advertise `window-video-handoff` on the local Owner, handle `CtrlCmd::WindowVideoRouteSwitch` in `event_loop/control_events.rs`, and perform local video handoff via `handoff.rs`.
- **`crates/mbv-ui-model` & `crates/mbv-client-core`**: Remove `SettingKey::VideoInWindow`; add `App::toggle_video_in_window()` and read accessors for `video_in_window` and route availability.
- **`crates/mbv-gui`**: Project toggle state into `QueueHeader`, add `QueueTargetId::ToggleVideoInWindow` click handling, and paint the toggle icon button beside `Speaker`.
