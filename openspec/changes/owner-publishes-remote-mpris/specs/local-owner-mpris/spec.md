# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: A Client attached to the local Owner publishes no MPRIS`
- TO: `### Requirement: A Client publishes no MPRIS`

## MODIFIED Requirements

### Requirement: A Client publishes no MPRIS

A Client SHALL NOT hold any MPRIS bus name, whatever Player owner it controls.

#### Scenario: Two local Clients

- **WHEN** two Clients are attached to the local Owner
- **THEN** MPRIS consumers SHALL see one mbv player, published by the Owner

#### Scenario: A Client controls a remote Player owner

- **WHEN** a Client controls a remote Player owner that plays
- **THEN** the Client SHALL hold no MPRIS bus name
- **AND** the local Owner SHALL publish the remote playback

### Requirement: The packaged daemon publishes no MPRIS

The packaged daemon `mbvd` SHALL NOT start an MPRIS publisher. It runs as a system service
without a user desktop session. A local Owner that follows it publishes its playback.

#### Scenario: mbvd runs headless

- **WHEN** `mbvd` starts as a system service
- **THEN** it SHALL NOT hold any MPRIS bus name
- **THEN** its playback behavior SHALL be unaffected

### Requirement: A missing MPRIS is not an error

When the Owner cannot claim or serve an MPRIS name — no session bus, or the build runs in a test
process — it SHALL keep running normally. mbv SHALL NOT warn the user on the terminal, on either
the Owner or the Client side.

#### Scenario: Headless host

- **WHEN** the Owner starts over SSH or on a bare terminal with no session bus
- **THEN** the Owner SHALL run and play normally with no MPRIS publisher

## REMOVED Requirements

### Requirement: A Client that controls a remote Player owner publishes it

**Reason**: The published playback ended with the window, while the remote playback continued.
**Migration**: The local Owner publishes the followed Player owner under
`org.mpris.MediaPlayer2.mbv.remote`. A consumer that matched `org.mpris.MediaPlayer2.mbv.instance*`
matches that name instead.

### Requirement: Local playback wins over remote publishing

**Reason**: The rule moves from the Client to the local Owner, which always knows its own status, and
the player now also goes away when remote playback stops.
**Migration**: *The followed player shows only for active remote playback* holds the new rule.

## ADDED Requirements

### Requirement: The local Owner publishes the followed Player owner

The local Owner process SHALL publish the remote Player owner that it follows as a second MPRIS
player under `org.mpris.MediaPlayer2.mbv.remote`. Under that name it SHALL publish the followed
owner's playback status and now-playing metadata, and it SHALL send transport commands to that
owner. `org.mpris.MediaPlayer2.mbv` SHALL always publish local playback only.

#### Scenario: The last Client exits while a remote Player owner plays

- **WHEN** Stay-alive keeps the local Owner running, a remote Player owner plays, and the last
  Client exits or crashes
- **THEN** `org.mpris.MediaPlayer2.mbv.remote` SHALL stay on the session bus without a gap
- **THEN** pause, play, next, previous, seek, and stop from an MPRIS consumer SHALL act on the
  remote Player owner

#### Scenario: The track changes with no Client attached

- **WHEN** the followed Player owner moves to the next item while no Client is attached
- **THEN** the followed player SHALL publish the new item's metadata

### Requirement: The followed player shows only for active remote playback

The local Owner SHALL hold the followed player's name exactly while its link to the followed Player
owner is live, that owner's playback is playing or paused, and the local playback status is not
`Playing`. The rule SHALL be the same with and without an attached Client.

#### Scenario: Remote playback while local playback is idle

- **WHEN** the followed Player owner plays and local playback is stopped or paused
- **THEN** the Owner SHALL hold the followed player's name
- **THEN** a transport command sent to that name SHALL act on the followed Player owner

#### Scenario: Remote playback is paused

- **WHEN** the followed Player owner pauses and local playback is not `Playing`
- **THEN** the followed player SHALL stay on the bus with the `Paused` status

#### Scenario: Local playback starts

- **WHEN** the local playback status becomes `Playing`
- **THEN** the followed player SHALL leave the bus
- **THEN** it SHALL come back when local playback stops being `Playing` and the followed Player
  owner still plays or is paused

#### Scenario: Remote playback stops and starts again

- **GIVEN** no Client is attached to the local Owner
- **WHEN** the followed Player owner stops
- **THEN** the followed player SHALL leave the bus
- **WHEN** that Player owner starts playback again, from any source
- **THEN** the followed player SHALL come back

### Requirement: The Client's remote target decides what the Owner follows

The local Owner SHALL follow the remote Player owner that its attached Client controls, through
Direct remote control or a Library route. It SHALL follow at most one. It SHALL stop when the
Client leaves that owner for local playback or for another playback target, and SHALL change when
the Client moves to a different remote Player owner. The exit of a Client SHALL NOT change what the
Owner follows.

#### Scenario: The user disconnects from the device

- **WHEN** the user disconnects the Client from the remote Player owner
- **THEN** the Owner SHALL close its link and the followed player SHALL leave the bus
- **THEN** playback on the remote Player owner SHALL continue

#### Scenario: The user connects to another device

- **WHEN** the Client moves from one remote Player owner to another
- **THEN** the Owner SHALL follow the second one only

#### Scenario: A new window starts on local playback

- **GIVEN** the last window closed while it controlled a remote Player owner
- **WHEN** a new window starts and does not connect to that owner
- **THEN** the Owner SHALL continue to follow it

#### Scenario: The local Owner restarts

- **WHEN** the local Owner process starts
- **THEN** it SHALL follow no Player owner until a Client controls one

### Requirement: The Owner recovers a lost link

When its link to the followed Player owner ends without a request from a Client, the local Owner
SHALL remove the followed player from the bus and SHALL try to connect again until it succeeds or a
Client changes what it follows. A Client that returns to local playback because the connection was
lost SHALL NOT end the follow.

#### Scenario: The network drops and returns

- **WHEN** the connection to a playing followed Player owner drops
- **THEN** the followed player SHALL leave the bus
- **WHEN** the network returns and that owner still plays
- **THEN** the followed player SHALL come back with no user action

#### Scenario: The remote daemon restarts

- **WHEN** the followed Player owner shuts down and starts again
- **THEN** the local Owner SHALL connect to it again

### Requirement: The Owner supplies its players' cover art

For each player it publishes, the local Owner SHALL publish the playing item's cover art as a local
file. When no cached image exists, it SHALL fetch the art with the user's own Service setups,
whether or not a Client is attached. The published value SHALL contain no credential and no server
URL. An item with no art, or whose Service is not set up, SHALL publish no art.

#### Scenario: Art follows a track change with no window

- **WHEN** a player that the Owner publishes moves to an item whose art is not cached, and no Client
  is attached
- **THEN** the Owner SHALL fetch the art and publish it for that item

#### Scenario: The previous item's art

- **WHEN** a player moves to an item whose art is not available yet
- **THEN** that player SHALL NOT publish the art of the previous item

#### Scenario: The fetch fails

- **WHEN** the art of the playing item cannot be fetched
- **THEN** the player SHALL publish its other metadata without art
- **THEN** playback and media keys SHALL be unaffected
