# Design

## Context

See `proposal.md` for the motivation. The specs are `specs/subsonic-service/`,
`specs/music-library-model/`, `specs/subsonic-music-library/`, `specs/subsonic-playback/`,
`specs/service-library-config/`, and the deltas to `emby-library-aggregation`,
`service-browse-dispatch`, `ctrl-protocol`, `gui-settings-screen`, `mbvd-service-administration`,
and `item-library-navigation`.

Current state that shapes the approach (read from the code on 2026-12-02):

- The Music flow is `EmbyItem` end to end. The GUI's Music projection types (`GuiMusicArtist`,
  `GuiMusicAlbum`, `GuiMusicTrack` in `gui_core/gui_library/projection.rs`) already hold only ids,
  names, years, and durations. `EmbyItem` enters below them: the GUI store
  `GuiGroupAlbums::Loaded(Vec<EmbyItem>)` (`gui_library/store.rs`), `App::album_tracks` returning
  `&[EmbyItem]`, `group_album_plan` and `sorted_group_album_order` over `&[EmbyItem]`
  (`crates/mbv-ui-model/src/music_grouping.rs`), and the Hero producers.
- Music caches key by a bare id string: `album_tracks_cache`, `album_artist_cache`,
  `album_artist_levels`, `album_indexes`, `artist_detail_cache` (`app/state/app_struct.rs`). Two
  Services would collide.
- The GUI reads only two functions of the grouping model: `group_album_plan` and
  `sorted_group_album_order`. It never reads `GroupedAlbumCatalog`, `MusicGroupingState`,
  `ArtistDetail*`, `MusicWideRenderCtx`, or `settle_artist_detail` (a search of `crates/mbv-gui/src`
  finds none). They are Emby-typed state that the nav-stack path still builds.
- The artist fill that the GUI does read is `album_artist_cache` through `App::album_artists()`. It
  is filled by the startup warm-up (`level_warmup.rs`) and by `spawn_level_artist_fetch`
  (`level_artists.rs`): one recursive Emby `Audio` listing per level, bucketed by album, and voted
  over the first five tracks (`ALBUM_ARTIST_VOTE_SAMPLE`). At most six level fills run at once
  (`MAX_LEVEL_ARTIST_WARMUPS`).
- Client-core's play pipeline for Emby is `Vec<EmbyItem>` typed (`PendingQueueAction::PlayItems`,
  `play_items_routed`). `submit_queue_item`, `replace_queue_on_owner`, and `append_on_owner` already
  take `QueueItem`, which is how Audiobookshelf enters a queue.
- The Owner holds a per-Service context from its own storage (`EmbyOwnerContext`,
  `AudiobookshelfOwnerContext` in `crates/mbv-daemon/src/context.rs`) and admits items through
  `daemon_admits`. `ApplyServiceSetup { kind, revision }` makes a running Owner reread a Service.
- Twitch is the precedent for a queue-item kind (about 27 non-test files name `QueueItem::Twitch`).
  Audiobookshelf is the precedent for a Service with setup, a secret, an Owner context, and `mbvd`
  administration.
- gonic (target server, version 0.23.0 answered an unauthenticated `ping`) implements, in folder
  mode: `getMusicFolders` (ids are positions in its music path list), `getIndexes` (the root folders
  of one music folder, with `albumCount` = child folders), `getMusicDirectory` (child folders with
  `isDir`, and tracks with `artist`, `track`, `discNumber`, `duration`, `coverArt`, `suffix`),
  `getCoverArt`, `stream` (honours `format=raw`), `scrobble` (honours `submission`), and `search2`.
  Auth is `u` with `p`, or `t` and `s`. gonic advertises no `apiKeyAuthentication` and no
  `reportPlayback`. These shapes come from gonic's source on GitHub, not from a live account.
- The user's Emby Music library is `levels = ["album"]`: flat album folders. `[library_routes]` keys
  are library names, and route lookup by name is already Service-neutral. Only
  `route_for_item_via_ancestors` calls Emby (`get_ancestors` with an Emby item id).

