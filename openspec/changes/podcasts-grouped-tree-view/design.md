# Design

## Context

See `proposal.md` for motivation and scope.

Today, an Audiobookshelf Podcasts destination renders through `crates/mbv-gui/src/gui_core/gui_library/podcasts_projection.rs` as a flat `GuiListFrame` (`GuiListShape::Flat`) with:
- A header collection dropdown (`GuiPodcastsCollectionSite`) offering `All` plus every subscribed show.
- A header sort control (`GuiSortTarget::Podcasts`: `Title` / `Newest` / `Oldest`), List layout switch (`GuiLayoutList::Podcasts`: `Compact` / `Large` / `Thumbnails`), A–Z letter rail under `Title` sort, and three Fact columns (`Date`, `Duration`, `Description`).
- Eager per-show episode fan-out whenever `All` is active: `AudiobookshelfBrowseState` in `crates/mbv-ui-model/src/audiobookshelf_browse/podcast.rs` holds `committed_show_pill: Option<String>`, which only distinguishes `Some(show_id)` (one show) from `None` (fan out to every show in `state.shows`). There is currently no "fetch no per-show details" state for a closed tree, and failed detail fetches in `crates/mbv-client-core/src/app/dispatch/library/event/audiobookshelf.rs` cache an empty `Vec::new()` to stop retry loops, which prevents retrying on reopen.
- `AudiobookshelfShow` in `crates/mbv-audiobookshelf/src/catalog.rs` does not currently parse `media.numEpisodes`, even though Audiobookshelf 2.36's `GET /api/libraries/{id}/items` endpoint returns `media.numEpisodes` on every podcast item (verified against a live Audiobookshelf 2.36 server: populated shows return integer counts such as `3` or `317`, and empty shows return `0`).

**Prerequisite (`homevideos-grouped-tree-view`)**: This design assumes `homevideos-grouped-tree-view` lands first and reuses its shared tree and persistence additions:
- Destination-neutral inline segmented switch on `Collection` band rows (`GuiRowSwitchFrame`, `GuiRowSwitchOptionFrame`, `GuiListRowFrame::switch`, `GuiListAct::RowChoice(GuiRowKey, GuiChoiceKey)`, and `band.rs` sibling switch rendering with `stop_propagation`).
- `PinnedRow` pinned-category reveal fix (pressing a pinned `GuiRowRole::Collection` row scrolls home without closing).
- `IncomingWindow` (`Days7` / `Days14` / `Days30`, defaulting to `Days7`) and `GuiLaunchIncomingWindow` / `GuiLaunchIncomingDays` in `crates/mbv-config/src/gui_launch_state.rs`.

No new external crates or dependency upgrades are required.

## Goals / Non-Goals

**Goals:**
- Reuse `GuiListShape::Tree` and the `homevideos-grouped-tree-view` row-switch and `IncomingWindow` infrastructure so Podcasts behaves identically to `homevideos`, TV Shows, and Music trees while keeping `crates/mbv-gui/src/window/` completely destination-neutral.
- Read `media.numEpisodes` from Audiobookshelf's existing show catalog response so closed show bands show accurate episode counts and omit empty shows with zero extra HTTP requests.
- Enforce true lazy episode loading in `mbv-ui-model` and `mbv-client-core` via a three-state `PodcastDetailScope` (`None`, `AllShows`, `Show(String)`) and explicit `detail_failed_ids` tracking so closed trees fetch zero show details, opening a show fetches only that show, opening `Incoming` fans out across non-empty shows, and reopening a failed group retries cleanly.
- Persist both the open group and the `Incoming` rolling window (`7d` / `14d` / `30d`) per Podcasts library in `GuiLaunchState` with backward-compatible migration of pre-change launch files.
- Keep Audiobooks, Feeds, Emby libraries, Home, Search, and Playlists unaffected.

**Non-Goals:**
- Adding a `Favourites` or `In Progress` band to Podcasts (Audiobookshelf has no native podcast favourites; only `Incoming` sits above the subscribed shows).
- Consuming Audiobookshelf's `/api/libraries/{id}/recent-episodes` or `/api/libraries/{id}/personalized` (`Newest Episodes`) endpoints for `Incoming` (probed on live ABS 2.36: `recent-episodes` filters out finished/older items and returns a truncated subset, and `Newest Episodes` returns at most one episode per show; the existing bounded per-show fan-out populates the full `detail_cache` for accurate 7d/14d/30d filtering and instant show switching).
- Changing the Podcasts episode Hero layout, facts, artwork, or Play/Enqueue actions.
- Adding show-level Play / Enqueue / Shuffle actions or context menus on top-level category bands.

