# music-library-model Specification

## Purpose

Defines the Service-neutral model of a Music library: the rows its shared behaviour reads, the Service-qualified identity of every music target, the rule that a Music library behaves the same whichever Service supplies its data, and the rule that an aggregate destination acts on the albums of every member.

## Related

- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [ADR 0047: Music Libraries Share a Service-Neutral Row Model](../../../docs/adr/0047-music-libraries-share-a-service-neutral-row-model.md)
- [Service](../../../CONTEXT.md#service)
- [Music Service](../../../CONTEXT.md#music-service)
- [Music row](../../../CONTEXT.md#music-row)
- [Music library reference](../../../CONTEXT.md#music-library-reference)
- [Artist root](../../../CONTEXT.md#artist-root)
- [Aggregate destination](../../../CONTEXT.md#aggregate-destination)
- [Member library](../../../CONTEXT.md#member-library)
- [Library route](../../../CONTEXT.md#library-route)
- [stable-music-library-grouping](../stable-music-library-grouping/spec.md)
- [grouped-music-tree-browser](../grouped-music-tree-browser/spec.md)
- [music-library-hero](../music-library-hero/spec.md)
- [emby-library-aggregation](../emby-library-aggregation/spec.md)
- [subsonic-music-library](../subsonic-music-library/spec.md)
- [filesystem-music-library](../filesystem-music-library/spec.md)

## Requirements

### Requirement: Every Service's Music library behaves alike
A Music library of any Service that supplies one SHALL present the Grouped Music behaviour of `stable-music-library-grouping`, `grouped-music-tree-browser`, and `music-library-hero`: groups, the artist tree, the Hero, play, enqueue, shuffle, and refresh. The only differences SHALL be the data that the Service supplies, and the absence of a feature the Service cannot supply.

#### Scenario: Two Services supply a Music library
- **WHEN** an Emby Music library and a Subsonic Music library hold the same albums
- **THEN** both show the same artist tree order, the same Hero facts, and the same play, enqueue, and shuffle actions

#### Scenario: A Service supplies no artist identity
- **WHEN** a Service supplies no artist id for an album
- **THEN** the album belongs to a deterministic fallback artist root, as the `grouped-music-tree-browser` spec states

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

### Requirement: Emby behaviour is unchanged
Moving the Emby Music flow onto the neutral rows SHALL NOT change what an Emby Music library shows or does. Its grouping order, artist identity from `ArtistItems`, artist artwork, tracklists, Hero facts, play, enqueue, shuffle, refresh, aggregation, and library routing SHALL stay as the existing specs state.

#### Scenario: An Emby album with artist ids
- **WHEN** an Emby album carries an `ArtistItems` pair that matches its artist
- **THEN** its artist root keeps that Service artist id and still requests artist artwork

#### Scenario: An Emby aggregate destination
- **WHEN** two Emby Music libraries aggregate
- **THEN** the destination lists the union of their albums as before this change
