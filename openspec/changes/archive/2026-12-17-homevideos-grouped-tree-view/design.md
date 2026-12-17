# Design

## Context

See `proposal.md` for motivation and scope.

Today, an Emby `homevideos` library listed in `config.feed_view_libraries` (classified by `App::is_feed_home_video_library`) renders through `emby_projection` as a flat `GuiListFrame` (`GuiListShape::Flat`) with:
- A header collection dropdown (`GuiEmbyFeedCollectionSite`) holding `All`, each root folder, and `Favourites`.
- A header sort control (`Title` / `Newest` / `Oldest`) and List layout switch (`Compact` / `Large` / `Thumbnails`).
- Two Fact columns (`Date`, `Runtime`) backed by `FeedHomeVideoState` in `mbv-client-core`, which already caches `FeedHomeVideoSelection::All`, per-folder `FeedHomeVideoSelection::Folder(id)`, and `folder_counts: HashMap<String, usize>` (populated without fetching per-folder videos).

Meanwhile, the Shows destination (`shows_projection`) and Music destination (`music`) already share the `GuiListShape::Tree` infrastructure in `crates/mbv-gui/src/window/components/list/library/tree/`:
- Top-level `GuiRowRole::Collection` rows painted by `band.rs` as raised bands with chevron, upper-cased label, and trailing count.
- Depth-1 playable items painted by `root.rs` (`GuiRowRole::Root`, `depth: 1`, `expandable: false`) with art thumb, title, subtitle, trailing meta, play mark, and hover `Play` / `Enqueue` actions.
- Accordion semantics (one open sibling per level), 150 ms open/close animation, pinned headers (`pinned.rs`), `OpenCollection(Option<GuiRowKey>)` persistence reporting, and `open_seed` restore.

No new external crates or dependency upgrades are required.

## Goals / Non-Goals

**Goals:**
- Reuse `GuiListShape::Tree` and the existing `band.rs` / `root.rs` / `pinned.rs` / `write.rs` tree mechanics so a `homevideos` feed-view library behaves identically to Shows and Music trees.
- Keep `crates/mbv-gui/src/window/` completely destination-neutral by introducing a generic row-level single-choice switch on `GuiListRowFrame` and a corresponding `GuiListAct::RowChoice` intent.
- Preserve lazy loading via `FeedHomeVideoState` and `gui.favourites`: closed folder bands read `folder_counts` without fetching folder videos, and only the open group's target is fetched or refreshed.
- Persist both the open group and the `Incoming` rolling window (`7` / `14` / `30` days) in `GuiLaunchState` with clean backward compatibility for pre-change launch files.
- Keep all non-feed-view Emby libraries (Movies, plain libraries, aggregates), Shows, Music, Podcasts, Audiobooks, and Feeds unchanged.

**Non-Goals:**
- Changing `App::is_feed_home_video_library` or `[library].feed_view_libraries` config semantics.
- Supporting nested sub-folders beyond depth 1 (root folders -> videos); Emby's `FeedHomeVideoState` models direct root folders and their recursive videos.
- Adding folder-level Play / Enqueue / Shuffle actions or context menus on top-level group bands (confirmed expand/collapse only).
- Adding a TUI view (the GUI Client is the sole Client).

## Decisions

### D1: Dedicated tree projection module for feed-group `homevideos` libraries

Split the feed-group tree projection out of the flat `emby_projection` path into a focused module alongside `shows_projection` (e.g., `crates/mbv-gui/src/gui_core/gui_library/emby_feed_projection.rs` with `keys.rs`, `neutral.rs`, `resolve.rs`, or submodules under `emby_projection/feed_tree/`).

