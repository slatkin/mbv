# Proposal

## Why

A Bluetooth headset or speaker comes and goes during the day. Today mbv moves
its audio to a device only when the user picks it in the Speaker dropdown. It
does not move back when the device reconnects, and the choice is lost when the
session ends. The user wants a ranked list of preferred output devices: mbv's
local audio must always move to the highest-ranked device that is present, also
while no window is open.

## What Changes

- A new **Output priority**: a ranked list of this machine's output devices,
  saved in `config.toml`. The Owner applies it on each event: when a ranked
  device connects, when the current device disconnects, when the ranking
  changes, and when the Owner starts. It moves mbv's audio to the
  highest-ranked device that is present, or to the system default when no
  ranked device is present. The rule always overrides a manual pick.
- **BREAKING (behaviour):** the PipeWire output worker moves from the GUI
  process into the Owner (`mbv-owner`). Output devices, the current choice, and
  manual picks cross ctrl. Auto-switch therefore works with no window open
  (Stay-alive playback, or playback that an Emby remote-control app started).
- The rule matches a Bluetooth device by its address, not by its PipeWire sink
  name, so a profile change does not make it a different device.
- The Owner reads the paired Bluetooth devices from BlueZ over D-Bus. Paired
  devices that support media audio output (A2DP Sink or LE Audio) can be ranked
  while they are off. A wired device can be added to the ranking only while it
  is connected. A ranked device stays in the ranking, marked as off, while it
  is absent.
- Settings > Playback gets an **Output priority** card with a ranked group and
  a "Not ranked" group. The user drags a row (or uses keys) to rank, reorder,
  or remove a device. Each edit saves at once and applies at once.
- The Speaker dropdown marks a ranked device that the rule chose with an "Auto"
  mark. "System default" never carries it.
- A manual pick in the Speaker dropdown lasts until the next event and is never
  saved.
- **BREAKING (behaviour):** `local-audio-output` no longer holds that a device
  that reconnects never gets the audio back. That is now the ranking's job.
- New ctrl vocabulary under a new `output-devices` capability: the Owner's
  output-device state event, the manual choice command, and the Output priority
  reread command. It is additive within protocol version 10.
- Packaged `mbvd` does not get this. It plays through clocked ALSA output and
  has no PipeWire streams.

## Capabilities

### New Capabilities

- `output-priority`: the ranked list of preferred output devices, its storage,
  the devices that can be ranked, the events that apply it, and the rule that
  picks the device. It also covers the Settings > Playback card that edits it.

### Modified Capabilities

- `local-audio-output`: the Owner holds the output worker and the choice. A
  manual choice lasts until the next Output priority event. A device that
  disappears hands the choice to the ranking. The Speaker dropdown shows the
  "Auto" mark. The device part is disabled when the local Owner does not
  advertise `output-devices`.
- `gui-settings-screen`: the Playback section shows the Output priority card.
- `ctrl-protocol`: the `output-devices` capability, the output-device state
  event, the manual choice command, and the Output priority reread command.

## Impact

- `crates/mbv-audio-output`: the worker gains the ranking, the rule, the
  Bluetooth address of each sink, and who made the choice (rule or user).
- `crates/mbv-desktop`: a new BlueZ watcher for paired Bluetooth audio devices,
  over the `zbus` dependency the crate already has.
- `crates/mbv-owner`: starts the output worker and the BlueZ watcher, and gives
  them to the daemon runtime through its Local hooks.
- `crates/mbv-daemon`: serves the new ctrl commands, sends the output-device
  event to capable peers, and sets the Snapclient match from the Snapclient it
  hosts.
- `crates/mbv-ctrl`: the new capability, event, commands, and wire types, with
  their conformance fixtures under `protocol/ctrl/v10/`.
- `crates/mbv-config`: the `[output_priority]` table, its parse, and its
  locked save.
- `crates/mbv-client-core`: the PipeWire worker and its start leave the Client
  core. The Speaker control's state comes from the Owner over ctrl.
- `crates/mbv-gui`: the Output priority card, its drag and key paths, and the
  "Auto" mark in the Speaker dropdown.
- Docs: a new ADR (the output worker runs in the Owner), the *Output priority*
  term in `CONTEXT.md`, and updates to the *Output device* and *Speaker
  control* terms.
- No new dependency. `mbv-owner` now links `libpipewire` through
  `mbv-audio-output`.
