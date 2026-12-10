# Invariant 41 — Art is addressed to the item that holds it

**Scope:** every Emby art request built from an `EmbyItem`: the queue card and its prefetch
(`crates/mbv-client-core/src/app/state/projection/card.rs`), the Hero sources
(`crates/mbv-ui-model/src/library_hero/producers/artwork.rs`), and the Library rows
(`crates/mbv-gui/src/gui_core/gui_library/artwork/rows.rs`, `crates/mbv-images/src/row.rs`). Landed
by the music album-art report: a track's own `Images/Primary` answered HTTP 500, so an album with a
cover in the Emby client painted the placeholder in the Hero and no art in the queue.

## The invariant

An art request SHALL address the item that holds the image, never the item that is playing. A
track's cover lives on its album container: read `EmbyItem::artwork_item_id` (the album a track
names) and `EmbyItem::artwork_tags` (the addressed item's tags, none when the address is another
item), and build no URL from `item.id` at a call site.

## Why it matters

An Audio item carries no image of its own: its `ImageTags` are empty and the album's tag rides
`AlbumPrimaryImageTag`. Emby does not fall back to the album — it fails the request with HTTP 500
(`Object reference not set to an instance of an object`). Any status maps to `Missing`
([27](27-no-answer-is-not-no-image.md)), so the surface paints its placeholder and logs one warn
line. The wrong address compiles, looks exactly like an item without art, and no type names it.

The album container does declare `ImageTags.Primary`, and `GET /Items/{album}/Images/Primary`
answers `200 image/jpeg`.

## How the code upholds it today

- `EmbyItem::artwork_item_id` holds the rule once: an Audio item that names an album addresses the
  album, and everything else — the album container included — addresses itself.
  `EmbyItem::artwork_tags` answers no tags for a delegated address, so a track's row shares the
  album row's cache key instead of keying the same image again.
- Every site reads the pair: the card fetch and its prefetch, the Hero's `music_source`, the row
  source `emby_policy_source`, and `mbv_images::row::emby_row_request`.
- Music's album chain leads with the album's own `Primary` and keeps the `AudioChild` child-audio
  lookup as its fallback (`MUSIC_ALBUM_IMAGE_TYPES`), for a container that declares no image.

## Where it still fails

- No type enforces the rule: a new art surface that builds a URL from `item.id` compiles and 500s
  on every track.
- The queue card's slotless path (`project_slotless_session`) holds a watched Session's now-playing
  payload without an `EmbyItem`, so an audio item there still addresses its own id.
- MPRIS resolves a cached file under the `{album}:P` key and fetches nothing itself
  (`crates/mbv-desktop/src/mpris.rs`), so a track's published art waits on a Client surface having
  fetched that album.
