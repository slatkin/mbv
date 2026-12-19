# android-snapclient Specification

## Purpose

Makes mbvd for Android an always-on Snapcast player: it runs a Snapcast client next to the `mbvd` Player owner, finds or uses the configured Snapcast server, and reports whether the client is connected.

## Related

- [Snapclient process](../../../CONTEXT.md#snapclient-process)
- [Player owner](../../../CONTEXT.md#player-owner)
- [mbvd](../../../CONTEXT.md#mbvd)
- [android-tv-client](../android-tv-client/spec.md)

## Requirements

### Requirement: The snapclient runs whenever the Android service runs

mbvd for Android SHALL run one snapclient while its foreground service runs, including after a start at boot. The snapclient SHALL start without a user action and SHALL have no on/off setting. When the snapclient process stops while the service runs, the app SHALL start it again.

#### Scenario: Service start starts the snapclient

- **WHEN** the foreground service starts and a Snapcast server is known
- **THEN** the app SHALL start the snapclient for that server without a user action

#### Scenario: The snapclient process stops

- **WHEN** the snapclient process stops while the foreground service runs
- **THEN** the app SHALL start the snapclient again

#### Scenario: The service stops

- **WHEN** the foreground service stops
- **THEN** the app SHALL stop the snapclient process

### Requirement: The snapclient is a player only

The snapclient SHALL only receive and play the audio stream of the Snapcast server. The app SHALL NOT open a Snapcast control connection and SHALL NOT change server groups, streams, or other clients.

#### Scenario: No Snapcast control

- **WHEN** the snapclient is connected to a Snapcast server
- **THEN** the app SHALL offer no action that changes the Snapcast server, its groups, its streams, or its other clients

### Requirement: The snapclient is independent of mbvd playback

The snapclient audio and the `mbvd` playback audio SHALL play independently. `mbvd` playback SHALL NOT mute, pause, or stop the snapclient. The snapclient SHALL NOT change the `mbvd` Queue or playback state.

#### Scenario: mbvd plays while the snapclient plays

- **WHEN** `mbvd` starts playback while the snapclient plays audio
- **THEN** both audio streams SHALL continue to play
- **AND** the snapclient SHALL stay connected

### Requirement: A saved Snapcast server has priority over discovery

The app SHALL connect the snapclient to the saved Snapcast server host and port when a host is saved. When no host is saved, the app SHALL discover Snapcast servers on the LAN and connect to the first server it finds. A saved host without a port SHALL use the Snapcast default port, 1704.

#### Scenario: A host is saved

- **WHEN** a Snapcast server host is saved
- **THEN** the snapclient SHALL connect to that host and port and SHALL ignore discovered servers

#### Scenario: No host is saved

- **WHEN** no Snapcast server host is saved and discovery finds a Snapcast server
- **THEN** the snapclient SHALL connect to the first discovered server

#### Scenario: No host and no discovered server

- **WHEN** no Snapcast server host is saved and discovery finds no server
- **THEN** the app SHALL continue discovery and SHALL report that no server is known

#### Scenario: The saved server changes

- **WHEN** the user saves a different Snapcast server or clears the saved one
- **THEN** the app SHALL restart the snapclient for the new server selection without a restart of the app

### Requirement: The snapclient keeps one identity

The snapclient SHALL present the same client identity to the Snapcast server on each connection, so that the server keeps its settings for this device across restarts of the app and of the device.

#### Scenario: The device restarts

- **WHEN** the device restarts and the snapclient connects again
- **THEN** the Snapcast server SHALL see the same client as before the restart

### Requirement: The app reports the snapclient connection status

The app SHALL derive one snapclient connection status from the snapclient. The status SHALL be `connected` while the server has accepted the client, `connecting` while a server is known but has not accepted the client, and `no server` while no server is known.

#### Scenario: The server accepts the client

- **WHEN** the Snapcast server accepts the snapclient
- **THEN** the status SHALL be `connected`

#### Scenario: The connection is lost

- **WHEN** the snapclient loses its connection to the server
- **THEN** the status SHALL be `connecting` until the server accepts the client again