## Goals / Non-Goals

**Goals:**

- One Music model that both Services feed, with Emby behaviour unchanged.
- A Subsonic Service with the same lifecycle, secret handling, and Owner handling as the others.
- Every Music cache, selection, and command is keyed by Service, so ids never collide.

**Non-Goals:**

- No change to queue authority, Owner admission rules beyond the new kind, or `[server]`.
- No shared provider trait or shared catalog (ADR 0018 stands). The seam is music-only.
- No port of Emby-typed state that no Client reads.
- No rename of `EmbyItem` and no change to the Emby-only Library, Shows, or Home flows.

## Decisions

### D1. A neutral model crate, `mbv-music-model`

`crates/mbv-music-model/` holds plain data with no provider dependency. It depends on `mbv-queue`
for `ServiceKind` only.

- `MusicKey { service: ServiceKind, id: String }`: the identity of any group, album, or track.
- `MusicLibraryRef { service: ServiceKind, library_id: String }`: the identity of a Music library.
- `MusicGroup { id, name, child_count: Option<u32> }`.
- `MusicAlbum { id, name, artist, artist_refs: Vec<MusicArtistRef>, year, child_count, cover_id:
  Option<String> }`. `artist` is the tagged album artist, empty when none. `name` is the raw
  display name, so the folder-name parse in `derive_album_display_name` still runs.
  `MusicArtistRef { id, name }` carries the Emby `ArtistItems` pairs. Subsonic leaves it empty.
- `MusicTrack { id, title, album_id, disc, number, duration_secs, artist }`.

These are the facts the shared flow reads today (`derive_album_artist`, `derive_album_display_name`,
`resolve_artist_key`, `gui_music_tracks`, `track_number`, `track_total`). Each provider crate maps
at its own edge: `mbv-emby` gets `music.rs` (from `EmbyItem`), and `mbv-subsonic` gets `music.rs`
(from its entries). `mbv-ui-model` depends on the new crate, not the reverse.

- Why a new crate: `mbv-ui-model` already depends on `mbv-emby-model`, and `mbv-emby` cannot depend
  on `mbv-ui-model`. A leaf crate lets both providers map without a cycle.
- Alternative rejected: an enum of concrete items with accessors, as `QueueItem` has. It keeps
  `EmbyItem` inside the shared flow, which the user ruled out.

### D2. The music seam: Service-owned state, neutral reads, exhaustive dispatch

Each Service keeps its own concrete items. Emby keeps `album_tracks_cache` as `EmbyItem`s, because
its queue items are built from them. Subsonic keeps its own entries. The shared flow reads neutral
rows through App methods that dispatch on `MusicLibraryRef.service` with an exhaustive `match`:

| Read or intent | Emby arm | Subsonic arm |
| --- | --- | --- |
| `music_groups(lib)` | maps the library's root level items | maps its `getIndexes` entries |
| `music_fetch_group_albums(lib, group)` | the paged `get_items_sorted` (moved out of `gui_library/store.rs`) | `getMusicDirectory` or the `getIndexes` list |
| `music_album_tracks(key)` | maps the cached `EmbyItem` tracks | maps its cached entries |
| `music_fill_level(lib, level)` | the existing recursive `Audio` listing | D7 |
| `play_music(...)`, `enqueue_music(...)` | the existing `play_music_albums*` path | D12 |

- The App methods return owned rows built from the Service's own cache at read time. The GUI
  already clones strings for these rows on every frame (`gui_music_tracks`), so the cost is the same.
- ADR 0047 records this next to ADR 0018: the Services meet at the neutral rows and at `QueueItem`
  construction, and nowhere else. No `MusicSource` trait is added.
- Alternative rejected: one trait with a method per read. It would hide the Emby-only
  `EmbyItem` cache needs behind dynamic dispatch, and ADR 0018 prefers exhaustive dispatch.

### D3. Service-qualified keys and addressed commands