- **Why**: `emby_projection` currently interleaves plain-mode flat lists, Favourites view swapping, Fact columns, letter rails, and feed-group dropdown state. Keeping the tree projection, branch-scoped keys, and tree resolver in its own cohesive module mirrors `shows_projection` and keeps every file well under the 800-line limit.
- **Dispatch boundary**: `emby_projection::neutral::section`, `resolve`, `resolve_hero`, and `emby::open_emby` / `ensure` / `refresh` dispatch to the feed-tree path whenever `app.is_feed_home_video_library(lib_idx)` is true. Plain Emby libraries and aggregates remain untouched.
- **List ID**: `GuiListId::new(format!("emby:{lib_idx}:feed-tree"))` (or keeping `emby:{lib_idx}:all`? Using `emby:{lib_idx}:tree` cleanly separates the tree list's window `ListState` — scroll, open set, filter — from plain flat lists and mirrors `shows:{lib_idx}:tree`).
- **Alternative considered**: Branching inside the existing flat `emby_projection/neutral.rs` and `resolve.rs`. Rejected because `emby_projection.rs` is already 714 lines and mixing flat/tree keys, `open_seed`, and Favourites-as-group vs Favourites-as-view would tangle two distinct models.

### D2: Tree hierarchy, branch-scoped keys, and row shape

Mirror `shows_projection/neutral/rows.rs` exactly:

1. **Top-level category rows (`GuiRowRole::Collection`, `depth: 0`, `expandable: true`, `hover_actions: { actions: [], toggle: true }`)**:
   - `Incoming`: key `emby-feed-group:incoming`, title `"Incoming"`, trailing count `"{n} video(s)"` when `FeedHomeVideoSelection::All` has landed and `n > 0`, inline row switch `[("7d", "7d"), ("14d", "14d"), ("30d", "30d")]` with the active window marked.
   - `Favourites`: key `emby-feed-group:favourites`, title `"Favourites"`, trailing count `"{n} favourite(s)"` when `gui.favourites` has landed and `n > 0`.
   - `Spacer`: key `emby-feed-spacer:folders`, `GuiRowRole::Spacer`, `depth: 0` — emitted only when at least one non-empty folder group follows.
   - Folder groups: one per root folder in Emby's root listing order that has `folder_counts.get(id) > Some(&0)` (or, while `folder_counts` have not landed yet, wait until counts land so empty folders never flash — matching `feed_home_video_counted_folders` / `feed-home-video-group-view` spec). Key `emby-feed-group:folder:{folder_id}`, title `folder.name`, trailing count `"{count} video(s)"` from `folder_counts`.
2. **Video rows (`GuiRowRole::Root`, `depth: 1`, `expandable: false`, `hover_actions: { actions: [Play, Enqueue], toggle: false }`)**:
   - Under `Incoming`: key `emby-feed-incoming:{item_id}`, subtitle = programme (root folder name, `None` for loose root videos), trailing = short `date_added` (`row_date(emby_date_added_secs(item))`, `GuiMetaKindFrame::Date`).
   - Under `Favourites`: key `emby-feed-favourites:{item_id}`, subtitle = programme (root folder name when known), trailing = short `date_added`.
   - Under `Folder(folder_id)`: key `emby-feed-folder:{folder_id}:{item_id}`, subtitle = runtime (`row_runtime(item)`, or `None` if zero — the folder band already names the channel, so showing runtime avoids a blank second line while keeping the row scannable), trailing = short `date_added`.
   - Every video row carries `art` (`row_thumb_frame`), `play` (`Some(GuiHomeRowStateFrame::from(&state))` so played and resume marks paint), and resolves press -> select (Hero shows full item details including `Added`), double-click -> play, hover `Play` / `Enqueue`, right-click -> `GuiLibraryMenuRow::Emby(item_id)`, multi-select -> `SetMarks`, and drag -> Queue / Playlists.
3. **Header**: Emby Service mark, library filter field (`"Filter videos"`), and Refresh button. `sort: None`, `layout: None`, `columns: Vec::new()`, `choices: Vec::new()`, `letters: None`.
4. **Ordering**: All three group kinds (`Incoming`, `Favourites`, `Folder`) sort newest-first by `emby_date_added_secs(item)` with `item.id` as tie-breaker, undated items last.
5. **Hero selection**: `GuiEmbyLibrarySelection::picked_row` stores the branch-scoped row key (like `shows_projection`'s `row` + item id resolution), or stores the item id and maps it to the open group's row key. Storing the branch-scoped row key (matching `GuiShowsSelection`) ensures that if the same video exists in both `Incoming` and its folder, selecting it highlights the exact row clicked and keeps the Hero stable while that row remains listed; Hero lookup extracts `item_id` from the branch-scoped key and resolves the `EmbyItem` across `feed_home_video.items` and `gui.favourites`.

### D3: `Incoming` rolling window (`7d` / `14d` / `30d`)

Introduce an enum `IncomingWindow`:
```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IncomingWindow {
    #[default]
    Days7,
    Days14,
    Days30,
}
```
- Window durations in seconds: `7 * 86_400`, `14 * 86_400`, `30 * 86_400`.
- Filtering rule (reusing `mbv_ui_model::feed_age::current_time_secs()` and `mbv_ui_model::home_latest::emby_date_added_secs(item)`, matching `shows_projection/items.rs::is_recent_episode`):
  - Include `item` in `Incoming` iff `emby_date_added_secs(item).is_some_and(|added| now_secs.saturating_sub(added) <= window.secs())`.
  - Videos with no parseable `date_added` are excluded from `Incoming` (they still appear in their folder group and in `Favourites` if favourited).
  - Played state does not filter or reorder `Incoming`.
- State lives in `GuiClientState::emby_feed_windows: HashMap<usize, IncomingWindow>` (defaulting to `IncomingWindow::Days7` when absent; cleared on `reset_ui_state`).
- Changing the window updates `emby_feed_windows`, persists launch state immediately (matching open-category and pick persistence), and recomputes `Incoming` from the already-cached `FeedHomeVideoSelection::All` list with no extra network round-trip.

### D4: Destination-neutral inline switch on `Collection` band rows

To keep `crates/mbv-gui/src/window/` free of destination knowledge (ADR 0042 / `crates/mbv-gui/AGENTS.md`):
- **Bridge frame (`crates/mbv-gui/src/bridge/frame/list.rs`)**:
  - Add a neutral segmented-switch descriptor:
    ```rust
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct GuiRowSwitchFrame {
        pub label: String,
        pub options: Vec<GuiRowSwitchOptionFrame>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct GuiRowSwitchOptionFrame {
        pub key: GuiChoiceKey,
        pub label: String,
        pub active: bool,
    }
    ```
  - Add `pub switch: Option<GuiRowSwitchFrame>` to `GuiListRowFrame` (and carry it on `ListRow` in `src/window/components/list/row.rs`), `None` for every row except `Incoming`.
- **Bridge intent (`crates/mbv-gui/src/bridge/intent.rs`)**:
  - Add `GuiListAct::RowChoice(GuiRowKey, GuiChoiceKey)`.
  - Add explicit exhaustive arms for `GuiListAct::RowChoice` in `core_thread/intents.rs`, queue list resolver, workspace resolver, and every library destination resolver (no-op everywhere except the homevideos feed-tree resolver, which parses `7d` / `14d` / `30d` when the key is `emby-feed-group:incoming`).
- **Window paint (`crates/mbv-gui/src/window/components/list/library/tree/band.rs` & `pinned.rs`)**:
  - Refactor `band.rs` so the raised band container (`.row-hover-host`) places the clickable row `<button>` (chevron + title + count) and, when `row.switch` is `Some`, a sibling inline segmented control (`role="radiogroup"`, one `<button role="radio" aria-checked="...">` per option) side-by-side in one flex bar — never nesting `<button>` inside `<button>`.
  - Each option button handles `onpointerdown` (`stop_propagation()`) and `onclick` (`stop_propagation()`, calling `handlers.row_choice.call(option.key.clone())`).
  - `RowHandlers` carries `pub row_choice: Callback<GuiChoiceKey>` wired in both the main list (`host.rs`) and `PinnedRow` (`pinned.rs`) to send `GuiListAct::RowChoice(row.key, choice_key)`.
  - Because `band` is used by both the list and `PinnedRow`, the `7d / 14d / 30d` toggle paints identically and works identically both inline and while `Incoming` is pinned at the top of the viewport, without collapsing or scrolling the band.
  - **Fix pinned category press in `PinnedRow` (`pinned.rs`)**: Today `PinnedRow`'s press handler sends `GuiListAct::Toggle(pressed.clone(), false)` for every pinned row regardless of role, which closes an open `GuiRowRole::Collection` band instead of revealing it. Fix `PinnedRow` so that when `row.role == GuiRowRole::Collection`, its press runs `set_scroll_top` without sending `Toggle` — keeping the category open and scrolling back to its band row while non-category rows (`Root`, `Branch`) continue to close on press. This fixes the shared Music/Shows/homevideos pinned-category contract.

### D5: Lazy loading, open-group state, and refresh

- **Open group state**: Replace `gui.emby_feed_sets: HashMap<usize, GuiCollectionSelection>` with `gui.emby_feed_open_groups: HashMap<usize, Option<GuiEmbyFeedGroup>>`, where:
  ```rust
  #[derive(Clone, Debug, PartialEq, Eq)]
  pub enum GuiEmbyFeedGroup {
      Incoming,
      Favourites,
      Folder(String),
  }
  ```
- **When `OpenCollection(key)` arrives from the tree**:
  - Parse `key` into `Option<GuiEmbyFeedGroup>` (`emby-feed-group:incoming`, `emby-feed-group:favourites`, `emby-feed-group:folder:{id}`), store in `gui.emby_feed_open_groups`, and trigger an immediate launch-state save (matching Music and Shows).
  - Clear the opened group's target (`FeedHomeVideoSelection::All` for `Incoming`, `FeedHomeVideoSelection::Folder(id)` for `Folder(id)`) from `GuiEmbyFeedClaim::failed` before running the ensure step (mirroring `install_emby_feed_set` today), so reopening a group whose previous fetch failed retries cleanly instead of staying permanently empty until Refresh. Automatic repaints without a user open still respect `claim.failed` to prevent retry storms.
  - Run the ensure step for that library:
    - `Some(Incoming)` -> fetch `FeedHomeVideoSelection::All` if not cached and not terminally failed.
    - `Some(Favourites)` -> call `favourites::fetch_favourites` / `ensure_favourites` if not cached.
    - `Some(Folder(id))` -> fetch `FeedHomeVideoSelection::Folder(id)` if not cached and not terminally failed.
    - `None` -> fetch nothing beyond the root folder listing and `folder_counts` (which already load when the library opens so closed folder bands display their video counts).
- **Acceptance gate (`emby_feed_wants_target_in_set`)**: Update the result-acceptance predicate so an arriving `FeedHomeVideoSelectionLoaded` is accepted when it matches the open group's target (`Incoming` -> `All`, `Folder(id)` -> `Folder(id)`) or any queued refresh target.
- **Refresh (`GuiListHeaderAct::Refresh`)**:
  - Refetch only the open group's backing data in place (keeping painted rows visible while loading):
    - `Incoming` -> enqueue `FeedHomeVideoSelection::All` refresh and clear failed mark.
    - `Favourites` -> `favourites::refetch_favourites`.
    - `Folder(id)` -> enqueue `FeedHomeVideoSelection::Folder(id)` refresh and clear failed mark.
    - `None` (all closed) -> refresh root folder counts (`app.spawn_feed_home_video_folder_counts` / root refresh) without fetching any group's videos.
- **Filter interaction**: While the Library filter narrows the tree, `subtree_kept` reveals matching rows across already-loaded groups; closed unloaded groups stay unloaded (no background fetch storm on typing).

### D6: Launch-state persistence & backward-compatible migration

Extend `crates/mbv-config/src/gui_launch_state.rs` without bumping `GUI_LAUNCH_STATE_VERSION` (using `#[serde(default)]` as every prior addition — `sorts`, `layouts`, `picks`, `playlists_pick` — has done):
- **Open group**: Store in `GuiLaunchState::collections` under existing `GuiLaunchCollectionTarget::EmbyFeed` with `group_ids`:
  - `["incoming"]` for `Incoming`
  - `["favourites"]` for `Favourites`
  - `["folder:{folder_id}"]` for `Folder(folder_id)`
  - `[]` (or entry omitted) when all groups are closed.
- **Migration of pre-change launch files**:
  - When restoring an `EmbyFeed` entry from `collections`:
    - `["incoming"]` -> `Some(Incoming)`
    - `["favourites"]` -> `Some(Favourites)`
    - `["folder:{id}"]` -> `Some(Folder(id))` if `id` is still a known folder in the library's root listing, else `None`
    - Legacy single raw folder id `[raw_id]` (written by the old dropdown when one folder was checked) -> `Some(Folder(raw_id))` if `raw_id` is a known folder, else `None`
    - Empty `[]` (old `All`) or 2+ entries (old multi-folder check) -> `None` (all groups start closed, matching Music's migration in `gui-tree-navigation`).
- **Incoming window**: Add an optional field on `GuiLaunchState`:
  ```rust
  #[serde(default)]
  pub feed_incoming_windows: Vec<GuiLaunchIncomingWindow>,
  ```
  where `GuiLaunchIncomingWindow { destination: TabIdentity, days: u8 }` (or typed enum `GuiLaunchIncomingDays { Days7, Days14, Days30 }` with `#[serde(rename_all = "snake_case")]`, e.g. `"7d"`, `"14d"`, `"30d"`). Absent entries default to `7d`; unknown values fall back to `7d`.
- **Save timing**: Persist both open group and `Incoming` window immediately when changed (via `GuiLibraryCommand` / `tick_host` save trigger, matching `shows_open_sections` and `picks`) and at orderly exit, and retain entries for unpresented destinations in `retained_launch_collections` / retained incoming windows so early saves before Emby connects never drop saved state.
- **Reset UI State**: Clears `emby_feed_open_groups` and `emby_feed_windows`, returning the library to all-closed and `7d`.

### D7: Cleanup of removed feed-group dropdown machinery

- Remove `GuiEmbyFeedCollectionSite`, `GuiCollectionTarget::EmbyFeed`, and `GuiClientState::emby_feed_sets`.
- Remove `FEED_COLUMNS` and feed-group branches from `emby_projection/neutral.rs`, `list_sort.rs`, and `list_layout.rs` (feed-group libraries no longer accept sort or layout commands).
- Keep `GuiLaunchCollectionTarget::EmbyFeed` in `mbv-config` so existing launch files deserialize cleanly and open-group persistence reuses the same target tag.
- Update `item_actions.rs` and `home.rs` / navigation-to-item lookup so resolving an Emby item in a feed-view library probes `feed_home_video.items` (both `All` and cached `Folder` maps) and `gui.favourites` cleanly, and navigating to a homevideos item from Home/Search selects it without violating the tree's "programmatic selection never expands" rule (or opens its destination cleanly as Shows/Music do).

## Risks / Trade-offs

- **[Risk] Empty folder flash before `folder_counts` land** -> Mitigation: Only emit folder bands once `folder_counts` has a non-zero count for that folder (using the existing `feed_home_video_counted_folders` / `folder_counts` map). While root listing or counts are still loading, show the list's `Loading…` notice or the `Incoming` / `Favourites` bands until counts settle.
- **[Risk] Large `Incoming` library fetch (`FeedHomeVideoSelection::All`)** -> Mitigation: `FeedHomeVideoSelection::All` is already what the current All stream fetches, and is now only fetched lazily when `Incoming` is opened (never when the user only opens a specific folder or leaves groups closed). Switching between `7d` / `14d` / `30d` filters the cached `All` items locally in memory with zero extra Emby requests.
- **[Risk] Clock drift / future-dated `DateCreated` in `Incoming` window** -> Mitigation: Use `now_secs.saturating_sub(added) <= window.secs()` (identical to `shows_projection/items.rs::is_recent_episode`), so slightly future-skewed server timestamps saturate to `0` and stay included rather than underflowing.
- **[Risk] Click-through on the `Incoming` segmented toggle inside a band (inline or pinned)** -> Mitigation: Render the toggle as a sibling element to the band's `<button>` (not nested inside it), call `stop_propagation()` on `onpointerdown` and `onclick`, and add headless `DioxusDocument` tests verifying that pressing `14d` / `30d` emits `GuiListAct::RowChoice` without emitting `Toggle` or changing scroll.
- **[Risk] Exhaustive `GuiListAct::RowChoice` dispatch across all resolvers** -> Mitigation: Rust's exhaustiveness check enforces an explicit arm in every `GuiListAct` match (no wildcards per `AGENTS.md`).