## Decisions

### D1: Parse `media.numEpisodes` on `AudiobookshelfShow` (`mbv-audiobookshelf`)

Extend `PodcastMediaWire` in `crates/mbv-audiobookshelf/src/catalog.rs` with:
```rust
#[serde(rename = "numEpisodes", default)]
pub(super) num_episodes: Option<usize>,
```
and add `pub num_episodes: Option<usize>` to `AudiobookshelfShow`.

- **Why**: Live probing of Audiobookshelf 2.36 confirmed `GET /api/libraries/{id}/items` already returns `media.numEpisodes` on every podcast show (including `0` for empty shows). Reading it during the existing paged show catalog fetch provides closed show counts and empty-show filtering with zero additional API calls.
- **Backward compatibility**: `#[serde(default)]` leaves `num_episodes` as `None` for any older test fixture that omits `numEpisodes`. When projecting a show band:
  - Once `state.detail_cache.get(&show.library_item_id)` has landed, its length (`episodes.len()`) is the authoritative episode count.
  - Before detail lands, `show.num_episodes` supplies the count.
  - Shows whose effective count is `Some(0)` are omitted from the tree; shows with `None` remain listed with no trailing count until detail lands.
- **Alternative considered**: Fetching every show's expanded item up front to count episodes. Rejected because it defeats lazy loading and issues N requests even when every group is closed.

### D2: Three-state `PodcastDetailScope` and `detail_failed_ids` (`mbv-ui-model` + `mbv-client-core`)

Replace `AudiobookshelfBrowseState::committed_show_pill: Option<String>` with a three-state enum in `crates/mbv-ui-model/src/audiobookshelf_browse/podcast.rs`:
```rust
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum PodcastDetailScope {
    /// No per-show episode fetches should run (all tree groups closed).
    None,
    /// Fetch every non-empty show's downloaded episodes (Incoming open).
    #[default]
    AllShows,
    /// Fetch only this single show's downloaded episodes.
    Show(String),
}
```
And add `pub detail_failed_ids: HashSet<String>` to `AudiobookshelfBrowseState`.

- **Why**:
  1. `handle_audiobookshelf_shows_fetched`, `handle_audiobookshelf_podcast_detail_fetched`, and `audiobookshelf_refresh` all automatically call `start_audiobookshelf_podcast_fan_out(index)`. With `Option<String>`, there is no way to represent "all groups closed — fetch nothing", so landing show pages or pressing Refresh with all groups closed would eagerly fan out to every show.
  2. Today `handle_audiobookshelf_podcast_detail_fetched` caches `Vec::new()` on `Err(_)` so the fan-out does not spin forever, which makes a transient network error look permanently empty until a full Refresh. Recording the failed `library_item_id` in `detail_failed_ids` (only when `detail_cache` has no prior cached episodes) keeps automatic repaints and fan-out idempotent (`start_audiobookshelf_detail_inner` skips shows in `detail_failed_ids` when `!force`), while allowing a user reopen (`OpenCollection`) to clear the failure mark and retry.
- **Core API (`mbv-client-core`)**:
  - Expose `App::set_audiobookshelf_podcast_scope(&mut self, index: usize, scope: PodcastDetailScope)` (replacing `set_audiobookshelf_show_pill`, keeping ADR 0042/0043 intent-method discipline with no `pub` `App` fields).
  - Expose `App::clear_audiobookshelf_detail_failed(&mut self, index: usize, show_id: Option<&str>)` (clears one show id when `Some(id)`, or clears all `detail_failed_ids` for `index` when `None`).
  - In `start_audiobookshelf_podcast_fan_out` and `audiobookshelf_refresh`:
    - `PodcastDetailScope::None` -> `required = Vec::new()` (zero per-show requests).
    - `PodcastDetailScope::Show(id)` -> `required = vec![id.clone()]`.
    - `PodcastDetailScope::AllShows` -> every show in `state.shows` with `show.num_episodes != Some(0)`.
  - In `commit_catalog_replacement`: reset `PodcastDetailScope::Show(id)` to `PodcastDetailScope::None` if `id` disappeared from `self.shows`, and prune `detail_failed_ids` to surviving shows.
  - On `Ok(episodes)` in `handle_audiobookshelf_podcast_detail_fetched`: remove `library_item_id` from `detail_failed_ids` and insert into `detail_cache`.
  - In `ensure_podcast_dependents` (`crates/mbv-gui/src/gui_core/gui_library/podcasts.rs`): stop calling `app.ensure_audiobookshelf_latest_shelf(&library_id)` (the Podcasts tree does not consume the `Newest Episodes` shelf; Home keeps its own shelf fetch).
