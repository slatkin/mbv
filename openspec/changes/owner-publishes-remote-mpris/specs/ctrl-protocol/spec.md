# Spec Delta

## ADDED Requirements

### Requirement: The remote-follow command is additively negotiated

The local Owner SHALL advertise the `remote-follow` capability in its ctrl hello. Packaged `mbvd`
SHALL NOT. The capability SHALL be additive within protocol version 10 and SHALL NOT bump the
protocol version. A Client SHALL name the remote Player owner to follow, or none, with the command
of wire tag `FollowRemoteOwner`, and only to an Owner that advertises the capability. The command
SHALL carry a player endpoint and no credential.

#### Scenario: A Client connects to a device

- **WHEN** a Client that is linked to a capable local Owner starts to control a remote Player owner
- **THEN** it sends `FollowRemoteOwner` with that owner's endpoint to the local Owner

#### Scenario: A Client leaves a device

- **WHEN** the user leaves the remote Player owner
- **THEN** the Client sends `FollowRemoteOwner` with no endpoint to the local Owner

#### Scenario: The command arrives over TCP

- **WHEN** a peer sends `FollowRemoteOwner` over TCP
- **THEN** the Owner SHALL ignore it and SHALL NOT open a connection

#### Scenario: The endpoint names the local Owner or is not valid

- **WHEN** `FollowRemoteOwner` carries a non-TCP endpoint (such as the local endpoint or a Unix
  socket) or text that is not a valid TCP endpoint
- **THEN** the Owner SHALL follow no Player owner

### Requirement: A follower connection reads state and sends transport commands only

A connection whose hello advertises `playback-follower` SHALL be a follower. The Player owner SHALL
send it the initial state and the state broadcasts, and SHALL accept from it only playback commands,
playback intents that do not start a run, and stop. It SHALL reject every other command, including a
playback intent that starts a run from item ids, because that replaces the queue. The capability
SHALL be additive within protocol version 10. A peer that does not know it SHALL treat the
connection as an ordinary Client.

#### Scenario: A follower sends a media-key command

- **WHEN** a follower sends pause, next, previous, seek, or stop
- **THEN** the Player owner SHALL act on it under the same authority rules as for a Client

#### Scenario: A follower sends a queue edit

- **WHEN** a follower sends a queue edit
- **THEN** the Player owner SHALL reject it and the queue SHALL NOT change

#### Scenario: Only a follower is connected

- **WHEN** a follower is the only connection to a Player owner
- **THEN** it SHALL continue to receive the status broadcasts

#### Scenario: The remote Player owner is an older build

- **WHEN** a follower connects to a compatible Player owner that predates `playback-follower`
- **THEN** the connection SHALL proceed as an ordinary Client connection
