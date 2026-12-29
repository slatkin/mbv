# Invariant 40 — Every art surface names each Service's own cover source

**Scope:** the artwork projections that resolve one item's art from its Service's ids: the queue
card (`crates/mbv-client-core/src/app/state/projection/card.rs`), the Library rows and Hero
(`crates/mbv-gui/src/gui_core/gui_library/artwork.rs`), and MPRIS, which the Owner's art resolver
answers for both of its publishers (`crates/mbv-owner/src/art_resolver.rs`). Landed by the Subsonic
queue-card report: a Subsonic track played to a packaged `mbvd` painted the album cover in the Hero
and the placeholder in the Queue panel.

## The invariant

A surface that paints an item's artwork SHALL resolve the cover source of every Service that holds
one, or paint that surface's documented placeholder. Adding a Service, or a new art surface, SHALL
add the missing arms to every projection before the Service's art ships.

## Why it matters

The projections select by item kind, and an unmatched kind falls through to the placeholder. A
missing arm therefore compiles, logs nothing, and paints exactly what an item with no art paints.
No type, no test, and no gate names the absence.

Subsonic shipped with row art and Hero art but no queue-card arm: the card matched `QueueItem::Emby`
and `QueueItem::Audiobookshelf` only, so every Subsonic track's card painted the bundled
placeholder while the Hero beside it showed the album's cover, whether the track played locally or
on `mbvd`.

## How the code upholds it today

- The queue card dispatches Service covers after the Emby source: `project_service_cover` matches
  `QueueItem::Subsonic` to `project_subsonic_cover` (the album's cover id, fetched through
  `App::subsonic_music_cover_key` at the `Hero` rendition), and both `AudiobookshelfItem` variants
  to `project_audiobookshelf_cover`. Every other kind keeps the placeholder.
- The Hero branches on the destination's Service: `library_artwork` sends Subsonic to
  `subsonic_album_art`, which fetches the album folder's own cover id under the destination
  library's id. The same `subsonic:{library_id}:{cover_id}:{size}` key at the Hero size serves both
  surfaces, so the card paints an entry the Hero already fetched.
- The Music row projection fetches the `Row` rendition under the same key namespace, and the GUI
  reads whatever key the core named: `App::queue_card_artwork` answers the cache entry, so no
  window file builds or parses an art key.
- Only the server's ids and the requested size enter a key; no credential, token, or salt does.
- MPRIS names each Service's cover source. The publisher's `art` closure hands the active
  `QueueItem` to one `ArtResolver` per publisher (`crates/mbv-owner/src/art_resolver.rs`): an Emby
  item reads the shared card key and then the shared landscape key, and every other item asks the
  player's own `PlayerArtworkHandle` for the cached path and for its one fetch, so the entry the
  resolver reads is the entry that Service's fetch writes. `crates/mbv-desktop/src/mpris` only
  builds the `file://` URI of the path the resolver answers.

## Where it still fails

- Nothing forces the set. A new Service, or a new surface such as a cast row or a list thumb,
  reaches the placeholder silently, and only a manual run of that Service on that surface shows it.
- The pin is one test for one arm: `crates/mbv-client-core/tests/core_api/card_artwork.rs` covers
  the Subsonic queue card only.
- MPRIS art for an item whose Service holds a cover under a key that the card, the landscape, and
  the player's own derivation do not name paints the placeholder. No test runs the resolver over
  one Service of each kind.