- **Alternative considered**: Keeping `committed_show_pill: Option<String>` and gating fan-out only inside `mbv-gui`. Rejected because `mbv-client-core`'s own `handle_audiobookshelf_shows_fetched` and `audiobookshelf_refresh` directly call `start_audiobookshelf_podcast_fan_out`, which would bypass a GUI-only gate.

### D3: Podcasts tree hierarchy, branch-scoped keys, and row shape

Restructure `crates/mbv-gui/src/gui_core/gui_library/podcasts_projection/` into a tree projection mirroring `shows_projection` and `homevideos-grouped-tree-view` (`keys.rs`, `neutral.rs`, `resolve.rs`):

1. **List identity & shape**:
   - `id`: `GuiListId::new(format!("podcasts:{lib_idx}:tree"))` (separates tree window `ListState` — scroll, open set, filter — from the retired flat `podcasts:{lib_idx}`).
   - `shape`: `GuiListShape::Tree`.
   - `open_seed`: `gui.podcast_open_groups.get(&lib_idx).and_then(|opt| opt.as_ref()).map(GuiPodcastGroup::row_id).map(GuiRowKey::new)`.
   - `letters`: `None`.
2. **Top-level category rows (`GuiRowRole::Collection`, `depth: 0`, `expandable: true`, `hover_actions: { actions: [], toggle: true }`)**:
   - `Incoming`:
     - Key: `podcast-group:incoming`
     - Title: `"Incoming"`
     - Trailing count: `"{n} episode(s)"` when `n > 0` (count of currently cached episodes matching the active rolling window).
     - `switch`: `Some(incoming_window_switch(window))` — reusing the neutral `GuiRowSwitchFrame` (`7d` / `14d` / `30d`, active option marked) from `homevideos-grouped-tree-view`.
   - `Spacer`:
     - Key: `podcast-spacer:shows`, `GuiRowRole::Spacer`, `depth: 0` — emitted only when at least one non-empty show follows.
   - Show groups:
     - One per show in `state.shows` (already sorted alphabetically by `show.title.to_lowercase()`) whose effective episode count is not `Some(0)`.
     - Key: `podcast-group:show:{library_item_id}`
     - Title: `show.title`
     - Trailing count: `"{n} episode(s)"` when effective count (`detail_cache` length if loaded, else `show.num_episodes`) is `Some(n)` with `n > 0`.
3. **Episode rows (`GuiRowRole::Root`, `depth: 1`, `expandable: false`, `hover_actions: { actions: [Play, Enqueue], toggle: false }`)**:
   - Under `Incoming`:
     - Key: `podcast-incoming:{encoded}` (where `{encoded}` is `GuiPodcastEpisodeId::encode()`).
     - Title: `episode.title`
     - Subtitle: parent show's title (`show.title`)
     - Trailing: `row_date(episode.published_at)` (`GuiMetaKindFrame::Date`)
   - Under `Show(show_id)`:
     - Key: `podcast-show:{show_id}:{encoded}`
     - Title: `episode.title`
     - Subtitle: `episode_duration(episode.duration_seconds, progress, &row_state)` (remaining time while resuming, else total duration, `None` when unknown — avoids repeating the show title already shown on the parent band, mirroring `homevideos` folder rows).
     - Trailing: `row_date(episode.published_at)` (`GuiMetaKindFrame::Date`)
   - Every episode row carries `art` (`row_thumb_frame` with compact show cover from `catalog_show_row_source`), `play` (`Some(GuiHomeRowStateFrame::from(&row_state))`), and supports selection (Hero), double-click Play, hover `Play` / `Enqueue`, right-click context menu (`GuiLibraryMenuRow::Audiobookshelf(encoded)`), multi-select (`SetMarks`), and drag-and-drop (`Drop`).
4. **Ordering & `Incoming` rolling window**:
   - Reuse `IncomingWindow` (`Days7`, `Days14`, `Days30`, default `Days7`) introduced by `homevideos-grouped-tree-view`.
   - Include an episode in `Incoming` iff `episode.published_at.is_some_and(|pub_secs| now_secs.saturating_sub(pub_secs) <= window.secs())`.
   - Played/finished state does not filter or reorder `Incoming`; finished and in-progress episodes keep their `play` marks.
   - Episodes without a parseable `published_at` are excluded from `Incoming` and sort last under their show band.
   - Both `Incoming` and every show band sort episodes newest-first by `published_at` with `(library_item_id, episode_id)` tie-breaker.
