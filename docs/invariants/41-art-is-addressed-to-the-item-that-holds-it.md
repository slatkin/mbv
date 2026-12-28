# Invariant 41 — Art is addressed to the item that holds it

**Scope:** every Emby art request built from an `EmbyItem`: the queue card and its prefetch
(`crates/mbv-client-core/src/app/state/projection/card.rs`), the Hero sources
(`crates/mbv-ui-model/src/library_hero/producers/artwork.rs`), and the Library rows
(`crates/mbv-gui/src/gui_core/gui_library/artwork/rows.rs`, `crates/mbv-images/src/row.rs`). Landed
by two music album-art reports with opposite shapes.

## The invariant

An art request SHALL address the item that holds the image, never the item that is playing. Emby
serves `Images/Primary` from the addressed item alone and never falls back to a container, so read
`EmbyItem::artwork_item_id` (the item itself when it declares an image, else the album a track
names) and `EmbyItem::artwork_tags` (the addressed item's tags, none when the address is another
item), and build no URL from `item.id` at a call site.

## Why it matters

Emby's music payloads split the art between the two levels, and which level holds it varies by
album. Measured on the user's server:

- A track with no image of its own has empty `ImageTags`, carries only `AlbumPrimaryImageTag`, and
  `GET /Items/{track}/Images/Primary` fails with HTTP 500 (`Object reference not set to an instance
  of an object`). Its album answers `200 image/jpeg`.
- A track that owns its art declares `ImageTags.Primary` and answers `200`, while its album
  container declares nothing and answers `404`.

Every status maps to `Missing` ([27](27-no-answer-is-not-no-image.md)), so a wrong address paints
the placeholder and logs one warn line — indistinguishable from an item without art, and no type
names it. Addressing every track's album fixed the first shape and broke the second.

## How the code upholds it today

- `EmbyItem::artwork_item_id` holds the rule once: an Audio item that declares no `Primary` of its
  own addresses the album it names, and everything else — a track that owns its art, the album
  container, a track with no album — addresses itself. `EmbyItem::artwork_tags` answers no tags for
  a delegated address, so a track's row shares the album row's cache key.
- Every site reads the pair: the card fetch and its prefetch, the Hero's `music_source`, the row
  source `emby_policy_source`, and `mbv_images::row::emby_row_request`.
- Music's chain is `Primary` then the `AudioChild` child-audio lookup
  (`MUSIC_ALBUM_IMAGE_TYPES`), shared by an album row and a track. The lookup is what serves an
  album container that declares no image while its tracks do.
- MPRIS builds no address of its own. The publisher's `art` closure hands the active `QueueItem` to
  `crates/mbv-owner/src/art_resolver.rs`, which reads the entry under the shared card key and then
  the landscape key, and otherwise asks `PlayerArtworkHandle::cached_path_for_item` for the entry
  that `fetch_for_item` reads and writes. A published track therefore no longer waits on a Client
  surface: the Owner fetches once per item, and the device receives no request for art.

## Where it still fails

- No type enforces the rule: a new art surface that builds a URL from `item.id` compiles and paints
  a placeholder.
- The `Row` chains hold no child lookup, so a row of a track whose album container declares no
  image paints the placeholder until some Hero or card fetch fills the shared cache key.
- The queue card's slotless path (`project_slotless_session`) holds a watched Session's now-playing
  payload without an `EmbyItem`, so an audio item there still addresses its own id.
- MPRIS reads three keys only: the card key, the landscape key, and the player's own derivation. An
  entry that only a Library row or a Hero filled under its own rendition is not read, so the
  published art of that item stays the placeholder. A failed fetch is not repeated until the item
  changes, which keeps the placeholder for the rest of that item.
