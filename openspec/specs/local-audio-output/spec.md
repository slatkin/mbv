# local-audio-output Specification

## Purpose

The local audio output capability gives the GUI Client one Speaker control on its Queue header bar. The control shows and changes the player volume and mute, and it moves mbv's own audio streams to another output device of this machine, so the user never leaves mbv to switch to a device that connected while mbv plays.

## Related

- [ADR 0032: mpv Runs in a Child Process](../../../docs/adr/0032-mpv-runs-in-a-child-process.md)
- [ADR 0044: The Owner Runs From Its Own Program](../../../docs/adr/0044-the-owner-runs-from-its-own-program.md)
- [ADR 0023: One Central Keyboard Router](../../../docs/adr/0023-one-central-keyboard-router.md)
- [Speaker control](../../../CONTEXT.md#speaker-control)
- [Output device](../../../CONTEXT.md#output-device)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Playback output](../../../CONTEXT.md#playback-output)
- [Snapcast Service](../../../CONTEXT.md#snapcast-service)
- [Snapclient](../../../CONTEXT.md#snapclient)
- [mbv Snapclient](../../../CONTEXT.md#mbv-snapclient)
- [Client core](../../../CONTEXT.md#client-core)
- [Keyboard Router](../../../CONTEXT.md#keyboard-router)
- [client-interaction-core](../client-interaction-core/spec.md)
- [owner-playback-output](../owner-playback-output/spec.md)
- [clocked-audio-output](../clocked-audio-output/spec.md)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [gui-client](../gui-client/spec.md)

## Requirements

### Requirement: The Queue header carries the Speaker control

The GUI Client SHALL paint a Speaker control (the Lucide `speaker` icon, with no text) at the trailing edge of the Queue header bar, after the filter, on every window. It SHALL paint it on no other bar. The control's tooltip SHALL name the current output device while mbv's audio is local, and the place where the audio plays otherwise. A press on the control SHALL open its dropdown below the icon, and a second press or Esc SHALL close it.

#### Scenario: Opening the dropdown

- **GIVEN** the window shows
- **WHEN** the user presses the Speaker icon on the Queue header bar
- **THEN** the dropdown opens below the icon with its volume part and its output-device part

#### Scenario: The tooltip names the device

- **GIVEN** mbv's audio plays on this machine through the device "FiiO K7"
- **WHEN** the pointer rests on the Speaker icon
- **THEN** the tooltip reads the device name "FiiO K7"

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

While mbv's audio is local, the dropdown SHALL list a "System default" row followed by each PipeWire sink of this machine, by its description. It SHALL check the row that mbv's audio streams use: "System default" while mbv has made no device choice in the session, else the chosen device. It SHALL mark the system default sink. A sink that appears or disappears SHALL appear in or leave the list on the next update, also while the dropdown is open.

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

### Requirement: The device choice holds for the session

mbv SHALL hold its device choice for the session. A mbv audio stream that appears later in the session SHALL go to the chosen device.

#### Scenario: A new mpv stream keeps the choice

- **GIVEN** the user chose the headset in this session
- **WHEN** mpv opens a new audio stream, for example after its audio output restarts
- **THEN** the new stream plays through the headset

### Requirement: The system default row removes the choice

Pressing "System default" SHALL remove mbv's device choice, so mbv's audio streams follow the system default sink, and SHALL check that row.

#### Scenario: Back to the system default

- **GIVEN** the user chose the headset in this session
- **WHEN** the user presses "System default"
- **THEN** mbv's audio streams follow the system default sink and "System default" is checked

### Requirement: A chosen device that disappears clears the choice

When the chosen sink disappears (for example the Bluetooth headset disconnects), mbv SHALL remove its device choice, so its audio streams follow the system default sink and "System default" is checked. mbv SHALL NOT move its streams back when the sink appears again.

#### Scenario: The headset disconnects

- **GIVEN** mbv plays through the chosen headset
- **WHEN** the headset disconnects
- **THEN** mbv's audio follows the system default sink and "System default" is checked
- **WHEN** the headset connects again
- **THEN** mbv's audio stays on the system default sink

### Requirement: The output move touches only mbv's streams

The output move SHALL change only the `target.object` routing metadata of mbv's own audio streams. It SHALL NOT change the system default sink, the volume or routing of other applications' streams, or create or destroy any PipeWire node, link, or module. mbv SHALL write no device choice to its configuration.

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

When PipeWire on this machine is not reachable, the device part SHALL be disabled and the volume part SHALL stay active. Once PipeWire has reported unreachable, the device part SHALL stay disabled for the rest of the session, and mbv SHALL otherwise run normally.

#### Scenario: No PipeWire on the machine

- **GIVEN** this machine has no reachable PipeWire server
- **WHEN** the user opens the dropdown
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
