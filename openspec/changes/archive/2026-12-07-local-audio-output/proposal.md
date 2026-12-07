# Proposal

## Why

When a Bluetooth headset connects while mbv already plays to the local DAC, the user must leave mbv and open pwvucontrol or pavucontrol to move mbv's audio to the headset. Also, the GUI Client has no visible volume control: volume and mute are reachable only by key. mbv must let the user move its own audio to another output device of this machine in one action, and must show its volume and mute where the user can see and change them.

## What Changes

- A new Speaker control (Lucide `speaker` icon) on the GUI Client's status row. It shows no text; its tooltip names the current output device. A press opens a dropdown with two parts:
  - **Volume**: a slider and a mute toggle for the player volume. They use the existing ctrl `SetVolume` and `SetMute` commands of the shown Player owner, so they work with the local Owner and with a remote `mbvd` alike. The dropdown shows no level meter.
  - **Output device**: the output devices (PipeWire sinks) of this machine, the current one checked, and a first row "System default". A press moves mbv's audio streams to that device at once, with no stop of playback. A device that connects (for example a Bluetooth headset) appears in the list while the dropdown is open.
- mbv's audio streams are the Owner's mpv stream and, when the Snapcast Service is enabled and this machine runs its Snapclient, the Snapclient stream. One device choice moves both. When mpv feeds the Snapserver (clocked output), only the Snapclient stream is local, so only it moves.
- The move uses PipeWire stream metadata (`target.object`), the same mechanism pavucontrol uses. mbv moves only its own streams. It does not change the system default sink, other applications' streams, or any node or link.
- When the output device is not on this machine (the playback target is a Cast receiver, an Emby Session, or a remote Player owner), the volume part stays active and the device part is disabled. The dropdown header names where the audio plays.
- The playback-target chooser stays separate. Its local row shows the current output device as a subtitle that the user cannot select.
- The device choice is held for the session only. mbv writes nothing to `config.toml`.

User decisions recorded (2026-12-06): move by PipeWire `target.object` metadata, not by mpv `audio-device`; the control is a `speaker` icon with a dropdown on the status row, not a Settings section; volume and mute are the existing ctrl player volume, with no level meter; on a remote attach the volume stays active and the device list is disabled; the device choice and the playback-target chooser stay separate menus, with a read-only link between them; the change name is `local-audio-output` (renamed from `local-audio-mixer`, whose per-application mixer and default-sink scope is dropped).

## Capabilities

### New Capabilities
- `local-audio-output`: the Speaker control — the player volume and mute, and the move of mbv's audio streams to an output device of this machine over PipeWire, with live device discovery and graceful degradation when PipeWire is unavailable or the audio is not local.

### Modified Capabilities
None. The requirements for the status row placement and the playback-target chooser subtitle are in the `local-audio-output` spec, because `openspec/specs/` holds no main spec for those surfaces today.

## Impact

- New crate `crates/mbv-audio-output`: a PipeWire worker modeled on `mbv-visualizer`'s `PipeWireWorker` — own thread and main loop, registry enumeration of `Audio/Sink` nodes and of mbv's own `Stream/Output/Audio` nodes, the `default` Metadata object for `target.object` writes and the `default.audio.sink` read. Uses the existing workspace `pipewire = "0.10.1"` dependency; no new crate dependency.
- `crates/mbv-player`: the mpv spawn arguments gain `--audio-client-name=mbv` so the Client can find mbv's mpv stream by its `application.name`.
- `crates/mbv-client-core`: `App` holds the worker, drains its snapshot each tick, and exposes intent methods to set an absolute volume and to choose an output device. Volume and mute reuse `LocalPlaybackTarget`'s existing ctrl path.
- `crates/mbv-ui-msg`: window-to-core messages for set-volume, toggle-mute, and choose-device.
- `crates/mbv-gui`: the Speaker control and its dropdown on the status row (the Library Status bar, and the Queue footer line while the Library panel is hidden), the chooser's local-row subtitle, and a new Lucide `Speaker` icon in `window/icons.rs`. The slider reuses the existing range row pattern (`window/components/popup/menu/range.rs`).
- `CONTEXT.md`: the *Status bar panel* entry says it paints volume and mute; that is not true of the GUI Client. Correct it, and add the terms *Speaker control* and *Output device*.
- No ctrl protocol change, no config change, no change to `mbv-visualizer`. The GUI package already depends on `pipewire`, so packaging is unchanged.
