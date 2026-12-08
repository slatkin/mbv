# subsonic-playback Specification

## Purpose

Defines how a Subsonic track enters a queue, which Player owners and outputs admit it, how the owner turns it into a stream, and what mbv reports back to the Subsonic server.

## Related

- [Subsonic Service](../../../CONTEXT.md#subsonic-service)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Owner admission / Service eligibility](../../../CONTEXT.md#owner-admission--service-eligibility)
- [Audio-only owner](../../../CONTEXT.md#audio-only-owner)
- [Queue slot](../../../CONTEXT.md#queue-slot)
- [Content identity](../../../CONTEXT.md#content-identity)
- [Bound](../../../CONTEXT.md#bound)
- [Service credential](../../../CONTEXT.md#service-credential)
- [Cast receiver](../../../CONTEXT.md#cast-receiver)
- [Session output](../../../CONTEXT.md#session-output)
- [subsonic-service](../subsonic-service/spec.md)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [owner-playback-output](../owner-playback-output/spec.md)
- [unified-playback-queue](../unified-playback-queue/spec.md)

## Requirements

### Requirement: A Subsonic track is its own queue item kind
A Subsonic track SHALL be a queue item of its own kind, with a content identity that names the Subsonic library and the track. The item SHALL carry only identity, display, and playback facts: title, artist, album, duration, the library, group, album, and cover ids, and the track's file suffix as reported by the server, which the Cast output maps to the receiver content type. It SHALL carry no credential, no token, and no stream URL.

#### Scenario: A queue holds mixed kinds
- **WHEN** a queue holds Emby items and Subsonic items
- **THEN** each slot keeps its own kind and identity, and a Subsonic id never matches an Emby id

#### Scenario: A Subsonic item is serialized
- **WHEN** a queue item of the Subsonic kind is written to a ctrl message or to persisted state
- **THEN** the serialized form carries no password, token, salt, or stream URL

### Requirement: A Player owner admits Subsonic items only with its own setup
A Player owner SHALL admit a Subsonic item only when that owner holds the Subsonic setup and credential in its own process. An audio-only owner SHALL admit it, because it is audio. A Client attachment SHALL NOT grant a Subsonic identity to an owner.

#### Scenario: An owner holds the setup
- **WHEN** the owner holds the Subsonic setup and credential and a Subsonic item is submitted
- **THEN** the item enters the Bound queue

#### Scenario: An owner holds no setup
- **WHEN** the owner holds no Subsonic setup and a Subsonic item is submitted
- **THEN** the owner rejects the item with a reason and the queue does not change

### Requirement: Outputs admit Subsonic items by what they can fetch
A Cast receiver SHALL admit a Subsonic item, and the Owner SHALL give it a stream URL that the receiver can fetch. An Emby Session SHALL NOT admit a Subsonic item, because the Emby server cannot play it, and the submission SHALL be refused with a reason and no silent drop.

#### Scenario: Cast plays a Subsonic track
- **WHEN** the playback output is a Cast receiver and a Subsonic item becomes active
- **THEN** the receiver is given a stream URL for the track

#### Scenario: An Emby Session is the output
- **WHEN** the playback output is an Emby Session and a Subsonic item is submitted
- **THEN** the submission is refused with a reason and the queue does not change

### Requirement: The owner builds the stream just in time
The owner SHALL build the stream request for a Subsonic item from its own setup and credential when the item becomes the active slot, with a new salt, and SHALL request the original file with no transcoding. Neither the URL nor its token SHALL be stored, serialized, sent over ctrl, or written to a log.

#### Scenario: A slot becomes active
- **WHEN** a Subsonic slot becomes the active slot
- **THEN** the owner builds a stream URL with a fresh salt and loads it into the player

#### Scenario: A queue is persisted
- **WHEN** the owner saves its queue state
- **THEN** no stream URL, token, or salt is saved

### Requirement: A Subsonic item keeps no resume position
A Subsonic item SHALL start from its beginning whichever way it is reached. It SHALL carry no playback position in a queue, in persisted state, or in a Service refresh, and a Service progress refresh SHALL leave it unchanged.

#### Scenario: A track is replayed
- **WHEN** a Subsonic track that was played part way is played again
- **THEN** it starts at the beginning

### Requirement: Playback is reported with scrobble
The owner that plays a Subsonic item SHALL send one `scrobble` with `submission=false` when the item starts, and one `scrobble` with `submission=true` when the item completes: it ends at the natural end of the file, or it played to at least 95% of its duration. A skipped or stopped item that did not complete SHALL send no submission. A failed report SHALL be logged and SHALL NOT interrupt playback or the queue.

#### Scenario: A track plays to its end
- **WHEN** a Subsonic track starts and then completes
- **THEN** the owner sends a now-playing report at the start and a submission at the completion

#### Scenario: A track ends at its natural end
- **WHEN** a Subsonic track plays until the player reaches the end of the file
- **THEN** the owner sends a submission for it

#### Scenario: A track is skipped early
- **WHEN** the user skips a Subsonic track before it completes
- **THEN** the owner sends no submission for it

#### Scenario: The report fails
- **WHEN** the server does not accept a report
- **THEN** playback continues and the failure is logged

### Requirement: Replacement and removal purge Subsonic items
A different-server Subsonic replacement and a Subsonic removal SHALL remove every Subsonic slot from the affected owner's live and persisted queue, and SHALL stop an active Subsonic item first. Items of other kinds and their order SHALL remain.

#### Scenario: Subsonic is removed
- **WHEN** Subsonic is removed while the queue holds Emby, Feed, and Subsonic slots
- **THEN** only the Subsonic slots leave the queue and the other slots keep their order
