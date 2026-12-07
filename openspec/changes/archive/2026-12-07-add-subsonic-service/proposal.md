# Proposal

## Why

The user's music lives on a gonic server, which speaks the Subsonic API. mbv cannot browse or play
it. mbv's Music library is Emby-typed end to end: every music row, cache, and play path is an
`EmbyItem`. A second music source needs the Music library to be independent of its data source,
so a Subsonic folder gives the same Grouped Music behaviour as an Emby Music library.

## What Changes

- New: **Subsonic is a Service.** It is a singleton Remote Service, like Emby and Audiobookshelf.
  Setup takes a server URL, a username, and a password. The password is the Service credential.
  mbv sends a token and a salt, never the password.
- New: **folder view only.** mbv browses Subsonic through `getMusicFolders`, `getIndexes`, and
  `getMusicDirectory`. It uses no tag (ID3) call and no OpenSubsonic extension. gonic is the
  target server.
- New: **each Subsonic music folder is a Music library destination** with the same behaviour as an
  Emby Grouped Music library: groups, albums, the artist tree, the Hero, play, enqueue, shuffle,
  refresh, aggregation of several folders, and Go to Library from a queue item. Artist roots are
  keyed by display name, because folder view carries no artist id. They have no artist artwork.
- New: **a Service-neutral music row model.** A new crate holds the rows that the shared Music flow
  reads: group, album, and track. Emby and Subsonic each map their own items to these rows at their
  own edge. A Subsonic item is never an `EmbyItem`.
- Changed: **the Emby Music flow moves onto the neutral rows.** Emby behaviour does not change. Every
  Music cache and command is keyed by Service and id, so ids of two Services never collide.
- Changed: **the Emby-typed Grouped Music state that no Client reads is removed**, not ported: the
  settled-catalog and candidate state on the navigation stack, the artist-detail cache, and the wide
  projection.
- New: **a Subsonic queue item kind** with its own type, content identity, and persistence. A Player
  owner admits it only when that owner holds the Subsonic setup and credential. The Owner builds the
  stream URL just in time. Playback keeps no resume position. The Owner reports `scrobble` for
  now-playing and for completion.
- New: **an additive ctrl capability**, `subsonic-queue`, with no protocol version bump. It is a
  static transport capability advertised by every current binary whether or not a Subsonic setup is
  stored, like `twitch-queue`; only item admission depends on the Owner holding the setup.
  `ApplyServiceSetup` and its answers gain the Subsonic kind.
- New: **`mbvd --connect subsonic` and `mbvd --disconnect subsonic`**, so a packaged `mbvd` can play
  Subsonic items.
- New: **Subsonic under Sources in Settings**: a row on the Sources overview with its state and an
  Enable toggle, and its own Subsonic page with the connection form (URL, username, password; Save,
  Cancel, Test, Clear). The page sits between Audiobookshelf and Feeds. Subsonic gets a `subsonic`
  key in `[services]`; a disabled Subsonic is not started and shows Disabled.
- Changed: **Emby library settings move out of `[library]`** so that each Service owns its own
  tables. `[library.<type>]` becomes `[emby.<type>]`. `hidden_libraries` and `feed_view_libraries`
  move to `[emby]`. Subsonic settings are `[subsonic]` and `[subsonic.music]`. mbv reads the old
  keys as a fallback with one warning and writes only the new ones. **BREAKING** for a hand-edited
  config that another tool reads. `[library_routes]` and `[server]` do not change.
- Vocabulary: `CONTEXT.md` widens *Service* to four kinds, adds *Subsonic Service* and *Music row*,
  and a new ADR records the music-only seam beside ADR 0018.

### Not in this change

- No tag (ID3) browse, no OpenSubsonic extension (`apiKey`, `reportPlayback`), no transcoding, no
  lyrics, and no Subsonic podcasts, radio, bookmarks, shares, or play-queue sync.
- No Subsonic Playlists, Favourites, Home sections, or Search sidebar. Subsonic has no Latest mode
  for Music, as Emby has none.
- No `hidden_libraries` or `feed_view_libraries` for Subsonic. No Subsonic library settings screen.
- No aggregation of Emby and Subsonic libraries into one destination.
- No artist artwork and no artist biography.
- No rename of `EmbyItem`. No change to `[server]` or `[library_routes]`.
- No TUI surface. The TUI Client lives in its own repository.

## Capabilities

### New Capabilities

- `subsonic-service`: the Subsonic Service. Setup and validation, the credential and token auth, the
  Service state and its lifecycle, the folder-view call boundary, and request bounds.
- `music-library-model`: the Service-neutral Music rows, Service-qualified identity, the rule that
  every Service's Music library behaves alike, and the guarantee that Emby behaviour is unchanged.
- `subsonic-music-library`: a Subsonic music folder as a Music destination: its shape from `levels`,
  groups, albums, tracks, artist grouping, artwork, play, enqueue, refresh, aggregation, and tab
  identity.
- `subsonic-playback`: the Subsonic queue item, owner admission and output admission, source
  resolution in the Owner, resume, scrobble, and teardown.
- `service-library-config`: the `[emby]`, `[emby.<type>]`, `[subsonic]`, and `[subsonic.music]`
  sections, the legacy fallback, and what stays in `[server]` and `[library_routes]`.

### Modified Capabilities

- `emby-library-aggregation`: the aggregation keys and the Music `levels` key move to `[emby.<type>]`.
- `service-browse-dispatch`: a Subsonic library is a browse destination, with its own identity and
  refresh. Browse models stay Service-specific.
- `ctrl-protocol`: Subsonic item transport is additively negotiated. Owner-service reconciliation
  covers the Subsonic kind.
- `gui-settings-screen`: the Sources overview shows Subsonic with its Enable toggle, and a Subsonic
  page under Sources holds its setup form.
- `mbvd-service-administration`: `mbvd` connects, replaces, and removes Subsonic.
- `item-library-navigation`: a Subsonic queue item navigates to its album.

## Impact

- New crate `crates/mbv-music-model/`: the neutral rows and ids. No provider dependency.
- New crate `crates/mbv-subsonic/`: the client, DTOs, token auth, URL builders, `SubsonicError`, and
  the mapping to neutral rows. New dependency `md-5` 0.11 (the token hash).
- `crates/mbv-emby/`: the mapping from `EmbyItem` to neutral rows.
- `crates/mbv-config/`: the new sections with the legacy fallback, `SubsonicSetup`, its transactional
  lifecycle, the Subsonic secret file, and `Service::Subsonic` in the `[services]` flags.
- `crates/mbv-queue/`: `ServiceKind::Subsonic`, `SubsonicQueueItem`, `QueueItem::Subsonic`, and every
  exhaustive arm that follows.
- `crates/mbv-ctrl/`, `crates/mbv-daemon/`, `crates/mbvd/`, `crates/mbv-remote-player/`: the
  capability, admission, the owner context, and the administration command.
- `crates/mbv-player/`: source preparation, resume, and the scrobble worker.
- `crates/mbv-client-core/`: the music seam, Service-keyed Music caches, the Subsonic runtime and
  setup, and the Subsonic play and enqueue path.
- `crates/mbv-ui-model/`, `crates/mbv-gui/`, `crates/mbv-images/`: neutral-row Music projection, the
  Music destination address, the Subsonic destination, the Settings form, and cover art.
- Docs: `CONTEXT.md`, `docs/architecture/gui-client.md`, and a new ADR 0047.
- Dependencies: `md-5` only. `ureq`, `serde`, `serde_json`, `rand`, and `percent-encoding` are
  already in the workspace.
- No queue authority change, no ctrl protocol version bump, and no TUI change.
