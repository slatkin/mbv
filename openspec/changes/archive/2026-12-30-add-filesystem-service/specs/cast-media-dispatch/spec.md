# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
