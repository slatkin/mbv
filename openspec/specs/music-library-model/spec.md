# music-library-model Specification

## Purpose

Defines the Service-neutral model of a Music library: the rows its shared behaviour reads, the Service-qualified identity of every music target, and the rule that a Music library behaves the same whichever Service supplies its data.

## Related

- [Service](../../../CONTEXT.md#service)
- [Music row](../../../CONTEXT.md#music-row)
- [Artist root](../../../CONTEXT.md#artist-root)
- [Music library reference](../../../CONTEXT.md#music-library-reference)
- [stable-music-library-grouping](../stable-music-library-grouping/spec.md)
- [grouped-music-tree-browser](../grouped-music-tree-browser/spec.md)
- [music-library-hero](../music-library-hero/spec.md)
- [emby-library-aggregation](../emby-library-aggregation/spec.md)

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
The shared Music behaviour SHALL read a group, an album, and a track as Service-neutral rows holding only the facts that it presents: identity, name, artist, year, number, and duration. A row SHALL NOT be, or hold, an item of any Service. Each Service SHALL map its own items to rows at its own boundary and SHALL keep its own items for its own actions.

#### Scenario: A Subsonic album is shown
- **WHEN** a Subsonic album appears in the artist tree
- **THEN** the tree holds a neutral row for it and no Emby item exists for it

### Requirement: Every music target is Service-qualified
Every Music cache entry, selection, command, and action SHALL name its Service and library together with the id of the target. Two ids that are equal and belong to different Services SHALL address different targets. An action SHALL resolve only through the Service that its target names.

#### Scenario: Two Services share an id
- **WHEN** an Emby album and a Subsonic album have the same id text
- **THEN** a play command for one never plays, loads, or selects the other

#### Scenario: A stale target
- **WHEN** a command names a Service and library that no longer exists
- **THEN** mbv performs no music action and logs the stale target

### Requirement: Emby behaviour is unchanged
Moving the Emby Music flow onto the neutral rows SHALL NOT change what an Emby Music library shows or does. Its grouping order, artist identity from `ArtistItems`, artist artwork, tracklists, Hero facts, play, enqueue, shuffle, refresh, aggregation, and library routing SHALL stay as the existing specs state.

#### Scenario: An Emby album with artist ids
- **WHEN** an Emby album carries an `ArtistItems` pair that matches its artist
- **THEN** its artist root keeps that Service artist id and still requests artist artwork

#### Scenario: An Emby aggregate destination
- **WHEN** two Emby Music libraries aggregate
- **THEN** the destination lists the union of their albums as before this change
