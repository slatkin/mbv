# Design

## Context

The use case: a Bluetooth headset connects while mbv plays to the local DAC, and the user wants mbv's audio on the headset without leaving mbv. Also, the GUI Client paints no volume or mute control today: the core has the full path (`LocalPlaybackTarget::adjust_volume`, `toggle_command_mute`, `displayed_volume`, `displayed_mute` in `crates/mbv-client-core/src/app/state/playback_target/local.rs`, which send ctrl `SetVolume`/`SetMute` to the shown Player owner), but only the keys reach it.

Precedents this change reuses:
- `mbv-visualizer::PipeWireWorker`: a dedicated thread with a `pipewire` main loop that reports to the App over channels; `App::sync_visualizer` drains its latest snapshot each tick with `try_lock`.
- The playback-target control (`window/components/queue_target_control.rs`): a button that opens a core-held popover in MENU's chooser look; rows send `GuiPointerAct`s that the core resolves against the live list the frame carries; Esc and an outside press close it through the core's key and pointer paths.
- POPUP BASE / MENU and its range row (`window/components/popup/menu/range.rs`) for a slider inside a menu card.

mpv runs as a child process of the Owner (`mbv-player/src/mpv_session/spawn.rs`) and uses the PipeWire audio output by default. The Owner's Snapclient runs with the `pulse` or `alsa` player (`mbv-snapcast/src/snapclient.rs`); both reach PipeWire through pipewire-pulse or the PipeWire ALSA plugin, except an ALSA player with an explicit `--soundcard` hardware device.

## Goals / Non-Goals

Goals: one status-row control that shows and changes the player volume and mute in every attach; a one-press move of mbv's own audio streams to any output device of this machine, live device discovery, and the Snapclient stream moving with mpv's.

Non-goals: per-application volume of other programs; changing the system default sink; input devices and recording streams; a level meter; device choice for a remote Player owner (a later change could add it through mpv's `audio-device-list` over ctrl); persisting the device choice in `config.toml`.

## Decisions

### D1: Move streams with PipeWire `target.object` metadata, not mpv `audio-device`

The worker writes `target.object` = the chosen sink's `object.serial` on each mbv stream node, through the `default` Metadata object (`Metadata::set_property(stream_id, "target.object", Some("Spa:Id"), Some(serial))`). WirePlumber relinks the stream live. To return to the system default, the worker clears the key (`set_property(stream_id, "target.object", None, None)`).

Alternative rejected (user decision): a new ctrl command that sets mpv's `audio-device`. It covers mpv only; the Snapclient would need a restart with `--soundcard`, and the ctrl protocol would grow. The metadata move works the same way for both streams and needs no ctrl change.

### D2: The session choice is held by mbv and re-applied to new streams

WirePlumber's restore-stream may or may not restore a target for a recreated stream, depending on its configuration. mbv does not depend on it: the worker holds the session choice (the sink's `node.name`, which is stable across reconnects, resolved to its current `object.serial` when written) and writes `target.object` on each mbv stream node as it appears. When the chosen sink's node is removed, the worker clears the choice and the `target.object` keys it wrote (spec: a chosen device that disappears clears the choice). The choice lives in the worker for the session; nothing is persisted.

### D3: mbv's streams are found by stable application properties

- mpv: the Owner passes `--audio-client-name=mbv` in the mpv spawn arguments. mpv's PipeWire output sets the stream's `application.name` from it. The worker matches `Stream/Output/Audio` nodes with `application.name = "mbv"`.
- Snapclient: the worker matches `Stream/Output/Audio` nodes with `application.process.binary = "snapclient"`, and only while the Snapcast Service is enabled and its play-here setting is on. The App reads both facts from the committed config, as the Settings screen does, and sends them to the worker with `SetSnapclientMatch`. An ALSA Snapclient with an explicit hardware `--soundcard` has no PipeWire node, so it is not found and not moved; that is accepted.
- Clocked output (mpv writes to the Snapserver pipe): mpv opens no PipeWire stream, so only the Snapclient node matches. No special case is needed.

### D4: New crate `mbv-audio-output` with an `AudioOutputWorker`, cloned from the visualizer worker shape

`AudioOutputWorker::start()` spawns a named thread (`mbv-pipewire-output`) running `pw::init()`, `MainLoopRc`, `ContextRc::new`, `core = context.connect_rc(None)`; a startup handshake over `std::sync::mpsc` with a timeout reports `Ready`/`Failed`; a stop control and the command channel travel over `pw::channel` attached to the loop; runtime failures go back over an mpsc that the App polls. The latest `AudioOutputSnapshot { sinks: Vec<OutputDevice>, default_sink: Option<String>, chosen: Option<String>, local_streams: usize }` (`OutputDevice { name, description }`, names are `node.name`) lives in an `Arc<Mutex<Option<_>>>` drained with `try_lock`. `Drop` signals stop and joins. `start_with(connect)` is the connect seam for a hermetic failure test.

