# Spec Delta

## ADDED Requirements

### Requirement: An aggregate destination acts on every member's albums
In a Music destination that aggregates two or more libraries, show, menu, play, enqueue, and shuffle SHALL act on an album or track of any member in the same way as on one of the first member. The action SHALL name the member library that holds the album, and the library route SHALL come from that member. This SHALL hold for every Service that supplies a Music library.

#### Scenario: Show an album of the second folder
- **WHEN** two Subsonic folders aggregate and the user activates an album of the second folder
- **THEN** the Hero shows that album

#### Scenario: Open the menu of an album of the second member
- **WHEN** two Music libraries of one Service aggregate and the user opens the menu of an album of the second library
- **THEN** the menu holds the same entries as the menu of an album of the first library

#### Scenario: Play an album of a routed second folder
- **WHEN** two Subsonic folders aggregate, only the second folder has a library route, and the user plays an album of the second folder
- **THEN** the album plays on that route and its queue items name the second folder

#### Scenario: Enqueue a track of the second folder
- **WHEN** two Subsonic folders aggregate and the user enqueues a track of the second folder
- **THEN** the added queue items name the second folder

#### Scenario: An album that no member holds
- **WHEN** a command names an album that no member of the destination holds
- **THEN** the Hero keeps the item that it shows, and the menu is empty

## MODIFIED Requirements

### Requirement: Music rows carry no Service item
The shared Music behaviour SHALL read a group, an album, and a track as Service-neutral rows holding only the facts that it presents: identity, name, artist, year, number, and duration. A row and a play or enqueue target SHALL NOT be, or hold, an item of any Service. Each Service SHALL map its own items to rows at its own boundary, and SHALL find its own items from the ids that a target names.

#### Scenario: A Subsonic album is shown
- **WHEN** a Subsonic album appears in the artist tree
- **THEN** the tree holds a neutral row for it and no Emby item exists for it

#### Scenario: A track is played in a library of any Service
- **WHEN** the user plays a track of an album or of an artist page
- **THEN** the play target names the track and its albums by id, and the Service of the library builds the queue items

### Requirement: Every music target is Service-qualified
Every Music cache entry, selection, command, action, and library shape SHALL name its Service and library together with the id of the target. Two ids that are equal and belong to different Services SHALL address different targets. An action SHALL resolve only through the Service that its target names.

#### Scenario: Two Services share an id
- **WHEN** an Emby album and a Subsonic album have the same id text
- **THEN** a play command for one never plays, loads, or selects the other

#### Scenario: Two Services share a library id
- **WHEN** an Emby Music library and a Subsonic folder have the same id text, and the Subsonic folder takes the album-only shape as a member of an aggregate
- **THEN** the Emby library keeps its configured shape

#### Scenario: One Service's setup is replaced
- **WHEN** an Emby Music library has the album-only shape as a member of an aggregate, and the Subsonic setup is replaced or removed
- **THEN** the Emby library keeps the album-only shape

#### Scenario: A stale target
- **WHEN** a command names a Service and library that no longer exists
- **THEN** mbv performs no music action and logs the stale target
