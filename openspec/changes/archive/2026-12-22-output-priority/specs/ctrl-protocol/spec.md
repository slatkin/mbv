## ADDED Requirements

### Requirement: The output-devices capability is additively negotiated

The local Owner SHALL advertise the `output-devices` capability in its ctrl hello, and so SHALL the GUI Client on its link to the local Owner. The GUI Client SHALL NOT advertise it to a peer. Packaged `mbvd` SHALL NOT advertise it. The capability SHALL be additive within protocol version 10 and SHALL NOT bump the protocol version. A Client SHALL NOT send an output-device command to a peer that does not advertise it, and the Owner SHALL NOT send the output-device state to such a peer.

#### Scenario: The local Owner greets a Client

- **WHEN** the per-user Owner process sends its hello
- **THEN** the hello advertises `output-devices`

#### Scenario: A packaged daemon greets a Client

- **WHEN** packaged `mbvd` sends its hello
- **THEN** the hello does not advertise `output-devices`

### Requirement: The Owner reports its output-device state

The Owner SHALL send its output-device state to each peer that advertised `output-devices`: once after the handshake, and again after each change. The state SHALL carry the present sinks (name, description, and Bluetooth address where one exists), the system default sink, the chosen sink and who chose it (the Output priority or the user), the paired Bluetooth devices that support media audio output (address and name), and whether PipeWire is reachable. Its wire tag is `OutputDevices`.

#### Scenario: A headset connects

- **GIVEN** a GUI Client that advertised `output-devices` is attached
- **WHEN** a Bluetooth headset connects and its sink appears
- **THEN** the Client receives an `OutputDevices` state that lists the headset's sink

### Requirement: A Client picks a device through a command

A manual device pick SHALL cross ctrl as the command with wire tag `ChooseOutputDevice`, carrying a sink name or none for the system default. The Owner SHALL ignore a sink name that names no present sink.

#### Scenario: Picking the headset

- **WHEN** the user picks the headset in the Speaker dropdown
- **THEN** the Client sends `ChooseOutputDevice` with the headset's sink name

### Requirement: The Output priority reread carries no ranking

After it saves the Output priority, a Client SHALL send the command with wire tag `ApplyOutputPriority`. The command SHALL carry no ranking: the Owner SHALL reread the saved Output priority from the configuration and apply it.

#### Scenario: The user reorders the ranking

- **WHEN** the user moves the headset above the FiiO K7 in the Output priority card
- **THEN** the Client saves the ranking and then sends `ApplyOutputPriority` with no ranking in it
