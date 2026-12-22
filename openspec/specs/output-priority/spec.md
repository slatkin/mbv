# output-priority Specification

## Purpose

The Output priority is the user's ranked list of this machine's output devices. The local Owner keeps mbv's local audio on the highest-ranked device that is present, so a preferred device such as a Bluetooth headset gets mbv's audio as soon as it connects, with or without an open window.

## Related

- [ADR 0052: The Owner Holds the Output Worker](../../../docs/adr/0052-the-owner-holds-the-output-worker.md)
- [Output priority](../../../CONTEXT.md#output-priority)
- [Output device](../../../CONTEXT.md#output-device)
- [List drag](../../../CONTEXT.md#list-drag)
- [Speaker control](../../../CONTEXT.md#speaker-control)
- [Owner process](../../../CONTEXT.md#owner-process)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Playback target](../../../CONTEXT.md#playback-target)
- [Client](../../../CONTEXT.md#client)
- [Stay-alive](../../../CONTEXT.md#stay-alive)
- [mbvd](../../../CONTEXT.md#mbvd)
- [Cast receiver](../../../CONTEXT.md#cast-receiver)
- [Session](../../../CONTEXT.md#session)
- [Settings screen](../../../CONTEXT.md#settings-screen)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [local-audio-output](../local-audio-output/spec.md)
- [gui-settings-screen](../gui-settings-screen/spec.md)
- [gui-client](../gui-client/spec.md)
- [owner-playback-output](../owner-playback-output/spec.md)

## Requirements

### Requirement: The Output priority is a saved, ordered list of devices

The Output priority SHALL be an ordered list of output devices of this machine, saved in this machine's configuration. It SHALL survive a restart of the Owner and of every Client. An empty list SHALL leave mbv's audio on the system default sink, unless the user picks a device by hand.

#### Scenario: The ranking survives a restart

- **GIVEN** the user ranked the headset first and the FiiO K7 second
- **WHEN** the Owner stops and starts again
- **THEN** the Output priority still holds the headset first and the FiiO K7 second

#### Scenario: An empty ranking changes nothing

- **GIVEN** the Output priority is empty
- **WHEN** a Bluetooth headset connects
- **THEN** mbv's audio stays where it plays

### Requirement: A Bluetooth device is identified by its address

The Output priority SHALL identify a Bluetooth device by its Bluetooth address and any other device by its PipeWire sink name. A Bluetooth sink SHALL match a ranked Bluetooth device when it carries that device's address, whatever its sink name or profile.

#### Scenario: A profile change keeps the device

- **GIVEN** the headset is ranked first and connects in its headset profile, not its media profile
- **WHEN** its sink appears
- **THEN** the sink matches the ranked headset

### Requirement: Paired Bluetooth audio devices can be ranked while off

The devices the user can rank SHALL be each output device that is connected now and each paired Bluetooth device that supports media audio output (A2DP Sink or LE Audio), connected or not. A paired Bluetooth device without media audio output support SHALL NOT be offered. A device that is neither connected nor a paired Bluetooth device SHALL NOT be offered.

#### Scenario: A paired headset that is off

- **GIVEN** the headset is paired with this machine and is off
- **WHEN** the user looks at the devices that can be ranked
- **THEN** the headset is offered

#### Scenario: A paired keyboard

- **GIVEN** a Bluetooth keyboard is paired with this machine
- **WHEN** the user looks at the devices that can be ranked
- **THEN** the keyboard is not offered

#### Scenario: A wired device that is unplugged

- **GIVEN** a USB DAC that is not ranked is unplugged
- **WHEN** the user looks at the devices that can be ranked
- **THEN** the USB DAC is not offered

### Requirement: A ranked device stays ranked while it is absent

A ranked device SHALL stay in the Output priority, at its rank, while it is absent: disconnected, unplugged, or no longer paired. It SHALL leave the Output priority only when the user removes it.

#### Scenario: An unplugged ranked DAC

- **GIVEN** the FiiO K7 is ranked second
- **WHEN** the user unplugs it
- **THEN** the FiiO K7 stays ranked second and shows as off

#### Scenario: An unpaired ranked headset

- **GIVEN** the headset is ranked first
- **WHEN** the user removes its pairing in the system Bluetooth settings
- **THEN** the headset stays ranked first and shows as off

### Requirement: The rule moves mbv's audio to the best present device

At each Output priority event, the Owner SHALL move mbv's local audio to the highest-ranked device that is present. When no ranked device is present, it SHALL move mbv's local audio to the system default sink. The move SHALL follow the output move rules of `local-audio-output`.

#### Scenario: The first-ranked device is present

- **GIVEN** the headset is ranked first, the FiiO K7 second, and both are present
- **WHEN** an Output priority event happens
- **THEN** mbv's audio plays through the headset

#### Scenario: No ranked device is present

- **GIVEN** the headset and the FiiO K7 are ranked and both are absent
- **WHEN** an Output priority event happens
- **THEN** mbv's audio follows the system default sink

### Requirement: Four events apply the Output priority

The Owner SHALL apply the Output priority when a ranked device connects, when the device mbv's audio plays through disconnects, when the Output priority changes, and when the Owner starts. No other change SHALL apply it: an unranked device that connects or disconnects, while mbv's audio plays elsewhere, SHALL NOT move mbv's audio.

#### Scenario: A ranked headset connects

- **GIVEN** the headset is ranked first and mbv plays through the FiiO K7
- **WHEN** the headset connects
- **THEN** mbv's audio moves to the headset at once, and playback does not stop

#### Scenario: The current device disconnects

- **GIVEN** the headset is ranked first, the FiiO K7 second, and mbv plays through the headset
- **WHEN** the headset disconnects
- **THEN** mbv's audio moves to the FiiO K7

#### Scenario: The headset is already on when the Owner starts

- **GIVEN** the headset is ranked first and is connected
- **WHEN** the Owner starts
- **THEN** mbv's audio plays through the headset

#### Scenario: A ranking edit applies at once

- **GIVEN** the headset and the FiiO K7 are present and mbv plays through the FiiO K7, ranked first
- **WHEN** the user moves the headset above the FiiO K7
- **THEN** mbv's audio moves to the headset

#### Scenario: An unranked device connects

- **GIVEN** mbv plays through a device the user picked by hand
- **WHEN** an unranked USB headset is plugged in
- **THEN** mbv's audio stays on the device the user picked

### Requirement: The Output priority overrides a manual pick

A device the user picks by hand in the Speaker dropdown SHALL hold only until the next Output priority event. At that event the Output priority SHALL decide the device, whatever the user picked.

#### Scenario: A ranked device connects after a manual pick

- **GIVEN** the headset is ranked first and is off, and the user picked an unranked HDMI sink by hand
- **WHEN** the headset connects
- **THEN** mbv's audio moves to the headset

### Requirement: The Owner applies the Output priority without a Client

The local Owner SHALL apply the Output priority whether or not a Client is attached.

#### Scenario: Stay-alive playback with the window closed

- **GIVEN** Stay-alive is on, mbv plays through the FiiO K7, no window is open, and the headset is ranked first
- **WHEN** the headset connects
- **THEN** mbv's audio moves to the headset

### Requirement: The Output priority does not touch remote playback

The Output priority SHALL change only mbv's audio streams on this machine. It SHALL NOT change a playback target that is a Cast receiver, an Emby Session, or a remote Player owner. While such a target plays, the Owner SHALL still follow the events, so that mbv's local audio uses the right device when playback is local again.

#### Scenario: A headset connects while casting

- **GIVEN** the playback target is a Cast receiver and the headset is ranked first
- **WHEN** the headset connects
- **THEN** the Cast receiver keeps playing, and the next local playback plays through the headset

### Requirement: Packaged mbvd has no Output priority

Packaged `mbvd` SHALL NOT read or apply an Output priority.

#### Scenario: A packaged daemon starts

- **WHEN** packaged `mbvd` starts
- **THEN** it reads no Output priority and moves no audio stream

### Requirement: An unreachable PipeWire stops the rule

When PipeWire on this machine is not reachable by the Owner, the Owner SHALL NOT apply the Output priority, and mbv SHALL otherwise run normally. The saved Output priority SHALL stay unchanged.

#### Scenario: No PipeWire on the machine

- **GIVEN** the Owner cannot reach PipeWire
- **WHEN** the headset connects
- **THEN** no audio stream moves, the ranking stays saved, and playback runs normally

### Requirement: The Playback section edits the Output priority

The Settings screen's Playback section SHALL show an Output priority card with two groups: the ranked devices in rank order with their rank numbers, then the devices that can be ranked but are not. Each row SHALL show the device's name and, while the local Owner reports its devices, whether it is present or off. The card SHALL be editable whatever the playback target.

#### Scenario: The card lists both groups

- **GIVEN** the headset is ranked first and is off, and the FiiO K7 and an HDMI sink are connected and not ranked
- **WHEN** the user opens Settings > Playback
- **THEN** the ranked group lists the headset as first and off, and the other group lists the FiiO K7 and the HDMI sink as present

#### Scenario: Editing while casting

- **GIVEN** the playback target is a Cast receiver
- **WHEN** the user opens Settings > Playback
- **THEN** the Output priority card takes edits

### Requirement: The card ranks, reorders, and removes devices by pointer and key

The user SHALL rank a device by moving its row into the ranked group at a position, reorder a ranked device by moving its row within the ranked group, and remove a device by moving its row out of the ranked group. Each move SHALL have a pointer path, by drag, and a key path. Each move SHALL save the Output priority and apply it at once.

#### Scenario: Ranking a device by drag

- **GIVEN** the ranked group holds the FiiO K7 and the headset is not ranked
- **WHEN** the user drags the headset's row above the FiiO K7's row
- **THEN** the headset is ranked first and the FiiO K7 second, and the ranking is saved

#### Scenario: Removing a device by key

- **GIVEN** the keyboard cursor is on the ranked FiiO K7's row
- **WHEN** the user presses the key that removes a device from the ranking
- **THEN** the FiiO K7 leaves the ranked group and the ranking is saved

### Requirement: A row shows the device's current name

A row SHALL show the device's current name while one is known: the sink's description while the device is present, else the Bluetooth device's name while it is paired. Otherwise it SHALL show the name saved when the device was ranked.

#### Scenario: A ranked DAC that is unplugged

- **GIVEN** the FiiO K7 is ranked and unplugged
- **WHEN** the user opens Settings > Playback
- **THEN** its row shows the name saved when it was ranked
