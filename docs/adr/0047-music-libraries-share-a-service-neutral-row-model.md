---
status: accepted
---

# Music Libraries Share a Service-Neutral Row Model

Music is the one content kind that more than one Service serves: Emby serves
it today, and Subsonic joins as the second Service on the Music seam. The
shared Music flow reads Service-neutral rows, and each Service maps its own
items to those rows at its own edge. This applies
[ADR 0018](0018-service-independent-interactive-architecture.md) to Music:
the Services meet at the neutral rows and at `QueueItem` construction, and
nowhere else. ADR 0018's rule stands, so the seam is music-only: no shared
browse model, no shared catalog, no provider trait for the other content
kinds, and no `MusicSource` trait for Music itself.

## Context

The Music flow was `EmbyItem` end to end. The GUI store held
`Vec<EmbyItem>`, the grouping functions and the Hero producers were typed
over `&[EmbyItem]`, and the Music caches keyed by a bare id string. Two
Services with equal ids would collide in those caches, in the collection
stores, and in the list interaction state, and the second Service would
inherit Emby's browse assumptions — the coupling ADR 0018 removed at
startup. The facts the shared flow already reads are Service-neutral: ids,
names, years, and durations.

The Emby-typed grouping state that no Client read made the flow wider than
its readers: `BrowseLevel.music_grouping`, `MusicGroupingState`,
`MusicGroupCandidate`, `GroupedAlbumCatalog` and its builders, the
artist-detail cache and projection, and the wide projection. The decision
removes them with their tests instead of porting them. The items the shared
flow still reads — `ArtistKey`, `group_album_plan`,
`sorted_group_album_order`, the level fill state, and the fill and warm-up —
become neutral-typed.

## Decision

- **The neutral crate `mbv-music-model` owns the rows.** `MusicGroup`,
  `MusicAlbum`, `MusicArtistRef`, and `MusicTrack` are plain data. `MusicKey`
  (Service kind plus id) is the identity of any group, album, or track, and
  `MusicLibraryRef` (Service kind plus library id) is the identity of a Music
  library. The crate depends on `mbv-queue` for `ServiceKind` only, so each
  provider crate maps to the rows without a cycle: `mbv-emby` maps from
  `EmbyItem`, and `mbv-subsonic` maps from its own entries. `mbv-ui-model`
  depends on the rows, not the reverse.
- **Service-owned state, neutral reads.** Each Service keeps its own concrete
  items. Emby keeps its `EmbyItem` track cache, because its queue items are
  built from them, and Subsonic keeps its own entries. The App methods the
  shared flow calls — `music_groups`, `music_fetch_group_albums`,
  `music_album_tracks`, `music_fill_level`, `play_music`, and
  `enqueue_music` — dispatch on `MusicLibraryRef.service` with an exhaustive
  `match`. A read returns owned rows built from the Service's own cache at
  read time.
- **Service-qualified identity everywhere.** The caches both Services share
  key by `MusicKey`. The GUI addresses a Music destination with
  `MusicDestination { service, lib_idx }`, where `lib_idx` indexes that
  Service's own libraries, and keys its collection stores by the
  destination. The destination's list id is `music:{service}:{lib_idx}`, so
  equal library indexes of two Services never share a list's interaction
  state. Every Music command that names an album, an artist, or a track also
  names the `MusicLibraryRef`, and the core resolves its ids only inside that
  library's stores. A stale `MusicLibraryRef` logs and does nothing.
- **Subsonic is the second Service on the seam.** Its provider maps its
  folder-view entries to the same rows, its tracks enter a queue as
  `QueueItem::Subsonic`, and its level fill reuses the neutral fill state.
  Subsonic sets the shape for a third Music Service: another provider maps to
  the rows and adds its dispatch arms, and the shared flow does not change.

## Considered options

- **Keep `EmbyItem` in the shared flow and widen it per Service
  (rejected).** A second Service would need an Emby-shaped item to enter the
  flow, which repeats the coupling ADR 0018 removed.
- **One trait with a method per read (rejected).** It would hide the
  Emby-only `EmbyItem` cache needs behind dynamic dispatch, and ADR 0018
  prefers exhaustive dispatch, so a new Service is a compiler audit and not a
  default branch.
- **An enum of concrete items with accessors, as `QueueItem` has
  (rejected).** It keeps `EmbyItem` inside the shared flow, which the row
  model exists to stop.

## Consequences

Adding a Music Service is a mapping plus dispatch arms. The neutral rows
carry no Service's shape, so no retype reaches the GUI's grouping, Hero, or
playback paths, and equal ids of two Services stay distinct because every
identity and cache key carries the Service.

The seam bounds Music behaviour to Music. Emby's own navigation helpers and
the non-Music Library, Shows, and Home flows stay Service-typed, and no other
content kind joins the row model.

## Amendment (close-music-model-seam)

- **The identities hold a [Music Service](../../CONTEXT.md#music-service).**
  `MusicKey.service` and `MusicLibraryRef.service` have the type
  `MusicService`, a closed enum of `Emby`, `Subsonic`, and `Filesystem` that
  `mbv-music-model` owns. This replaces the *Service kind* wording above.
  `MusicService::kind()` is the only conversion. No conversion from
  `ServiceKind` to `MusicService` exists, because a caller that holds a
  Service kind already has an exhaustive match.
- **An id is unique in its Music Service.** Emby ids and Subsonic ids are
  unique in their own Service, and Filesystem qualifies every id to its
  absolute path. Equal ids of two Music Services therefore never name one
  row.
- **A play target holds ids only.** `MusicTarget` is `Albums(Vec<String>)`,
  `AlbumTrack { album_id, track_id }`, or
  `ArtistTrack { album_ids, track_id }`. It names no Music Service and holds
  no Service's item. The Music Service that the destination names resolves
  the ids in its own caches and builds its own `QueueItem`s. The GUI maps a
  row to a target with no Service branch, so no playback rule for a Music
  Service sits in the GUI.