The registry listener binds `Node` globals whose `media.class` is `Audio/Sink` (devices) or `Stream/Output/Audio` with a D3 match (mbv streams), binds the `default` Metadata global, and reads `default.audio.sink` from it for the system-default mark. `global_remove` drops nodes and triggers D2's clear when the chosen sink goes. Commands: `Choose { sink_name: Option<String> }` (None = system default) and `SetSnapclientMatch(bool)`.

### D5: Volume and mute reuse the existing ctrl path

No PipeWire volume. The dropdown's slider sends a new intent `App::set_player_volume(percent)` — an absolute counterpart of `LocalPlaybackTarget::adjust_volume` that clamps to `0..=volume_max` and sends `PlayerCommand::SetVolume` to `shown_queue_owner_player()`, updating `ui_volume` and saving prefs the same way. Mute calls the existing `toggle_command_mute`. The dropdown reads `displayed_volume`, `displayed_mute`, and the shown status's `volume_max`. This works for the local Owner and for a remote Player owner without a protocol change.

### D6: Start at Client start, latched failure

The Client core starts the worker at the first tick (`App::start_audio_output()`, once), not when the dropdown opens, so the tooltip and the chooser subtitle have a device name. A failed start or a runtime failure latches `audio_output_failed = true` (the `visualizer_failed` pattern, warn-level log); the device part is then disabled for the session. `App::sync_audio_output()` runs next to `sync_visualizer()` in `client_core.rs`. No automatic retry.

### D7: Locality decides the device part

The device part is enabled only when the playback target is local playback of the local Owner (not a Cast receiver, not an Emby Session, not a directly controlled remote Player owner) and `audio_output_failed` is false. The core computes one `AudioOutputAvailability` value — `Local { current_device }`, `Remote { where_label }`, or `Unavailable` — from the playback-target state it already owns, and the frame carries it. The header text and the tooltip read it.

### D8: The control is a core-held popover, like the playback-target chooser

The open fact, the cursor row, and the key handling live in `GuiCore` as a `GuiOverlay` variant, as for the target chooser; the Dioxus window holds no open, cursor, or hover state. The router arbitrates against the dropdown as the Client's blocking overlay: global bindings such as the mute key resolve as router commands, and the other keys fall through to the dropdown's key rules (Up/Down rows, Left/Right volume steps of 5, `m` mute, Enter choose, Esc close). The act handlers are `App` intents in `mbv-client-core`. The window paints a MENU card under (or above, on the bottom status row) the Speaker icon with a range row for volume, a mute row, a separator, and the device rows; each row sends its own `GuiPointerAct` naming what it painted (the device by `node.name`, never by index), and the core resolves it against the live snapshot. The icon paints on the Library Status bar's right end, and on the Queue footer line while the Library panel is hidden, so it is always on the status row.

### D9: The target chooser shows the device as a read-only subtitle

The chooser frame's local row gains `subtitle: Option<String>` = the current device description from D7's `Local { current_device }`. The window paints it under the row label. It sends no act of its own.

## Risks / Trade-offs

- [WirePlumber ignores or overrides `target.object`] → this is the mechanism pavucontrol uses through pipewire-pulse, so the default WirePlumber policy honours it. The user verifies by a live test; there is no automated check.
- [mpv's `application.name` does not follow `--audio-client-name` on some mpv version] → a live check before implementation (task 1.1). Fallback: match `application.process.binary = "mpv"` together with `application.process.id` = a pid the Owner reports; that needs a ctrl field and is not planned.
- [Another `snapclient` on the machine, not the Owner's] → it would move too. Accepted: the match is gated by the Snapcast Service's enabled and play-here facts.
- [Remote attach] → volume works, devices disabled; spec'd.
- [Worker thread leak on shutdown] → `Drop` signals stop and joins, same as the visualizer.
- [Status row crowding] → icon only, no text; the tooltip carries the device name.

## Migration Plan

None. The Speaker control appears on next start; no config migration, no protocol version change. Rollback removes the GUI control and the worker.

## Open Questions

None blocking. Later extension (non-goal now): device choice for a remote Player owner through mpv's `audio-device-list` and `audio-device` over ctrl.