The caches that both Services share, `album_artist_cache`, `album_artist_levels`, and the fill's
pending and in-flight sets, key by `MusicKey`. `album_tracks_cache` stays Emby-owned and keyed by
bare id, because an Emby id is unique inside Emby, and Subsonic keeps its own track cache. The GUI
collection store (`music_albums`, `library_groups`, `library_picks`, `music_union_picks`) keys by
the destination, not by a bare Emby library index.

- The GUI addresses a Music destination with `MusicDestination { service, lib_idx }`, where
  `lib_idx` indexes that Service's libraries, as the Audiobooks destination already does. The
  existing `GuiDestinationKind::Music { lib_idx }` becomes `Music { dest }`.
- Every Music command that names an album, artist, or track also names the `MusicLibraryRef`. The
  core resolves ids only inside that library's stores. `library_item(app, gui, item_id)`, which
  searches every Emby store for a bare id, is not used for Music targets.
- A stale `MusicLibraryRef` logs the stale target and does nothing, as the existing stale-frame
  rule does (`log_stale_library_item`).

### D4. Remove Emby-typed state that no Client reads

Removed with its tests, not ported: `BrowseLevel.music_grouping`, `MusicGroupingState`,
`MusicGroupCandidate`, `GroupedAlbumCatalog` and its builders, the candidate machinery in
`app/state/music_grouping.rs`, the artist-detail cache and projection (`music_artist_detail` in the
core and in `mbv-ui-model`), and the wide projection (`music_wide`).

- Evidence: the search in Context. The implementing agent removes an item only after a search of
  `crates/mbv-gui/src` and a compile show that no Client reads it. Anything that the neutral flow
  still reads is ported instead, and the task notes it.
- Kept: `ArtistKey`, `group_album_plan`, `sorted_group_album_order`, `LevelFillState`, the fill and
  the warm-up. They serve the GUI and become neutral-typed.
- Emby's own navigation helpers (`is_music_group_view`, the nav-stack levels) stay Emby-typed, since
  they work on Emby's `BrowseLevel`.

### D5. The `mbv-subsonic` crate

`crates/mbv-subsonic/` holds everything that knows the Subsonic protocol. It has no dependency on a
Client or a UI crate. Modules:

- `auth`: `salt()` (16 lowercase hex characters from `rand::random::<u64>()`), `token(password,
  salt)` (MD5 of the password then the salt, lowercase hex), and the common query pairs `u`, `t`,
  `s`, `v=1.16.1`, `c=mbv`, and `f=json`.
- `url`: `stream_url`, `cover_art_url`. `stream_url` adds `format=raw`. Query values are encoded with
  `percent-encoding`.
- `dto`: the `subsonic-response` envelope (`status`, `version`, `error { code, message }`), the
  folder list, the index entries, and the directory child (`id`, `parent`, `isDir`, `title`,
  `artist`, `album`, `albumId`, `track`, `discNumber`, `duration`, `coverArt`, `suffix`, `year`).
  Unknown fields are ignored and every optional field is `Option`.
- `client`: `SubsonicClient` with `ping`, `music_folders`, `root_children(folder_id)`,
  `directory(id)`, `cover_art(id, size)`, `scrobble(id, submission)`, and
  `validate_setup_bounded`. It uses `mbv_net::native_tls_agent` with a new
  `mbv_net::HttpService::Subsonic` variant (its log name is `subsonic`), and `with_test_agent` for
  the mock transport.
- `error`: `SubsonicError` (unreachable, credential rejected, server error with code, malformed
  response, unsupported version). It implements `Display` and `std::error::Error`. No `thiserror`.
- `music`: the mapping to neutral rows, `SubsonicTrack`, and the `SubsonicQueueItem` builder.

Bounds: `ping`, `scrobble`, and validation use `REQUEST_HARD_BOUND` of 5 seconds, as
Audiobookshelf does. Listing calls (`getIndexes`, `getMusicDirectory`) use 30 seconds, because a
flat library root can list thousands of folders. Every body is read with an explicit 32 MiB limit.
A request over either bound fails as `unreachable` or `malformed`.

Dependencies (checked on crates.io on 2026-12-02):