5. **Header & notices**:
   - Header: `GuiServiceMarkFrame::Audiobookshelf`, filter field (`placeholder: "Filter episodes"`, `label: "Filter episodes"`), `GuiListRefreshFrame::Idle`. `sort: None`, `layout: None`, `columns: Vec::new()`, `choices: Vec::new()`.
   - Notices: when `state.shows.is_empty()` and loading -> `Loading…`; when `state.shows.is_empty()` and `state.error.is_some()` -> `Couldn’t load this library.`; when catalog landed with zero non-empty shows -> `No episodes`. Once non-empty shows exist, emit the tree rows immediately and let open groups populate progressively as per-show detail fetches land.
6. **Branch-scoped selection & Hero lookup**:
   - Store the picked episode's branch-scoped row key (`Pick<String>`) in `GuiPodcastsSelection::picked_row` (mirroring `GuiShowsSelection` and `homevideos`).
   - Selecting an episode in `Incoming` highlights that exact row in `Incoming`, while selecting the same episode under its show band highlights that row under the show band.
   - Hero lookup extracts `GuiPodcastEpisodeId` from the branch-scoped key (or a legacy unprefixed `GuiPodcastEpisodeId::encode()` key) and passes it to the existing `podcast_hero(app, lib_idx, &episode)`.

### D4: Open-group state, resolver, row art, and refresh

- **Core GUI state (`GuiClientState`)**:
  - Define:
    ```rust
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum GuiPodcastGroup {
        Incoming,
        Show(String),
    }
    ```
  - Store `podcast_open_groups: HashMap<usize, Option<GuiPodcastGroup>>` and `podcast_windows: HashMap<usize, IncomingWindow>` alongside `podcast_libs: HashMap<usize, GuiPodcastsSelection>` (simplified to hold `picked_row: Pick<String>` only).
  - Clear all three in `gui_settings/reset.rs` (`reset_ui_state`).
- **On `GuiListAct::OpenCollection(key)`**:
  - Parse `key` into `Option<GuiPodcastGroup>` (`podcast-group:incoming` -> `Some(Incoming)`, `podcast-group:show:{id}` -> `Some(Show(id))`, else `None`).
  - Store in `gui.podcast_open_groups`.
  - Clear failed detail marks for the newly opened group (`Incoming` -> `clear_audiobookshelf_detail_failed(lib_idx, None)`, `Show(id)` -> `clear_audiobookshelf_detail_failed(lib_idx, Some(id))`).
  - Commit the new `PodcastDetailScope` and run `ensure_gui_destination(GuiDestinationKind::Podcasts { lib_idx })`.
  - Trigger an immediate launch-state save (matching Shows and homevideos).
- **On `GuiListAct::RowChoice(row_key, choice_key)`**:
  - When `row_key == "podcast-group:incoming"` and `choice_key` parses as `IncomingWindow` (`7d` / `14d` / `30d`), store in `gui.podcast_windows` and trigger an immediate launch-state save. `Incoming` recomputes immediately from `state.detail_cache` with zero extra network calls.
- **On `GuiListAct::Header(Refresh)`**:
  - Clear `detail_failed_ids` for the active scope (`Incoming` -> all, `Show(id)` -> that show) and invoke `app.audiobookshelf_refresh(false)`. Because `audiobookshelf_refresh` reads `PodcastDetailScope`, Refresh refetches the show catalog pages plus only the open group's episodes in place (zero per-show fetches if all groups are closed).
- **Row art (`rows_in_view.rs`)**:
  - `scope_layout` for `GuiRowArtScope::Podcasts` returns `None` (same as `Music` and `Shows` — always compact tree thumb size).
  - `podcasts_projection::resolve::rows_in_view` maps each visible depth-1 episode row key to its canonical `GuiPodcastEpisodeId::encode()` string (ignoring category and spacer rows) so `podcast_row_source` continues to resolve show cover art unchanged.
- **Filter interaction**:
  - While the Library filter narrows the tree, `subtree_kept` reveals matching rows across already-loaded groups; closed unloaded shows stay unloaded (no fetch storm on typing).

### D5: Launch-state persistence & legacy migration (`mbv-config` + `launch.rs`)

