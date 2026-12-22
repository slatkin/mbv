## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: The dropdown lists the output devices of this machine

While mbv's audio is local, the dropdown SHALL list a "System default" row followed by each PipeWire sink of this machine, by its description, as the local Owner reports them. It SHALL check the row that mbv's audio streams use: "System default" while no device is chosen, else the chosen device. It SHALL mark the system default sink. A sink that appears or disappears SHALL appear in or leave the list on the next update, also while the dropdown is open.

#### Scenario: A Bluetooth headset connects while the dropdown is open

- **GIVEN** the dropdown lists "System default" and the sink "FiiO K7"
- **WHEN** a Bluetooth headset connects and PipeWire adds its sink
- **THEN** the headset's row appears in the list without a reopen

### Requirement: The output move touches only mbv's streams

The output move SHALL change only the `target.object` routing metadata of mbv's own audio streams. It SHALL NOT change the system default sink, the volume or routing of other applications' streams, or create or destroy any PipeWire node, link, or module. mbv SHALL write no manual device choice to its configuration. Only the Output priority is saved.

#### Scenario: Another application is not moved

- **GIVEN** a browser plays through "FiiO K7" beside mbv
- **WHEN** the user moves mbv's audio to the headset
- **THEN** the browser still plays through "FiiO K7" and the system default sink is unchanged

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

## REMOVED Requirements

### Requirement: The device choice holds for the session

**Reason**: A choice no longer lasts for the session. A manual pick holds until the next Output priority event, and the Owner, not the Client session, holds the choice.

**Migration**: See "A manual pick holds until the next Output priority event" and "mbv's streams keep the current device".

### Requirement: A chosen device that disappears clears the choice

**Reason**: The rule that mbv never moves its audio back to a device that reconnects contradicts the Output priority.

**Migration**: See "A device that disappears hands the choice to the Output priority" and the `output-priority` capability.