- `md-5 = { version = "0.11", default-features = false }` in `[workspace.dependencies]`, resolving
  to 0.11.0, the latest stable release (rust-version 1.85, below the workspace's 1.96). Its
  dependencies are `digest ^0.11` and `cfg-if ^1`. The lockfile already holds `digest` 0.11.3 (through
  `sha1` 0.11.0, which `tungstenite` 0.30.0 uses) and `cfg-if` 1.0.4, so no second `digest` major
  version is added. Default features (`alloc`, `oid`) are off: a one-shot digest needs neither.
- `ureq` 3.5.2, `serde` 1.0.229, `serde_json` 1.0.154, `percent-encoding` 2.3.2, `rand` 0.10.4, and
  `tracing` are already in the workspace and locked. No other new dependency.
- Alternative rejected: the `md5` crate 0.8.1. It has no dependencies, but it would add a second
  hashing style beside the `digest` family that the lockfile already carries.

### D6. Folder-view calls and the music levels

| Need | Request |
| --- | --- |
| Validate | `ping` (status `ok`, `version` 1.13.0 or later) |
| Libraries | `getMusicFolders`; the folder `id` is the library id, the `name` the label |
| Children of a library | `getIndexes?musicFolderId=<id>`, flattened over `index[].artist[]` |
| Children of a folder | `getMusicDirectory?id=<id>`: `isDir` entries are folders, the rest are tracks |
| Album tracks | `getMusicDirectory(album)`, then each child folder's directory, one level deep |
| Cover | `getCoverArt?id=<coverArt>&size=<px>` |
| Stream | `stream?id=<track>&format=raw` |
| Report | `scrobble?id=<track>&submission=<bool>` |

`levels` is read from `[subsonic.music]`: `["album"]` (default) or `["group", "album"]`. Any other
value logs one warning and uses `["album"]`. With `["album"]` the library's `getIndexes` list is the
album list of one implicit group. With `["group", "album"]` it is the group list, and
`getMusicDirectory(group)` lists the albums.

- The empty-folder rule is kept at the group level only. A `getIndexes` entry with `albumCount` of 0
  has no child folder, so it is not a group. At the album level a folder is always listed, because
  folder view reports no child count for a track-only folder.
- A directory lists all its children in one response, so the adapter pages nothing. Local Title,
  Newest, and Oldest sorts use the listed names and `created` values.
- Library ids are the server's folder ids. gonic's ids are positions in its configured path list, so
  a reordered path list moves them. The stored-position rule (an unknown id restores Home) bounds the
  harm. Keying by name was rejected: gonic derives a name from the path, and two paths can share one.

### D7. The Subsonic artist fill

A level fill lists each album folder of the level with at most 6 requests in flight
(`MAX_LEVEL_ARTIST_WARMUPS`'s value), votes the first five tracks' `artist` with the Emby rule
(first seen wins ties), and sends one `AlbumArtistLevelFetched` event for the level. It reuses
`LevelFillState`, so dedupe, retry of a failed level, and the warm-up queue need no new state. A
failed album listing leaves that album unresolved, so it takes the folder-name parse and then
`Unknown Artist`. The fill starts at Service Ready, as the Emby warm-up does, and stops when the
setup generation changes.

- The fill does not fill the track cache. One cache owner per track list keeps eviction simple.
- Alternative rejected: `search2` with an empty query to page every track. gonic treats a query of
  two quote characters as "all", which is a server convention and not part of Subsonic 1.16.1, and
  the spec limits mbv to the listed calls.

### D8. Configuration

- `Config` keeps `hidden_libraries`, `feed_view_libraries`, `music_levels`, and `library_aggregation`
  as in-memory fields. Only the TOML locations change, so no consumer changes.
- Parse reads `[emby]` and `[emby.<type>]` first and falls back per key to `[library]` and
  `[library.<type>]`. One `tracing` warning (`config.library.legacy_key`) names the old keys used.
- Save writes the new tables and removes only the keys it migrated. An empty `[library]` table is
  removed. A key it does not own stays. `[library_routes]` and `[server]` are untouched.
- `SubsonicSetup { server_url, username, revision }` is stored in `[subsonic]`. The password is in
  the Subsonic secret file (`ServiceKind::Subsonic.secret_name()` is `"subsonic"`). `[subsonic.music]`
  holds `levels`, `aggregate_libraries`, and `aggregate_name` (default `Subsonic`).
- The transactional setup-and-secret commit, rollback, and removal copy
  `crates/mbv-config/src/audiobookshelf_lifecycle.rs` as `subsonic_lifecycle.rs`.
- `mbv_config::Service` gets `Subsonic`. The `[services]` table writes `subsonic` only when it is
  off, as for the other Services, and an absent key means enabled.

### D9. The Service in the Client core, the settings, and the Owner

- `ServiceKind::Subsonic` joins `mbv_queue::ServiceKind`. Unlike Snapcast, Subsonic makes queue
  items, so it belongs in that enum, and every exhaustive match then names it (about 21 non-test
  files name `ServiceKind::Audiobookshelf`).
- `App` gets `subsonic_runtime` with the `ServiceState`, the `SetupGeneration`, a client snapshot,
  and the folder list. Setup, startup, repair, replacement, and removal follow
  `dispatch/audiobookshelf/service.rs`, `service_completion.rs`, and `session/service_startup.rs`.
  Startup runs `ping`, then `getMusicFolders`, after the first frame.
- The GUI Settings get `GuiSettingsSection::ServiceSubsonic`, a child page beneath the
  non-selectable Services heading, between `ServiceAudiobookshelf` and `ServiceFeeds`. The page
  follows the Emby and Audiobookshelf pages: the Service state, the Enable toggle, and the
  connection form (URL, username, and password, with Save, Cancel, Test, and Clear). While
  Subsonic is disabled, the toggle stays active and the form paints inactive (`service_enabled` in
  `window/settings/service_setup.rs`). The sites are `gui_core/gui_settings/services.rs`,
  `SetupCard::Subsonic`, `GuiSetupService::Subsonic` (core and bridge), `GuiServiceEntry::Subsonic`,
  and `window/components/settings_service_pages.rs`. `ServiceEntry::Subsonic` joins
  `SERVICE_ENTRIES`, so the page's toggle reads its flag through `ServiceEntry::service()`. The
  Services heading has no overview page: change `per-source-settings-pages` removed it. The
  password goes to the core only on submit.
- Enablement: startup starts Subsonic only when its setup is present and
  `service_enabled(Service::Subsonic)` is true; otherwise its state is `Disabled`.
  `App::set_service_enabled` stops or starts the Subsonic runtime as it does for Audiobookshelf.
  `should_open_services` counts an enabled, configured Subsonic as a Remote Service. The Owner
  does not read the flag, as for Emby and Audiobookshelf.
- The Owner gets `SubsonicOwnerContext { setup, generation }` in `DaemonStartupContext`, loaded from
  its own storage. `ApplyServiceSetup { kind: Subsonic }` makes it reread. Packaged `mbvd` uses the
  same library code.

### D10. The queue item and ctrl transport

- `SubsonicQueueItem { library_id, group_id, album_id, track_id, title, artist, album,
  duration_secs, cover_id, suffix }` lives in `crates/mbv-queue/src/subsonic.rs`, as Audiobookshelf's
  lives in `audiobookshelf.rs`. `group_id` is empty for the album-only shape. `suffix` is the
  server-reported file suffix of the track (the `getMusicDirectory` child's `suffix`), a playback
  fact the Cast resolve maps to the receiver content type; it carries no credential and no URL.
  `QueueItem::Subsonic(Box<...>)`, `QueueItemKind::Subsonic`, and
  `QueueItemContentId::Subsonic { library_id, track_id }` follow. The serde tag is `"Subsonic"`.
  The item is audio, is music, requires `ServiceKind::Subsonic`, and keeps no position.
- `CTRL_CAP_SUBSONIC_QUEUE = "subsonic-queue"` is a static transport capability, advertised
  unconditionally by every current binary in `CtrlHello::current()` beside `twitch-queue` and
  `abs-queue` (`hello.rs`), never conditional on a loaded `SubsonicOwnerContext` — so an Owner with
  no stored Subsonic setup still advertises it and can receive its first `ApplyServiceSetup`. The
  capability gates the slot in state, the rejection of a submitted item, and `ApplyServiceSetup` for
  the kind (`control_queue.rs`, `hello.rs`); item *admission* (`daemon_admits`) still requires the
  loaded context. There is no version bump. The recipe
  `docs/recipes.md` (*Add a ctrl protocol variant*) lists the sites, and the fixtures under
  `protocol/ctrl/v10/` are re-blessed.
- `daemon_admits` grows a Subsonic input. Its boolean parameters become a small params struct, so
  the function does not gain a fourth bool.

### D11. Owner playback and scrobble

- `mbv-player` gets a `SubsonicPlayerContext { generation, setup, credential }`, held and updated as
  `AudiobookshelfPlayerContext` is (`controller.rs`). `prepare_source` gets a Subsonic arm that
  builds the stream URL with a new salt when the slot becomes active, and returns a plain prepared
  source that starts at 0. `resume_source` is `Beginning`.
- `ActiveItemLifecycle` gets a `Subsonic` variant that owns a `ScrobbleReporter`. It sends
  `scrobble(submission=false)` at start. On close it sends `submission=true` only when the
  occurrence completed: mpv ended the file with `EndFileReason::Eof`, or the last valid position
  is at or above 95% of the item's `duration_secs`. On Cast, completion is the idle reason
  `Finished`, or the same 95% rule. One helper in `mbv-player` makes this verdict, so every exit
  path reaches one verdict. `is_near_end` (`crates/mbv-player/src/proxy.rs`) is not used: it is
  always false for audio and at a natural end of file.
- The report runs on its own short-lived thread with the 5 second bound, and a failure is logged and
  never changes playback. The Cast progress path (`crates/mbv-daemon/src/cast/progress.rs`) gets a
  `CastProgressTarget::Subsonic` that drives the same reporter.
- Cast: `prepare_cast_source` gets a Subsonic arm that returns the stream URL and the receiver
  content type mapped from the item's `suffix` by a small `suffix_content_type` helper in
  `mbv-subsonic` (`mp3`→`audio/mpeg`, `flac`→`audio/flac`, `ogg`/`opus`→`audio/ogg`,
  `m4a`/`mp4`→`audio/mp4`, `aac`→`audio/aac`, `wav`→`audio/wav`; any other suffix falls back to
  `audio/mpeg`, the same fallback the Feed Cast arm uses), because `CastMediaItem` requires a
  `content_type` and the receiver's LOAD can refuse a mislabelled file. The Emby Session output
  (`emby_session/load.rs`) refuses a Subsonic item with a reason.
- Teardown: replacement and removal purge Subsonic slots through the same owner path that purges
  Audiobookshelf slots, and stop an active Subsonic item first.

### D12. Client play and enqueue

`App::play_music` and `App::enqueue_music` take the `MusicLibraryRef`, the target ids, and the
shuffle flag. The Emby arm calls the existing `play_music_albums*` path. The Subsonic arm resolves
the tracks (album listings, one level of disc folders), builds `QueueItem::Subsonic` values, and
submits them through `replace_queue_on_owner` and `append_on_owner`. The library route comes from
`resolve_route_for_library` with the folder name. `PendingQueueAction` and `play_items_routed` are
not changed. `route_for_item_via_ancestors` returns `None` for a Subsonic item without a lookup.

### D13. The GUI destination, aggregation, artwork, and navigation

- `TabSelection` gets `SubsonicLibrary(usize)`, placed after the Audiobookshelf libraries.
  `TabIdentity::ServiceLibrary { kind: Subsonic, library_id }` already carries the kind, so launch
  restore needs no new shape. `LibraryKey::Service { service: Subsonic, kind: Music }` is the panel
  key. `GuiDestinationKind::Music { dest }` covers both Services.
- Aggregation for Music generalises `emby_destinations` into a Music destination mapping per
  Service. A Subsonic mapping reads `[subsonic.music]`. No mapping mixes Services. Non-Music
  aggregation stays Emby-only.
- Artwork: `ImageSource` (`crates/mbv-images/src/lib.rs`) gets `Subsonic { server_url, username,
  password }`, as `Audiobookshelf` carries its key in-process, with a `Debug` that redacts the
  password. The fetch builds the `getCoverArt` URL with a fresh salt per request. The cache key is
  `subsonic:<library_id>:<cover_id>:<size>`, so no credential reaches the key or a log.
- Go to Library resolves from the queue item's own `library_id`, `group_id`, and `album_id`, so it
  needs no request. The existing album landing (`GuiLibraryCommand::MusicOpenInView`) applies.
- The Subsonic mark is a single SVG path in `crates/mbv-gui/src/window/service_mark.rs`, as the
  other marks are. The path and colour are the implementer's, and no third-party logo asset is
  copied.

### D14. `mbvd` administration

`mbvd --connect subsonic` and `mbvd --disconnect subsonic` copy the Audiobookshelf pair in
`crates/mbvd/src/main.rs`: prompt, validate with `ping`, commit setup and secret transactionally,
clear Subsonic-owned queue state on a different-server replacement or a removal, then reconcile a
running owner with `ApplyServiceSetup { kind: Subsonic }` over the Unix socket.

### D15. Order of work and what lands buildable

The tasks run in this order: config sections, the neutral crate with the Emby mapping, the shared
flow on neutral rows, the Subsonic Service identity, the `mbv-subsonic` crate, the queue item with
ctrl, Owner playback, the Client Service and settings, the Subsonic Music library, and `mbvd`. The
Emby move (group 3) lands first and changes no Emby behaviour, so every later group builds on a
tested seam. A task that leaves the workspace unbuildable says so, and the task that restores it is
named.

## Risks / Trade-offs

- [The Emby move touches the GUI Music flow widely] → Existing GUI and core tests are the guard. The
  neutral rows must produce the same projections, so those tests run unchanged, retyped only.
- [Removing unread state removes a behaviour that a spec still describes] → The specs
  `stable-music-library-grouping` and `grouped-music-tree-browser` describe a settled catalog that
  no Client reads. This change leaves their text as it is. The removal task lists what it removed.
- [gonic payloads are read from source, not from a live account] → The DTO parser ignores unknown
  fields and treats every optional field as `Option`. Fixtures use the field names of gonic's JSON
  tags. A live difference shows up as a parse failure that falls back per album.
- [The Subsonic fill costs one request per album at every start] → At most 6 in flight, it runs in
  the background, a failed album falls back, and it stops when the setup generation changes. A
  persistent artist cache is out of scope.
- [A reordered gonic path list moves library ids] → An unknown stored id restores Home. The folder
  name is shown, so the user notices.
- [The stream URL holds a token] → The token is the MD5 of the password and a new salt, not the
  password. The URL is built in the Owner just in time and is never stored, serialized, or logged.
  mpv receives it as the Emby URL with `api_key` is received today.
- [`add-snapcast-service` also edits the Settings Services section and `ctrl-protocol`] → The deltas
  touch different requirements. The code overlap is the Services heading's page list (`ServiceEntry`,
  `GuiSettingsSection`), so whichever lands second
  adds its row beside the first.
- [An old mbv binary reads a config that this change saved] → It ignores the new tables and takes
  its defaults for the Emby library settings. The fallback read covers the other direction.

## Migration Plan

- Config: the first save after this change writes `[emby]`, `[emby.<type>]` and removes the old
  keys. Until then mbv reads the old keys and logs one warning. No user action is needed.
- Queue state: persisted queues that hold no Subsonic item are unchanged. A queue that holds a
  Subsonic item is not readable by an older build, which drops the unknown kind on load.
- Rollback: revert the change. A config that was saved with `[emby]` tables falls back to defaults
  in the older build, and the user restores the old keys by hand.