- **Shared `Incoming` window field in `GuiLaunchState`**:
  - Generalize `homevideos-grouped-tree-view`'s `feed_incoming_windows: Vec<GuiLaunchIncomingWindow>` to:
    ```rust
    #[serde(default, alias = "feed_incoming_windows")]
    pub incoming_windows: Vec<GuiLaunchIncomingWindow>,
    ```
  - `GuiLaunchIncomingWindow` is already keyed by `TabIdentity`, so Emby `homevideos` (`ServiceKind::Emby`) and Audiobookshelf Podcasts (`ServiceKind::Audiobookshelf`) share one table without bumping `GUI_LAUNCH_STATE_VERSION` or breaking launch files written by `homevideos-grouped-tree-view`.
  - Retain unpresented destinations' saved windows in `GuiClientState` so early saves before Audiobookshelf connects never drop saved Podcasts windows.
- **Open group persistence & migration**:
  - Store in `GuiLaunchState::collections` under existing `GuiLaunchCollectionTarget::Podcasts`:
    - `["incoming"]` for `Incoming`
    - `["show:{library_item_id}"]` for `Show(library_item_id)`
    - `[]` (or omitted) when all groups are closed.
  - On restore for a Podcasts destination (waiting/retrying until `state.shows` has landed, or accepting `["incoming"]` immediately):
    - `["incoming"]` -> `Some(GuiPodcastGroup::Incoming)`
    - `["show:{id}"]` -> `Some(GuiPodcastGroup::Show(id))` if `id` is a non-empty show in `state.shows`, else `None`
    - Legacy single raw show id `[raw_id]` (saved by the old collection dropdown when 1 show was checked) -> `Some(GuiPodcastGroup::Show(raw_id))` if `raw_id` is a non-empty show in `state.shows`, else `None`
    - Empty `[]` (old `All`) or 2+ entries (old multi-show check) -> `None` (all groups start closed).
- **Pick persistence (`launch/picks.rs`)**:
  - Save the branch-scoped row key (`podcast-incoming:{encoded}` or `podcast-show:{show_id}:{encoded}`).
  - On restore, accept both branch-scoped keys and legacy raw `GuiPodcastEpisodeId::encode()` strings (normalizing legacy raw keys to `podcast-show:{show_id}:{encoded}` so pre-change saved picks keep resolving).

### D6: Cleanup of removed flat Podcasts machinery

- Remove `GuiPodcastsCollectionSite`, `GuiCollectionTarget::Podcasts`, `GuiSortTarget::Podcasts`, `GuiLayoutList::Podcasts`, `PODCAST_COLUMNS`, and letter-heading builders from `podcasts_projection`, `collection.rs`, `collection_command.rs`, `list_sort.rs`, and `list_layout.rs`.
- Keep `GuiLaunchCollectionTarget::Podcasts` in `mbv-config` so pre-change launch files deserialize cleanly and open-group persistence reuses the same target tag.
- Leave Feeds, Audiobooks, Emby libraries, Music, Shows, Home, Search, and Playlists untouched.

## Risks / Trade-offs

- **[Risk] Opening `Incoming` on a library with many subscribed shows triggers N detail requests** -> Mitigation: Reuses the existing bounded fan-out (`MAX_PODCAST_DETAILS_IN_FLIGHT = 4`) and skips known-empty shows (`num_episodes == Some(0)`). Episodes stream into `Incoming` progressively as each show finishes, and once cached, switching `7d` / `14d` / `30d` or opening individual shows requires zero extra requests.
- **[Risk] Server fixture or older ABS server omits `media.numEpisodes`** -> Mitigation: `num_episodes` is `Option<usize>` with `#[serde(default)]`; when `None`, the show still appears in the tree with no trailing count until its episodes are fetched, and `detail_cache` length becomes authoritative once loaded.
- **[Risk] Launch-state restore runs before ABS show catalog pages finish loading** -> Mitigation: For saved `show:{id}` or legacy `[raw_id]` entries, `restore_gui_launch_entry` returns `false` (retry) while `state.shows.is_empty()` and catalog pages are still in flight, then validates against the landed show list so a valid saved show is never prematurely dropped.
- **[Risk] Clock drift / future-dated `publishedAt` in `Incoming` window** -> Mitigation: `now_secs.saturating_sub(pub_secs) <= window.secs()` saturates future timestamps to `0` so slightly skewed episode dates remain included instead of underflowing.
- **[Risk] Regression in existing `mbv-client-core` podcast browse tests when replacing `committed_show_pill`** -> Mitigation: `PodcastDetailScope::default()` is `AllShows`, preserving existing `mbv-client-core` test expectations while the GUI explicitly commits `None` / `AllShows` / `Show(id)`.
