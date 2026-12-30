# filesystem-playback Specification

## Purpose

Defines how a Filesystem track plays: its queue item kind, how each Player owner and output admits
and plays it, and how the Owner process shares it over HTTP to a remote Player owner or a Cast
receiver, for playback only and for no other use.

## Related

- [ADR 0019: Player Owners Resolve Service-Backed Playback](../../../docs/adr/0019-player-owners-resolve-service-playback.md)
- [ADR 0053: The Owner Serves Filesystem Tracks for Playback Only](../../../docs/adr/0053-the-owner-serves-filesystem-tracks-for-playback-only.md)
- [Filesystem Service](../../../CONTEXT.md#filesystem-service)
- [Filesystem library](../../../CONTEXT.md#filesystem-library)
- [Shared track](../../../CONTEXT.md#shared-track)
- [QueueItem](../../../CONTEXT.md#queueitem)
- [Content identity](../../../CONTEXT.md#content-identity)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Owner process](../../../CONTEXT.md#owner-process)
- [mbvd](../../../CONTEXT.md#mbvd)
- [Audio-only owner](../../../CONTEXT.md#audio-only-owner)
- [Queue credential](../../../CONTEXT.md#queue-credential)
- [Queue handoff](../../../CONTEXT.md#queue-handoff)
- [Direct remote control](../../../CONTEXT.md#direct-remote-control)
- [Cast receiver](../../../CONTEXT.md#cast-receiver)
- [Session](../../../CONTEXT.md#session)
- [Client](../../../CONTEXT.md#client)
- [filesystem-service](../filesystem-service/spec.md)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [cast-media-dispatch](../cast-media-dispatch/spec.md)

## Requirements

### Requirement: A Filesystem track is its own queue item kind
A Filesystem track SHALL be a queue item of its own kind. Its content identity SHALL name the machine that holds the file, the library folder, and the track's path relative to that folder. The item SHALL carry display facts (title, artist, album, duration) and the file extension, which the Cast output maps to the receiver content type. It SHALL carry a share only in its shared form.

#### Scenario: A queue holds mixed kinds
- **WHEN** a queue holds Subsonic items and Filesystem items
- **THEN** each slot keeps its own kind and identity, and a Filesystem identity never matches a Subsonic identity

#### Scenario: The same file is queued two times
- **WHEN** the user enqueues one Filesystem track two times
- **THEN** the queue holds two slots with the same content identity and distinct slot identities

### Requirement: An owner plays the file on its machine and the share elsewhere
A Player owner on the machine that holds the file SHALL play the file at its path only when an added Filesystem folder contains the file, the Filesystem Service is enabled, and the file is a readable audio file. An owner with no such folder, or with the Filesystem Service disabled, SHALL play no local file. Any other Player owner, and an owner that plays no local file, SHALL play the item's share URL when the item carries one. With neither, the item SHALL be unplayable.

#### Scenario: The origin Owner plays a track
- **WHEN** the per-user Owner process on the machine that holds the file plays a Filesystem track in an added folder
- **THEN** mpv opens the file at its path and no listener opens

#### Scenario: A readable file outside the folders plays its share
- **GIVEN** the item's file lies in no added folder, or the Filesystem Service is disabled, and the item carries a share
- **WHEN** the per-user Owner process plays the track
- **THEN** mpv opens the share URL and no local file

#### Scenario: A remote owner plays a shared track
- **WHEN** packaged `mbvd` on another machine reaches a shared Filesystem track
- **THEN** it plays the share URL

#### Scenario: Take returns shared tracks to their machine
- **GIVEN** a peer plays a queue of tracks that this machine shared
- **WHEN** the user takes that queue to the local Owner
- **THEN** the local Owner plays each track from its file on disk, because an added folder holds each one

### Requirement: A Player owner admits a Filesystem track it can play
A Player owner SHALL admit a Filesystem track only when it can play it by the rule above and the submitting peer negotiated Filesystem item transport. Packaged `mbvd` SHALL admit a shared Filesystem track with no Queue credential. An audio-only owner SHALL admit it, because it is audio. A track that the owner cannot play SHALL be rejected with a reason, and no item SHALL drop silently.

#### Scenario: An unshared track reaches a remote owner
- **WHEN** a queue edit that carries a Filesystem track with no share reaches a Player owner on another machine
- **THEN** the owner rejects the edit with a reason that names Filesystem and its queue does not change

#### Scenario: A shared track reaches packaged mbvd
- **WHEN** a queue edit with no Queue credential adds a shared Filesystem track to packaged `mbvd`
- **THEN** the track enters its Bound queue

### Requirement: A failed fetch of a shared track is reported
When a Player owner cannot fetch a shared track, it SHALL report the item by name as a load failure. On an explicit play or jump it SHALL load nothing else. On an advance after a natural end it SHALL step to the next slot of its play order.

#### Scenario: The origin Owner restarted
- **GIVEN** packaged `mbvd` holds shared tracks and the Owner process that shared them restarted
- **WHEN** `mbvd` advances to one of those tracks after a natural end
- **THEN** `mbvd` reports the track as not playable and steps to the next slot

### Requirement: Outputs admit Filesystem tracks by what they can fetch
A Cast receiver SHALL admit a Filesystem track. When the Owner's machine holds the file, the Owner SHALL share the track and give the receiver the share URL on the local address that reaches that receiver. When another machine shared the track, the Owner SHALL give the receiver the item's share URL. An Emby Session SHALL NOT admit a Filesystem track, and the submission SHALL be refused with a reason and no silent drop.

#### Scenario: Cast plays a Filesystem track
- **WHEN** the playback output is a Cast receiver and a Filesystem track whose file is on the Owner's machine becomes active
- **THEN** the Owner shares the track and the receiver is given its share URL

#### Scenario: An Emby Session is the output
- **WHEN** the playback output is an Emby Session and a Filesystem track is submitted
- **THEN** the submission is refused with a reason and the queue does not change

### Requirement: A Filesystem track keeps no resume position and reports no play
A Filesystem track SHALL start from its beginning whichever way it is reached. It SHALL carry no playback position in a queue or in persisted state, and its play SHALL be reported to no Service.

#### Scenario: A track is replayed
- **WHEN** a Filesystem track that was played part way is played again
- **THEN** it starts at the beginning

### Requirement: A Client shares Filesystem tracks before it sends them elsewhere
Before a Client sends Filesystem tracks to a Player owner other than its local Owner, by any queue edit, Queue handoff, or routed play, it SHALL get a share from its local Owner for each track whose file this machine holds, giving the local address of its connection to that owner, and SHALL send the shared form. When a share fails, the Client SHALL send nothing and SHALL report the failure.

#### Scenario: Play to a connected peer
- **GIVEN** the Client is connected to a peer by Direct remote control
- **WHEN** the user plays a Filesystem album
- **THEN** the Client gets a share for each track from its local Owner and sends the shared tracks to the peer

#### Scenario: Queue handoff with Filesystem tracks
- **WHEN** the user hands off a local queue that holds Filesystem tracks to a peer
- **THEN** the replacement that reaches the peer holds the shared form of each Filesystem track

#### Scenario: The local Owner cannot share
- **WHEN** the local Owner refuses a share for a track of the submission
- **THEN** the Client sends nothing to the peer and reports which track could not be shared

### Requirement: A Client replaces an earlier share of its own tracks
When a track whose file this machine holds already carries a share, the Client SHALL get a new share for it before it sends the track to another Player owner, and the new share SHALL replace the earlier one. A track that another machine shared SHALL keep its share.

#### Scenario: A taken queue is handed off again
- **GIVEN** the user took a queue of shared tracks back to the local Owner, and the Owner process restarted
- **WHEN** the user hands off that queue to a peer
- **THEN** the replacement that reaches the peer holds new shares that the running Owner minted

### Requirement: Only the local Owner shares and only over its Unix socket
The per-user Owner process SHALL accept a share request only on its Unix socket. It SHALL NOT accept one over TCP. Packaged `mbvd` SHALL NOT share. The Owner SHALL share only a readable audio file inside a folder of its enabled Filesystem Service, and SHALL refuse any other path with a reason.

#### Scenario: A share request arrives over TCP
- **WHEN** a peer sends a share request to the Owner's TCP control listener
- **THEN** the Owner refuses it and opens no listener

#### Scenario: The first share after an Owner start
- **GIVEN** the configuration holds a readable Filesystem folder and the Owner process just started
- **WHEN** a Client asks for a share of a track in that folder, with no setup change since the start
- **THEN** the Owner shares the track

#### Scenario: A path outside every folder
- **WHEN** a share request names a file that is in no added folder
- **THEN** the Owner refuses it with a reason and mints no token

### Requirement: The share listener opens on demand on one address
The Owner SHALL open no share listener until its first share for an address. It SHALL then bind a listener only on that local address, at a port the system picks, and SHALL reuse it for later shares on that address. A share URL SHALL name that address, that port, and the track's token.

#### Scenario: No track was ever shared
- **WHEN** the Owner process runs and plays Filesystem tracks only from disk
- **THEN** it binds no share listener

#### Scenario: The first share
- **WHEN** the Client asks for the first share for a peer reached through one local address
- **THEN** the Owner binds a listener on that address only and returns share URLs on it

### Requirement: The share listener serves only the bytes of shared tracks
The listener SHALL answer only a GET or HEAD request for the token of a shared track, with that track's bytes and byte-range support. It SHALL answer every other request with not found. It SHALL serve no listing, artwork, tag, or other file. A token SHALL be random and unguessable. The Owner SHALL keep its tokens only in memory and SHALL write no token to a log.

#### Scenario: A seek on a shared track
- **WHEN** a remote player requests a byte range of a shared track
- **THEN** the listener answers with that range

#### Scenario: One player does not read its answer
- **GIVEN** a paused player holds an answer of the listener open
- **WHEN** another request for a shared track arrives on that listener
- **THEN** the listener answers it with no wait for the paused player

#### Scenario: An unknown token
- **WHEN** a request names a token that the Owner did not mint
- **THEN** the listener answers not found and sends no file bytes

#### Scenario: A guess at another file
- **WHEN** a request names a path that is not a token
- **THEN** the listener answers not found

### Requirement: Shares end with the Owner, the folder, or the Service
Every token of a folder SHALL end when that folder is removed. Every token SHALL end and every share listener SHALL close when the Owner process exits, when the last folder is removed, or when the Filesystem Service is disabled. No token or listener state SHALL be persisted, so no share outlives the Owner process.

#### Scenario: The folder is removed
- **GIVEN** tracks of a folder are shared to a peer
- **WHEN** the user removes that folder
- **THEN** the listener answers not found for those tracks

#### Scenario: The Owner process exits
- **WHEN** the Owner process exits and starts again
- **THEN** no share listener is open and no earlier token is valid

### Requirement: A Client shows a Filesystem track's art only from its own disk
A Client SHALL show the art of a Filesystem track in a queue row only when its machine holds the file, by the album artwork rule of the Filesystem library. Any other Client SHALL show the media-kind placeholder. The title, artist, and album SHALL show on every Client.

#### Scenario: A Client on another machine shows a shared track
- **WHEN** a Client on another machine shows the queue of a Player owner that holds a shared Filesystem track
- **THEN** the row shows the title, artist, and album with the media-kind placeholder
