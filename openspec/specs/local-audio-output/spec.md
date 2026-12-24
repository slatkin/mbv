# local-audio-output Specification

## Purpose

The local audio output capability gives the GUI Client one Speaker control on its Queue footer bar. The control shows and changes the player volume and mute, and it moves mbv's own audio streams to another output device of this machine, so the user never leaves mbv to switch to a device that connected while mbv plays.

## Related

- [ADR 0032: mpv Runs in a Child Process](../../../docs/adr/0032-mpv-runs-in-a-child-process.md)
- [ADR 0044: The Owner Runs From Its Own Program](../../../docs/adr/0044-the-owner-runs-from-its-own-program.md)
- [ADR 0052: The Owner Holds the Output Worker](../../../docs/adr/0052-the-owner-holds-the-output-worker.md)
- [ADR 0023: One Central Keyboard Router](../../../docs/adr/0023-one-central-keyboard-router.md)
- [Speaker control](../../../CONTEXT.md#speaker-control)
- [Output device](../../../CONTEXT.md#output-device)
- [Output priority](../../../CONTEXT.md#output-priority)
- [Owner process](../../../CONTEXT.md#owner-process)
- [Client](../../../CONTEXT.md#client)
- [Stay-alive](../../../CONTEXT.md#stay-alive)
- [Playback target](../../../CONTEXT.md#playback-target)
- [Cast receiver](../../../CONTEXT.md#cast-receiver)
- [Session](../../../CONTEXT.md#session)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Playback output](../../../CONTEXT.md#playback-output)
- [Snapcast Service](../../../CONTEXT.md#snapcast-service)
- [Snapclient](../../../CONTEXT.md#snapclient)
- [mbv Snapclient](../../../CONTEXT.md#mbv-snapclient)
- [Client core](../../../CONTEXT.md#client-core)
- [Keyboard Router](../../../CONTEXT.md#keyboard-router)
- [client-interaction-core](../client-interaction-core/spec.md)
- [gui-tooltips](../gui-tooltips/spec.md)
- [owner-playback-output](../owner-playback-output/spec.md)
- [clocked-audio-output](../clocked-audio-output/spec.md)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [gui-client](../gui-client/spec.md)
- [output-priority](../output-priority/spec.md)

## Requirements

### Requirement: The Queue footer carries the Speaker control and dropdown

The GUI Client SHALL paint a Speaker control (icon and chevron, with no text, sharing the window's dropdown trigger style) at the leading edge of the Queue footer bar, first before the video-in-window toggle, on every window, and on no other bar. The control SHALL carry a concise short tooltip through the GUI Client's tooltip framework (`gui-tooltips`). A press on the control SHALL open its dropdown above the control, left-aligned, and a second press or Esc SHALL close it.

#### Scenario: Opening the dropdown

- **GIVEN** the window shows
- **WHEN** the user presses the Speaker control on the Queue footer bar
- **THEN** the dropdown opens above the control with its volume part and its output-device part

#### Scenario: Hovering the Speaker control

- **GIVEN** the window shows
- **WHEN** the pointer rests on the Speaker control for the tooltip hover delay
- **THEN** the GUI tooltip framework shows the control's short audio-output tooltip

### Requirement: The dropdown controls the player volume and mute

The dropdown SHALL show a volume slider with its percentage and a mute toggle for the shown Player owner. A change SHALL go to that Player owner through the existing ctrl `SetVolume` and `SetMute` commands, so it SHALL work with the local Owner and with a remote Player owner alike. The slider range SHALL be 0 through the Player owner's reported maximum volume. The values SHALL be the ones the existing volume and mute keys change.

#### Scenario: Setting the volume by pointer

- **GIVEN** the dropdown is open and the volume reads 40%
- **WHEN** the user presses the slider at its 70% position
- **THEN** the shown Player owner receives `SetVolume(70)` and the slider reads 70% on the next frame

#### Scenario: Volume with a remote Player owner

- **GIVEN** the Client controls a remote `mbvd` through the playback-target chooser
- **WHEN** the user toggles mute in the dropdown
- **THEN** the remote Player owner receives `SetMute(true)`

#### Scenario: The key and the dropdown agree

- **GIVEN** the dropdown is open
- **WHEN** the user presses the volume-up key
- **THEN** the slider shows the new volume on the next frame

### Requirement: The dropdown lists the output devices of this machine

While mbv's audio is local, the dropdown SHALL list a "System default" row followed by each PipeWire sink of this machine, by its description, as the local Owner reports them. It SHALL check the row that mbv's audio streams use: "System default" while no device is chosen, else the chosen device. It SHALL mark the system default sink. A sink that appears or disappears SHALL appear in or leave the list on the next update, also while the dropdown is open.

#### Scenario: A Bluetooth headset connects while the dropdown is open

- **GIVEN** the dropdown lists "System default" and the sink "FiiO K7"
- **WHEN** a Bluetooth headset connects and PipeWire adds its sink
- **THEN** the headset's row appears in the list without a reopen

### Requirement: Choosing a device moves mbv's audio streams

Pressing a device row SHALL move each of mbv's audio streams to that sink at once, without a stop or restart of playback. mbv's audio streams SHALL be the Owner's mpv stream and, while the Snapcast Service is enabled and the Owner runs this machine's Snapclient, the Snapclient stream.

#### Scenario: Moving playback to a Bluetooth headset

- **GIVEN** mbv plays through "FiiO K7" and a Bluetooth headset is listed
- **WHEN** the user presses the headset's row
- **THEN** mbv's mpv stream plays through the headset at once, playback does not stop, and the headset's row is checked

#### Scenario: The Snapclient follows the choice

- **GIVEN** the Snapcast Service is enabled and the Owner runs this machine's Snapclient
- **WHEN** the user presses a device row
- **THEN** the Snapclient stream moves to that device with mbv's mpv stream

#### Scenario: Clocked output moves only the Snapclient

- **GIVEN** mpv feeds the Snapserver and so has no local PipeWire stream, and this machine's Snapclient plays
- **WHEN** the user presses a device row
- **THEN** the Snapclient stream moves to that device

### Requirement: The system default row removes the choice

Pressing "System default" SHALL remove mbv's device choice, so mbv's audio streams follow the system default sink, and SHALL check that row.

#### Scenario: Back to the system default

- **GIVEN** the user chose the headset in this session
- **WHEN** the user presses "System default"
- **THEN** mbv's audio streams follow the system default sink and "System default" is checked

### Requirement: The output move touches only mbv's streams

The output move SHALL change only the `target.object` routing metadata of mbv's own audio streams. It SHALL NOT change the system default sink, the volume or routing of other applications' streams, or create or destroy any PipeWire node, link, or module. mbv SHALL write no manual device choice to its configuration. Only the Output priority is saved.

#### Scenario: Another application is not moved

- **GIVEN** a browser plays through "FiiO K7" beside mbv
- **WHEN** the user moves mbv's audio to the headset
- **THEN** the browser still plays through "FiiO K7" and the system default sink is unchanged

### Requirement: The device part is disabled when the audio is not local

When the playback target is not local playback of the local Owner (a Cast receiver, an Emby Session, or a remote Player owner), the dropdown's volume part SHALL stay active, the device part SHALL be disabled, and the dropdown header SHALL name where the audio plays.

#### Scenario: Playing on a Cast receiver

- **GIVEN** the playback target is the Cast receiver "Living Room"
- **WHEN** the user opens the dropdown
- **THEN** the header reads that the audio plays on "Living Room", the volume part is active, and the device rows take no press

### Requirement: An unreachable PipeWire disables the device part

When the local Owner cannot reach PipeWire on this machine, or does not advertise the `output-devices` capability, the device part SHALL be disabled and the volume part SHALL stay active. Once the Owner has reported PipeWire unreachable, the device part SHALL stay disabled until that Owner stops, and mbv SHALL otherwise run normally.

#### Scenario: No PipeWire on the machine

- **GIVEN** this machine has no reachable PipeWire server
- **WHEN** the user opens the dropdown
- **THEN** the volume part is active and the device part is disabled

#### Scenario: An older Owner still runs

- **GIVEN** a Stay-alive Owner from an earlier mbv version runs and does not advertise `output-devices`
- **WHEN** the user opens the dropdown in a new window
- **THEN** the volume part is active and the device part is disabled

### Requirement: The playback-target chooser shows the local output device

The playback-target chooser's local row SHALL show the current output device of mbv's audio as a subtitle, for example "This machine · FiiO K7". The subtitle SHALL take no press of its own. The chooser SHALL list no output device as a row.

#### Scenario: The chooser names the device

- **GIVEN** mbv's audio plays locally through the headset
- **WHEN** the user opens the playback-target chooser
- **THEN** the local row's subtitle names the headset

### Requirement: Every Speaker control action has key and pointer paths

The dropdown SHALL be operable by pointer and by key: Up and Down move between its rows, Left and Right step the volume by 5 percentage points, `m` toggles mute, and Enter chooses the device row under the cursor. The keys SHALL resolve through the Client core's Keyboard Router while the dropdown is open: the dropdown is the Client's blocking overlay, global bindings (such as the mute key) resolve as router commands, and the other keys fall through to the dropdown's key rules.

#### Scenario: Choosing a device by key

- **GIVEN** the dropdown is open with the cursor on the headset's row
- **WHEN** the user presses Enter
- **THEN** mbv's audio streams move to the headset

### Requirement: The local Owner holds the output devices and the choice

The local Owner SHALL hold this machine's output devices, the device mbv's audio uses, and who chose it: the Output priority or the user. The Owner SHALL keep doing so with no Client attached. Every attached Client SHALL show the Owner's state, so a choice from one window shows in every window on the next update.

#### Scenario: Two windows agree

- **GIVEN** two GUI windows are attached to the local Owner
- **WHEN** the user picks the headset in the first window's Speaker dropdown
- **THEN** the second window's Speaker dropdown checks the headset on its next update

### Requirement: mbv's streams keep the current device

A mbv audio stream that appears later SHALL go to the device mbv's audio uses at that moment, whether the user or the Output priority chose it.

#### Scenario: A new mpv stream keeps the choice

- **GIVEN** mbv's audio plays through the headset
- **WHEN** mpv opens a new audio stream, for example after its audio output restarts
- **THEN** the new stream plays through the headset

### Requirement: A manual pick holds until the next Output priority event

A device the user picks in the dropdown SHALL hold until the next Output priority event, and the Owner SHALL NOT save it. A restart of the Owner SHALL NOT restore it.

#### Scenario: A manual pick is not restored

- **GIVEN** the user picked the HDMI sink by hand and nothing is ranked
- **WHEN** the Owner stops and starts again
- **THEN** mbv's audio follows the system default sink

### Requirement: A device that disappears hands the choice to the Output priority

When the device mbv's audio uses disappears, for example when the Bluetooth headset disconnects, the Owner SHALL apply the Output priority. With no ranked device present, mbv's audio SHALL follow the system default sink and "System default" SHALL be checked.

#### Scenario: The headset disconnects with nothing ranked

- **GIVEN** nothing is ranked and the user picked the headset by hand
- **WHEN** the headset disconnects
- **THEN** mbv's audio follows the system default sink and "System default" is checked
- **WHEN** the headset connects again
- **THEN** mbv's audio stays on the system default sink

### Requirement: The dropdown marks a device the Output priority chose

The dropdown SHALL show an automatic mark on the checked device row while the Output priority chose that device. A device the user picked by hand SHALL NOT carry the mark. The "System default" row SHALL never carry the mark.

#### Scenario: The ranking chose the headset

- **GIVEN** the headset is ranked first and the Output priority moved mbv's audio to it
- **WHEN** the user opens the dropdown
- **THEN** the headset's row is checked and carries the automatic mark

#### Scenario: A manual pick

- **GIVEN** the user picked the HDMI sink by hand
- **WHEN** the user opens the dropdown
- **THEN** the HDMI sink's row is checked and carries no automatic mark

#### Scenario: The ranking fell back to the system default

- **GIVEN** the headset is ranked and absent, and no other ranked device is present
- **WHEN** the user opens the dropdown
- **THEN** "System default" is checked and carries no automatic mark
