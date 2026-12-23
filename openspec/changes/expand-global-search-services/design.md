# Design

## Context

Global Search in `mbv` (the GUI Client's top-bar `LibrarySearchControl` over `GuiCore::gui_search_*` and `App::spawn_search_sidebar_query`) currently only queries Emby over a single-Service `(String, Result<Vec<EmbyItem>, EmbyError>)` channel and returns early when Emby is absent. Meanwhile, **Find in Library** (Invariant 45) already settles Emby, Subsonic, Audiobookshelf, and Feeds targets through `FindInLibraryRequest` → `App::find_in_library` → `LibraryFindTarget` → destination-owned settlement (`crates/mbv-gui/src/gui_core/gui_library/find/`) → `GuiListReveal`.

See [proposal.md](proposal.md) for motivation and capability scope.

Constraints from the existing codebase:
- Synchronous core with edge-only `tokio`; parallel Remote Service I/O runs on dedicated `std::thread::spawn` workers sending into `std::sync::mpsc` channels and waking the core tick via `ClientWaker` / `spawn_waking_relay`.
- `ClientCore::tick` (`crates/mbv-client-core/src/app/client_core.rs`) runs `drain_search_results()` before `tick_input()`, so synchronous in-memory search results must populate the store directly during `SearchQuery` handling rather than bouncing through `search_tx`.
- `mbv-client-core` names no GUI toolkit and owns `App` and the search workers/channel; `mbv-gui` owns `GuiSearchStore`, the neutral `GuiListFrame` projection, and the window's `LibrarySearchControl`.
- Subsonic is strictly folder-mode (`getMusicFolders`, `getIndexes`, `getMusicDirectory`, plus now `search2`); ID3 tag-based `search3` and ID3 `albumId` lookups are forbidden (`subsonic-service` spec).
- No new third-party dependencies are required.

## Goals / Non-Goals

**Goals:**
- Query every enabled, available searchable Service (`Emby`, `Audiobookshelf`, `Subsonic`, `Feeds`) asynchronously in parallel, without blocking one Service behind another.
- Present results progressively under Service Group headings (`GuiRowRole::Heading`, Structural rows) with clear media-kind/context labels on each row.
- Provide a pointer-only, icon-only Service scope dropdown attached to the expanded top-bar search input (`All` by default, non-persistent on close/activate).
- Route every search result kind through the unified `FindInLibraryRequest` → `LibraryFindTarget` reveal pipeline, including cold destinations and multi-library Audiobookshelf setups.
- Keep the Service fan-out table clean and exhaustive on searchable Services so `add-filesystem-service` can later plug in a local folder-search arm without changing the UI or fan-out structure.

**Non-Goals:**
- Implementing Filesystem Service search (not yet landed in `main`).
- Persistent search history or sticky Service scope across dismissals.
- Keyboard shortcuts for the Service scope dropdown (pointer-only control in the mouse-first GUI).
- Cross-Service relevance ranking (results are grouped by Service in canonical order).
- Changing the retired TUI Search sidebar.

## Decisions

### D1. Searchable Service vocabulary and canonical order

Define closed `SearchService` and `SearchScope` enums in `mbv-ui-model/src/search_sidebar.rs`:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SearchService {
    Emby,
    Audiobookshelf,
    Subsonic,
    Feeds,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SearchScope {
    #[default]
    All,
    Service(SearchService),
}
```

Canonical Group heading and dropdown menu order: `Emby`, `Audiobookshelf`, `Subsonic`, `Feeds` (matching the top bar's tab order). `SearchService::display_name()` returns `"Emby"`, `"Audiobookshelf"`, `"Subsonic"`, `"Feeds"` (explicitly `"Feeds"`, never `"RSS"` from `ServiceMark::Rss::label()`).

A Service is included in `App::searchable_services()` when:
- `Emby`: `self.service_enabled(Service::Emby)` && `self.emby_snapshot().is_some()` && `!self.libs.is_empty()`
- `Audiobookshelf`: `self.service_enabled(Service::Audiobookshelf)` && `self.audiobookshelf_service_state() == ServiceState::Ready` && `!self.audiobookshelf_libraries.is_empty()`
- `Subsonic`: `self.service_enabled(Service::Subsonic)` && `self.subsonic_music_client_ready()` && `self.subsonic_music_folder_count() > 0`
- `Feeds`: `self.service_enabled(Service::Feeds)` && `self.has_feeds_subscriptions()`

`Snapcast` is a Management Service and never appears in `SearchService`.

*Alternative considered:* Reusing `mbv_queue::ServiceKind` directly. Rejected because `ServiceKind` includes `Twitch` (which has no library/search) and will carry queue-only kinds; a dedicated `SearchService` keeps every `match` exhaustive over searchable Services alone and gives `add-filesystem-service` one exact enum to extend.

### D2. Per-Service parallel worker fan-out, waking, and progressive merge

Replace the Emby-only search channel in `RuntimeChannels` with a multi-Service response channel and delete dead `App::spawn_search_sidebar_query` (no caller outside `mbv-gui/src/gui_core/gui_library/search.rs` uses it):

```rust
pub struct GlobalSearchHit {
    /// Stable, Service-scoped row key (e.g. "emby:<id>", "abs:book:<lib>:<id>",
    /// "abs:show:<lib>:<id>", "abs:ep:<lib>:<show>:<ep>",
    /// "sub:artist:<folder>:<name>", "sub:album:<folder>:<album>",
    /// "sub:track:<folder>:<album>:<track>", "feed:sub:<url>",
    /// "feed:entry:<len>:<url><guid>").
    pub key: String,
    pub service: SearchService,
    /// Primary label (item title / artist / album / book / show / feed name).
    pub title: String,
    /// Secondary media-kind + context label (e.g. "Movie", "Episode · Show",
    /// "Album · Artist", "Track · Artist", "Book · Author", "Podcast",
    /// "Episode · Podcast", "Feed", "Entry · Feed").
    pub subtitle: Option<String>,
    /// The unified Find in Library landing request executed on activation.
    pub target: FindInLibraryRequest,
}

pub struct GlobalSearchResponse {
    pub query_id: u64,
    pub service: SearchService,
    pub result: Result<Vec<GlobalSearchHit>, String>,
}
```

How dispatch, waking, and draining work:
1. **Waking relay**: Wrap `RuntimeChannels::search_rx` with `spawn_waking_relay` in `construct.rs` (matching `lib_rx`) so every async worker response wakes a sleeping `CoreThread` immediately without waiting for `CLIENT_IDLE_CADENCE`.
2. **`GuiSearchStore` state**:
   - `query_id: u64` (monotonic, incremented on every non-empty query text change; NOT incremented on scope change for the same query text)
   - `query: String`
   - `scope: SearchScope` (defaults to `SearchScope::All`)
   - `services: HashMap<SearchService, ServiceSearchState>` where `ServiceSearchState` is `Loading | Loaded(Vec<GlobalSearchHit>) | Failed(String)`
3. **Dispatch (`SearchQuery { query, scope }`)**:
   - If `query.trim().is_empty()`, clear `query` and `services`, keeping `scope` intact (closing/activating resets `scope` to `All`).
   - Target Services = `app.searchable_services()` when `scope == All`, or `[s]` when `scope == Service(s)` and `s` is searchable (empty when no searchable Service is available).
   - If `query` changed: bump `query_id`, clear `services`, set `scope`, then for each target Service:
     - For `SearchService::Feeds`: run `app.search_feeds_in_memory(&query)` **synchronously** and insert `ServiceSearchState::Loaded(hits)` directly on the same tick (because `ClientCore::tick` runs `drain_search_results()` before `tick_input()`, sending Feeds through `search_tx` would delay it by a tick and flash `"Searching…"`).
     - For Remote Services (`Emby`, `Audiobookshelf`, `Subsonic`): mark `ServiceSearchState::Loading` and spawn an independent `std::thread::spawn` worker via `App::spawn_global_search_for_service(query_id, service, &query)`.
   - If `query` is unchanged and only `scope` changed: update `scope`, and for every target Service in the new scope not yet present in `services`, either compute Feeds synchronously or mark `Loading` and spawn only that Service's worker under the existing `query_id`. Already-landed Services render immediately with zero extra requests.
4. **Draining (`drain_gui_search_results`)**: Drop any response whose `query_id != store.query_id`; otherwise update `services.insert(resp.service, Loaded(hits) | Failed(err))` and log failed Services via `tracing::info!`.
5. **Notice calculation over currently scoped Services**:
   - `any_loading = scoped.any(Loading)`
   - `any_rows = scoped.any(Loaded(hits) if !hits.is_empty())`
   - `all_failed = !scoped.is_empty() && scoped.all(Failed)`
   - Pass `loading && !any_rows` to `list_notice` in `search/neutral.rs`: while `any_loading && !any_rows`, paint `Loading` (`Searching…`). Once rows arrive from any Service, paint them immediately without covering them with the centered spinner overlay (updating `search/neutral/tests.rs` accordingly). If `!any_loading && all_failed`, paint `Failed` (`Search failed`). If `!any_loading && !any_rows && !all_failed` (including when 0 searchable Services are available), paint `Empty` (`No results`).

*Alternative considered:* Waiting on a barrier thread for all Services before sending one combined vector. Rejected because a slow remote server would stall instant local Feeds and fast LAN Emby hits.

### D3. Per-Service search implementations, partial failures, and result caps

Per-Service caps (25 hits per Service) keep the dropdown responsive and prevent one large catalog from crowding out other Services:

1. **Emby (`crates/mbv-client-core`)**:
   - Uses existing `EmbyClient::search_items(&query, 25)`.
   - Widens `is_navigable_type` in `mbv-ui-model/src/search_sidebar.rs` to also accept `"Video"` (Emby homevideos, already routed to `LibraryFindTarget::EmbyHomevideo` by `resolve_emby_find_target`), and adds `"Video"` to `SearchSidebar::type_sort_key`.
   - Maps each item to `GlobalSearchHit` with `FindInLibraryRequest::Emby { item_id, item_type }`.
   - Subtitle: for `Episode`, `"Episode · <episode_title>"` (series name as title, via `display_name_parts()`); for `Audio`, `"Track · <artist>"` or `"Track"`; for `MusicAlbum`, `"Album · <artist>"` or `"Album"`; for `MusicArtist`, `"Artist"`; for `Movie` / `Series` / `Season` / `Video`, human-readable kind (`"Movie"`, `"Series"`, `"Season"`, `"Video"`).

2. **Subsonic (`crates/mbv-subsonic` + `crates/mbv-client-core`)**:
   - Add folder-mode `search2` and `Directory.parent` to `mbv-subsonic`:
     - Request: `search2` with query pairs `query`, `artistCount=10`, `albumCount=10`, `songCount=15`, and `musicFolderId=<folder_id>`.
     - Bound: `SubsonicClient::REQUEST_HARD_BOUND` (5s) and `MAX_BODY_BYTES`.
     - DTOs in `crates/mbv-subsonic/src/dto.rs`:
       - Add `pub parent: Option<String>` (with `id` deserializer) to `Directory` (`getMusicDirectory` returns the directory's own `parent` folder id), plus `SubsonicClient::directory_with_parent(&self, id: &str) -> Result<Directory, SubsonicError>` (or expose `parent` cleanly) so multi-disc tracks can resolve `disc_folder -> album_folder`.
       - `Response.search_result2: Option<SearchResult2>` (`#[serde(rename = "searchResult2")]`)
       - `SearchResult2 { #[serde(default)] artist: Vec<Search2Artist>, #[serde(default)] album: Vec<Search2Album>, #[serde(default)] song: Vec<Search2Song> }`
       - Every optional field is `Option<...>` and ids use the existing `id` deserializer (string or integer, matching Subsonic server JSON shapes).
       - `Search2Artist { id, name: Option<String> }`
       - `Search2Album { id, parent: Option<String>, title: Option<String>, album: Option<String>, artist: Option<String> }`
       - `Search2Song { id, parent: Option<String>, title: Option<String>, album: Option<String>, artist: Option<String> }` (intentionally omitting ID3 `albumId` — folder-view `parent` is the only directory identity).
   - **Layout-aware folder-mode mapping**: Because Subsonic folder view maps `search2.artist` to root folders and `search2.album` to second-level folders, while `GuiMusicProjection` groups Subsonic artists strictly by tag-voted display name (`vote_artist`), the worker receives each folder's `(folder_id, album_only: bool)` (where `album_only` is true for `[subsonic.music].levels = ["album"]` OR when 2+ Subsonic folders aggregate, matching `subsonic-music-library`) plus a snapshot of cached tag-voted artist names per folder (`album_artist_cache`):
     - **Artists**: Collect unique case-insensitive artist names matching `query` from (a) `album_artist_cache` for that folder and (b) `artist` tags on returned `search2.album` and `search2.song` items — emitting unified `FindInLibraryRequest::Subsonic { library_id, group_id: None, artist_name: Some(name), album_id: None, track_id: None }` (subtitle `"Artist"`). Never emit raw `search2.artist` group/album folder names as `"Artist"`.
     - **Albums**:
       - In `album_only` / aggregate mode: map `search2.artist` entries (which ARE the root album folders) as albums (`FindInLibraryRequest::Subsonic { library_id, group_id: None, artist_name: None, album_id: Some(entry.id), track_id: None }`), skipping disc-level `search2.album` entries.
       - In `["group", "album"]` mode: map `search2.album` entries as albums (`FindInLibraryRequest::Subsonic { library_id, group_id: album.parent, artist_name: None, album_id: Some(album.id), track_id: None }`).
     - **Tracks**: Map `search2.song` entries using folder-view `song.parent` exclusively (never ID3 `albumId`): `FindInLibraryRequest::Subsonic { library_id, group_id: None, artist_name: None, album_id: song.parent, track_id: Some(song.id) }`.
   - **Multi-folder partial failure & fast-abort**: Iterate listed folders inside the Subsonic worker thread (capped at 25 total hits across artists, albums, tracks, deduped by row key). If at least one folder succeeds, log any per-folder error and return `Ok(hits)`. If a folder fails with `SubsonicError::Unreachable` or `SubsonicError::CredentialRejected`, abort remaining folders immediately (avoiding linear timeout stacking) and return `Err` if no prior folder succeeded.

3. **Audiobookshelf (`crates/mbv-audiobookshelf` + `crates/mbv-client-core`)**:
   - Add `AudiobookshelfClient::search_library_bounded(&self, key: &str, library_id: &str, query: &str, limit: usize, bound: Duration) -> Result<AudiobookshelfSearchResults, AudiobookshelfError>`:
     - Request: `GET /api/libraries/{encoded_id}/search?q={encoded_query}&limit={limit}` with `Authorization: Bearer {key}`.
     - Parses the real Audiobookshelf wrapper JSON shape (all collections `#[serde(default)]`, tolerant of server versions where `episodes` is absent):
       - `book: Vec<BookSearchHitWire>` where each item holds `{ library_item: BookWire, match_key: Option<String>, match_text: Option<String> }`
       - `podcast: Vec<PodcastSearchHitWire>` where each item holds `{ library_item: ShowWire, match_key: Option<String>, match_text: Option<String> }`
       - `episodes: Vec<EpisodeSearchHitWire>` where each item holds `{ library_item: ShowWire, episode: EpisodeWire }`
   - The Audiobookshelf worker queries each configured library `(library_id, kind)` (capped at 25 total hits):
     - **Book**: `FindInLibraryRequest::AudiobookshelfBook { library_id: Some(library_id), library_item_id }` (subtitle `"Book · <author>"` or `"Book"`).
     - **Podcast show**: Skip shows where `num_episodes == Some(0)` (Invariant 45: 0-episode shows are omitted from the Podcasts tree). Otherwise emit `FindInLibraryRequest::AudiobookshelfPodcast { library_id: Some(library_id), library_item_id, episode_id: None }` (subtitle `"Podcast · <author>"` or `"Podcast"`).
     - **Podcast episode**: Emit `FindInLibraryRequest::AudiobookshelfPodcast { library_id: Some(library_id), library_item_id, episode_id: Some(episode_id) }` (subtitle `"Episode · <podcast_title>"` or `"Episode"`).
   - **Episode fallback**: Snapshot matching already-loaded episodes from `audiobookshelf_browse[idx].detail_cache` (case-insensitive substring match on episode title, carrying `library_id`) before spawning the worker and merge with server episode hits, deduplicated by `(library_id, library_item_id, episode_id)`.
   - **Multi-library partial failure & fast-abort**: Return `Ok(hits)` whenever at least one library succeeds (logging per-library errors); abort remaining libraries immediately on `Unavailable` or `AuthenticationRejected`.

4. **Feeds (`crates/mbv-client-core`)**:
   - Synchronous `App::search_feeds_in_memory(&self, query: &str) -> Vec<GlobalSearchHit>` (case-insensitive substring match on trimmed query, capped at 25 hits: matching subscriptions first, then matching entries newest-first):
     - **Subscription**: matches `sub.name` or `sub.url` → `FindInLibraryRequest::FeedSubscription { feed_url }` (title `sub.name`, subtitle `"Feed"`).
     - **Entry**: matches `entry.title` or its subscription name → `FindInLibraryRequest::Feed { feed_url, guid }` (title `entry.title`, subtitle `"Entry · <sub_name>"` or `"Entry"`).

### D4. Find in Library extensions & settlement fixes (`mbv-ui-model`, `mbv-client-core`, `mbv-gui`)

Extend `FindInLibraryRequest` and `LibraryFindTarget` cleanly:

1. **Unified Subsonic artist/album/track + cold root waiting + multi-disc resolution**:
   - Unify `FindInLibraryRequest::Subsonic` to carry:
     ```rust
     Subsonic {
         library_id: String,
         group_id: Option<String>,
         artist_name: Option<String>,
         album_id: Option<String>,
         track_id: Option<String>,
     }
     ```
     (`FindInLibraryRequest::from_queue_item` populates `group_id: (!track.group_id.is_empty()).then(|| track.group_id.clone())`, `artist_name: None`, `album_id: Some(track.album_id.clone())`, `track_id: Some(track.track_id.clone())`).
   - `App::resolve_subsonic_find` resolves `library_id` against `subsonic_music_folder_ids()` and emits `LibraryFindTarget::Music { service: ServiceKind::Subsonic, lib_idx, group_id, artist_id: None, artist_name, album_id, track_id }`.
   - **Cold Music root guard (`find/music.rs`)**: Before calling `settled_miss()`, check whether the destination's root/group listing has landed:
     - For Subsonic (`dest.service == ServiceKind::Subsonic`): if `!core.app.music_groups_landed(&library)` (and not failed), return `FindStep::Waiting`; if root load failed, return `FindStep::Failed("Could not load this music library".into())`.
     - For Emby (`dest.service == ServiceKind::Emby`): if the library's root `nav_stack` level is absent or still loading, return `FindStep::Waiting`.
   - **Multi-disc Subsonic track fallback**: When `dest.service == ServiceKind::Subsonic`, `track_id` is `Some`, and `album_id` (from `song.parent`) is not found in the settled projection (because `song.parent` was a disc subfolder), trigger one guarded `SubsonicClient::directory_with_parent(disc_id)` lookup (keyed in `pending.started_loads`) to rewrite `pending.target.album_id` to `directory.parent` and re-settle against the parent album folder.
2. **Audiobookshelf multi-library `library_id` + Podcast show band reveal**:
   - Add `library_id: Option<String>` to `FindInLibraryRequest::AudiobookshelfBook` and `AudiobookshelfPodcast` (`Some` from Global Search, `None` from `QueueItem`). In `App::resolve_audiobookshelf_book_find` and `resolve_audiobookshelf_podcast_find`, match `library_id` against `self.audiobookshelf_libraries` first before falling back to loaded-item match / first matching kind.
   - Change `episode_id` from `String` to `Option<String>` on both `FindInLibraryRequest::AudiobookshelfPodcast` and `LibraryFindTarget::AudiobookshelfPodcast`.
   - In `find/other.rs::settle_podcasts`:
     - When `episode_id` is `None`: check `effective_count(state, show) == Some(0)` and return `FindStep::Failed("This podcast has no downloaded episodes".into())` (preserving Invariant 45, since 0-episode shows paint no band in `podcasts_projection/neutral.rs`). Otherwise open the show's band (`PodcastTree::store` + `commit_podcast_group_scope` + `start_audiobookshelf_podcast_fan_out`) and return `FindStep::Ready { key: GuiRowKey::new(PodcastGroupKey::row_of(&show_id)), expand: true }`.
     - When `episode_id` is `Some(ep)`: keep existing episode-level settlement unchanged.
3. **Feed subscription settlement**:
   - Add `FindInLibraryRequest::FeedSubscription { feed_url: String }` and `LibraryFindTarget::FeedSubscription { feed_url: String }`.
   - `App::resolve_feed_find_subscription` verifies `feed_url` is in `feeds_state().subscriptions`, else emits `LibEvent::Error`.
   - Add `FindStep::Settled` to `find.rs` (for destinations settled without a target row to focus, such as a 0-entry Feed subscription) and a list-filter clear hook on `GuiListReveal` (or clear Feeds' filter on destination settle).
   - In `find/other.rs::settle_feeds`: for `FeedSubscription { feed_url }`:
     - Set `gui.feeds_selection.selection.set = GuiCollectionSet::Checked(vec![feed_url.clone()])`.
     - If `state.loading` and the subscription has no loaded entries yet, return `FindStep::Waiting`.
     - Compute the first displayed entry using `feeds_projection`'s active `GuiListSort` (not raw `state.entries[sub_idx].first()`). If one exists, set `picked_entry` and return `FindStep::Ready { key, expand: false }`; if the subscription has 0 entries, clear `picked_entry` and return `FindStep::Settled`.
   - In `resolve_destination`: map `LibraryFindTarget::FeedSubscription { .. }` to `(feeds_pos?, GuiDestinationKind::Feeds)`.

### D5. Mouse-first icon-only Service scope dropdown + textbox combo (`mbv-gui`)

1. **Core → Window capability & reset facts**:
   - Add `pub searchable_services: Vec<SearchService>` and `pub search_reset_epoch: u64` to `GuiLibrarySection` (with `Default`-friendly or explicit helper updates across constructors, tests, and benches).
   - `search_reset_epoch` increments in `GuiCore` whenever `search_activate` runs, so **both** mouse-click activation (`LibraryListView` → `GuiListIntent::Press` → core) and keyboard `Enter` activation reliably signal the window to collapse `LibrarySearchControl`, clear `query` + `highlight`, and reset `scope` to `SearchScope::All`.
   - Update `GuiLibraryCommand::SearchQuery { query: String, scope: SearchScope }` and `GuiLibraryCommand::SearchActivate { key: String }`.
2. **Dropdown/textbox combo layout & Blitz popup discipline (`LibrarySearchControl`)**:
   - Collapsed state: unchanged Search icon button (`IconButton`, `ControlGlyph::Search`).
   - Expanded state: widen the slide box from `220px` to `256px` when `searchable_services.len() >= 2` (keeping `220px` when omitted so input text width stays generous). Inside the slide box, paint one joined combo:
     - **When `searchable_services.len() >= 2`**: an attached leading icon-only dropdown trigger button (`button` with `aria-label` and `tooltip` naming `"Search: All"` or `"Search: <Service>"`, showing **only** the icon: the active Service's mark or a neutral `All` icon, with **no text label**, and **no `data-library-list-mark`** DOM attribute so Library header mark tests are unaffected). Pointer-only: no keyboard chord opens it.
     - **Search input (`Field` with `FieldLook::Search`)** directly attached to the right of the trigger button (seamless joined edge).
   - **Sibling popup mount & `z-index` (Blitz clipping fix)**: Mount the scope `Menu` as a **sibling** of the `overflow-hidden` slide box inside the outer `div.relative` (never inside `overflow-hidden`). Add a dedicated CSS rule (`[data-search-scope-menu]`) setting `--popup-z: 36` (above the results card at `z-index: 35` and Queue stage at `z-30`) and compact/right-aligned placement (`right: 0; width: max-content; min-width: 180px;`) so it never clips off the right edge of `main.overflow-hidden`.
   - The scope `Menu` lists:
     - `All` (`MenuMark::Radio(scope == All)` + leading All icon + `MenuFlag::SpaceBelow`)
     - One row per `service` in `searchable_services` (`MenuMark::Radio(scope == Service(s))` + leading Service mark without `data-library-list-mark` + `service.display_name()`).
   - **Mouse-first blur, click-away, debounce, and `Esc` discipline**:
     - Store `scope: SearchScope` and `scope_menu_open: bool` on `LibrarySearchState`.
     - Clicking the trigger button calls `stop_propagation()` on `onpointerdown` and toggles `scope_menu_open` (re-focusing the input when closing via trigger).
     - `blur_search_field()` does NOT collapse the expanded combo while `scope_menu_open` is true or while an inside-press guard is armed.
     - Pass `&library` into `window/app/pointer.rs::press`: an outside press closes `scope_menu_open`, and if `query.is_empty() && !focused`, also collapses the search control.
     - `set_search_scope(scope)` calls `self.cancel_search_send()` (preventing a stale 200ms debounce timer from firing a duplicate query), updates `scope`, closes `scope_menu_open`, re-focuses the input, and if `!query.is_empty()`, sends `GuiLibraryCommand::SearchQuery { query, scope }` immediately. `on_search_timer()` reads live `self.search.peek().scope`.
     - Check `state.search_scope_menu_open()` at the top of `route_search_hold_key` (`window/library/keys.rs`) **regardless of `search_field_focused()`**: pressing `Esc` closes `scope_menu_open` and re-focuses the input on every screen (Library, Playlists, Snapcast) without letting `Esc` leak to `screen_gate.rs`. Pressing `Esc` again calls `close_library_search()` (resetting `query`, `highlight`, `scope = All`, collapsing, and sending `SearchClose`).
     - In `activate_search_row()` AND in the `LibrarySearchControl` effect observing `search_reset_epoch`, cancel any pending debounce timer, reset `self.search.set(initial_library_search())`, and call `collapse_search()`.
     - When `searchable_services` changes and no longer contains the active `SearchScope::Service(s)`, reset `scope` to `SearchScope::All`.
3. **Grouped results list (`GuiListFrame`)**:
   - `gui_library/search/neutral.rs` emits `GuiRowRole::Heading` (`key: "heading:<service>"`, `title: service.display_name()`) before each Service's hits (with `GuiRowRole::Spacer` between sections), and `GuiRowRole::Leaf` for each hit (`key`, `title`, `subtitle`).
   - Anchor the results dropdown card right-aligned (`right: 0; min-width: 320px;`) so wider titles, subtitles, and Group headings never clip past the window's right edge.
   - Update `LibraryState::move_search_highlight` and the initial highlight effect in `LibrarySearchControl` to filter to `row.role == GuiRowRole::Leaf`, so `Up`/`Down` and initial highlight never land on a Group heading or Spacer.

### D6. Roadmap compatibility with `add-filesystem-service`

Every multi-Service dispatch site matches exhaustively on `SearchService`:
- `App::searchable_services()`
- `App::spawn_global_search_for_service(...)`
- `SearchService::display_name()` / `neutral.rs` Group heading
- `LibrarySearchControl` scope icon/menu

When `add-filesystem-service` lands (or is amended afterward), adding `SearchService::Filesystem` produces compiler-checked exhaustive sites for local folder search, Group heading, and scope menu entry without restructuring the search pipeline.

## Risks / Trade-offs

- **[Cold Music root on first Find in Library]** → Mitigated by checking root-load state in `find/music.rs` before `settled_miss()` so Find in Library waits for `getIndexes` / Emby root load instead of failing on Tick 1.
- **[Subsonic folder-mode vs. ID3 ID namespaces]** → Mitigated by strictly banning ID3 `song.albumId`, branching `search2` mapping by folder layout (`album_only`/aggregate vs `["group", "album"]`), deriving artist hits from tag-voted artists rather than root folder names, and resolving multi-disc `disc_folder -> album_folder` via `Directory.parent`.
- **[Audiobookshelf `/api/libraries/{id}/search` server version variance]** → Mitigated by parsing the exact wrapped `{ libraryItem, matchKey, matchText }` / `{ libraryItem, episode }` DTOs with `#[serde(default)]`, carrying `library_id` onto `FindInLibraryRequest`, excluding 0-episode shows (Invariant 45), and merging loaded `detail_cache` episode matches.
- **[Blitz popup clipping, `z-index`, click-away, and blur/`Esc` races]** → Mitigated by mounting the scope `Menu` outside `overflow-hidden` at `--popup-z: 36` right-aligned, wiring `window/app/pointer.rs::press`, gating `route_search_hold_key` on `search_scope_menu_open()`, and driving post-activation reset from `search_reset_epoch`.
- **[Multi-folder / multi-library timeout stacking]** → Mitigated by returning partial hits whenever >=1 folder/library succeeds and fast-aborting remaining folders/libraries on `Unreachable` / `CredentialRejected` / `AuthenticationRejected`.
