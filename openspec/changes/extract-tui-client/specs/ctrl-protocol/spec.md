## ADDED Requirements

### Requirement: Protocol version 11 is current

The ctrl protocol version SHALL be 11. Clients and daemons SHALL negotiate protocol version 11 during the hello handshake and SHALL reject a peer reporting any other version before the client sends credential-bearing or command messages. Peer compatibility is exact equality with 11; there is no range negotiation and no backward-compatibility path for a different version.

#### Scenario: v11 client connects to v11 daemon

- **WHEN** a client and daemon both report protocol version 11
- **THEN** the connection SHALL proceed with current semantics

#### Scenario: peer reporting any other version is rejected

- **WHEN** a peer reports any version other than 11 during the hello handshake
- **THEN** the peer SHALL be rejected for a protocol-version mismatch

#### Scenario: client receiving a mismatched daemon hello refuses without credentials

- **WHEN** a version-11 client receives a daemon hello reporting any other version
- **THEN** the client SHALL refuse the connection without sending a Remote Service credential
- **THEN** the failure message SHALL identify a protocol-version mismatch

#### Scenario: a Pin swap request is not part of the wire

- **WHEN** a peer sends a `SwapPrepare` or `SwapQuit` event, or a `SwapPrepared` command
- **THEN** the receiver SHALL treat the message as unknown and SHALL act on none of it

### Requirement: The protocol version changes only by a deliberate bump

The version number SHALL change only with a deliberate protocol bump. A bump is non-additive by definition and requires explicit user approval, so a bump SHALL NOT ride along with a refactor. The capability rule (additive changes advertise themselves without a version change) continues to apply.

#### Scenario: Version history names the removal of Pin swap

- **WHEN** a maintainer reads the version history of the handshake
- **THEN** it SHALL state that version 11 removed Pin swap and the pinned TUI panel from the wire: the `SwapPrepare` and `SwapQuit` events, the `SwapPrepared` command, and the `pin-swap` and `pinned-surface` capabilities
- **THEN** it SHALL state that the `swap-panel` Owner action stays as the Tray's Pin and Unpin of the GUI window, and that the `pinned-window` capability, `ReportPinnedWindow`, `TogglePinnedWindow`, `SetPinnedWindow`, and the `toggle-panel` Owner action stay
- **THEN** it SHALL state that an earlier reservation of 11 for the `run_identity` change was withdrawn and is unrelated

## REMOVED Requirements

### Requirement: Protocol version 10 is current
**Reason**: The removal of Pin swap from the wire is a protocol bump to version 11, approved by the user on 2026-11-29.
**Migration**: *Protocol version 11 is current*. `protocol/ctrl/v10/` stays unchanged as the record of version 10.
