# cast-media-dispatch Specification

## Purpose

Determines what a Google Cast receiver is actually given for a queue item — the media URL
it will fetch and the subtitle tracks it will render — and which items cannot be cast at
all.

## Related

- [ADR 0019: Player Owners Resolve Service-Backed Playback](../../../docs/adr/0019-player-owners-resolve-service-playback.md)
- [ADR 0053: The Owner Serves Filesystem Tracks for Playback Only](../../../docs/adr/0053-the-owner-serves-filesystem-tracks-for-playback-only.md)
- [Cast receiver](../../../CONTEXT.md#cast-receiver)
- [Uncastable](../../../CONTEXT.md#uncastable)
- [QueueItem](../../../CONTEXT.md#queueitem)
- [Filesystem Service](../../../CONTEXT.md#filesystem-service)
- [Shared track](../../../CONTEXT.md#shared-track)
- [cast-session-control](../cast-session-control/spec.md)
- [owner-playback-output](../owner-playback-output/spec.md)
- [filesystem-playback](../filesystem-playback/spec.md)

## Requirements

### Requirement: The receiver fetches media directly

mbv SHALL provide the receiver with a media URL that the receiver retrieves itself. mbv
SHALL NOT proxy media bytes and SHALL NOT bind a listening network socket to serve media,
with one exception: the Owner process serves a shared Filesystem track from its share
listener, because no other host holds that file. Any credential required to retrieve the
media SHALL be carried within the URL.

#### Scenario: Source requires authentication

- **WHEN** an item's media origin requires a credential
- **THEN** mbv supplies a URL that carries that credential
- **AND** SHALL NOT rely on request headers that only mbv would have applied

#### Scenario: Credential cannot be carried in the URL

- **WHEN** an item's media can only be retrieved using a request header
- **THEN** mbv SHALL report the item as uncastable

#### Scenario: A server item is cast

- **WHEN** an Emby, Audiobookshelf, Subsonic, or Feed item is dispatched to a cast target
- **THEN** mbv binds no listening socket for it

### Requirement: Emby media URLs are negotiated for the receiver

For Emby items, mbv SHALL request playback information using a device profile describing
the receiver's capabilities, and SHALL use the media URL the server returns. mbv SHALL NOT
decide locally whether the item direct-plays or is transcoded.

#### Scenario: Item is directly playable by the receiver

- **WHEN** the server reports the item is playable under the supplied device profile
- **THEN** mbv provides the direct media URL to the receiver

#### Scenario: Item requires transcoding

- **WHEN** the server reports the item is not playable under the supplied device profile
- **THEN** mbv provides the server-supplied transcoding URL to the receiver

#### Scenario: Playback information cannot be obtained

- **WHEN** the request for playback information fails
- **THEN** mbv SHALL report the item as uncastable and SHALL NOT guess a URL

### Requirement: Feed and Audiobookshelf podcast items use their existing media URLs

For feed entries and Audiobookshelf podcast episodes, mbv SHALL provide the receiver with
the media URL those sources already resolve to, without negotiating an alternative
rendition.

#### Scenario: Feed enclosure is dispatched

- **WHEN** a feed entry with a media URL is dispatched to a cast target
- **THEN** mbv provides that URL to the receiver unchanged

#### Scenario: Feed entry has no media URL

- **WHEN** a feed entry has no media URL that a receiver could retrieve
- **THEN** mbv SHALL report the item as uncastable

#### Scenario: Receiver rejects the media

- **WHEN** the receiver reports it cannot play the supplied media
- **THEN** mbv surfaces the failure to the user and SHALL NOT silently skip the item

### Requirement: Audiobookshelf books are not castable

mbv SHALL report a multi-file Audiobookshelf book as uncastable and SHALL NOT load it onto a cast target. A book's position is defined across its whole timeline, and a receiver reports position only within the file it is playing, which cannot be written back as a book position without corrupting the stored resume point.

#### Scenario: Book is played to a cast target

- **WHEN** the user plays an Audiobookshelf book while a cast target is the active output
- **THEN** mbv reports the item as uncastable and does not load it
- **AND** SHALL NOT modify the book's stored position

#### Scenario: Selection mixes books and castable items

- **WHEN** the queue that a receiver plays contains both an Audiobookshelf book and castable items
- **THEN** the castable items play on the receiver and the book is reported as uncastable when the owner reaches it

### Requirement: Uncastable items are surfaced, not silently dropped

When the owner finds that the item of a slot cannot be cast, it SHALL tell the user which item and why, and SHALL NOT substitute a different item for an explicit play or fail silently. On an explicit play or jump, the owner SHALL load nothing. On an advance after a natural end, the owner SHALL report the item and step to the next slot of its play order.

#### Scenario: Item is uncastable

- **WHEN** the owner finds that an item cannot be loaded onto the active receiver
- **THEN** mbv presents a message naming the item and the reason

#### Scenario: User plays an uncastable slot

- **WHEN** the user plays or jumps to an uncastable slot while a receiver is the output
- **THEN** mbv names the item and the reason
- **AND** the receiver is given nothing new

#### Scenario: Advance reaches an uncastable slot

- **WHEN** the active item finishes on the receiver and the next slot is uncastable
- **THEN** mbv names that item and the reason
- **AND** the owner loads the next castable slot after it

### Requirement: Text subtitles are not delivered to cast targets in v1

mbv SHALL NOT deliver text-based subtitle tracks to a cast receiver. Image-based subtitles
SHALL instead be rendered into the video by the server, since that decision is made through
the device profile and does not depend on cast-protocol track support. (v1 gap: the cast
sender library in use has no wire primitive for Cast media tracks; see design.md Risks.)

#### Scenario: Item has text subtitles

- **WHEN** an item with text-based subtitles is dispatched to a cast target
- **THEN** mbv does not supply those subtitles as tracks
- **AND** the item plays without subtitles

#### Scenario: Item has image-based subtitles

- **WHEN** an item with image-based subtitles is dispatched with subtitles enabled
- **THEN** mbv requests a rendition with the subtitles rendered into the video

#### Scenario: Item has no subtitles

- **WHEN** an item has no subtitles
- **THEN** mbv supplies no subtitle tracks and SHALL NOT request a rendition change

### Requirement: Filesystem tracks use their share URL

For a Filesystem track whose file the Owner's machine holds, the Owner SHALL share the track on
the local address that reaches the receiver and SHALL provide that share URL to the receiver.
For a Filesystem track that another machine shared, the Owner SHALL provide the item's share
URL as it is. In both cases the receiver SHALL get the content type that the track's file
extension maps to. When the share fails, or the track has no share and its file is not on the
Owner's machine, the Owner SHALL report the item as uncastable.

#### Scenario: A Filesystem track is dispatched

- **WHEN** a Filesystem track whose file is on the Owner's machine becomes the active slot while
  a Cast receiver is the output
- **THEN** the receiver is given the track's share URL and a content type from its extension

#### Scenario: A track shared from another machine is dispatched

- **GIVEN** a peer Owner holds a Filesystem track that another machine shared
- **WHEN** that track becomes the active slot while a Cast receiver is the peer's output
- **THEN** the receiver is given the item's share URL
- **AND** the peer Owner binds no share listener for it

#### Scenario: The share fails

- **WHEN** the Owner cannot share the track, for example because its folder was removed
- **THEN** mbv reports the item as uncastable
