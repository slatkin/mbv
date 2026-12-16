# Design

## Context

See `proposal.md` for motivation and scope.

Today, an Emby Movies library (`collection_type == "movies"`, single or aggregate) renders through `emby_projection` (`GuiDestinationKind::Library { lib_idx }`) as a flat `GuiListFrame` (`GuiListShape::Flat`) backed by `gui.emby_roots` (`GuiEmbyRootItems`), which fetches every `Movie` recursively via `fetch_all_pages` (`IncludeItemTypes=Movie`, `SortBy=SortName`, `SortOrder=Ascending`) with `UserData` (`IsFavorite`, `Played`, `PlaybackPositionTicks`), `DateCreated`, `ProductionYear`, `RunTimeTicks`, `Genres`, `Overview`, and `People`.

Meanwhile, TV Shows (`shows_projection`) and Music (`music`) already share the `GuiListShape::Tree` infrastructure in `crates/mbv-gui/src/window/components/list/library/tree/`:
- Top-level `GuiRowRole::Collection` category bands painted by `band.rs` (chevron, upper-cased title, trailing count).
- Depth-1 item rows painted by `root.rs` (`GuiRowRole::Root`, `depth: 1`, `expandable: false`).
- Accordion open/close semantics (at most one open sibling per level), 150 ms open/close animation, pinned headers (`pinned.rs`), `OpenCollection(Option<GuiRowKey>)` reporting, and `open_seed` restore.

Two existing window gaps must be addressed cleanly and destination-neutrally:
1. `GuiListHeaderFrame` has no generic segmented view-mode switch slot (`Grouped | Flat`) in `header.rs`.
2. `LibraryTreeView` (`tree.rs`, `tree/rows.rs`, `tree/paint.rs`, `tree/root.rs`) does not yet fit or paint `frame.header.columns` (`fact_columns`) on `GuiRowRole::Root` rows — whereas a hard requirement of this change is that movie rows keep their exact existing Fact columns (`Year`, `Runtime`, `Genre`), poster thumb, title, played/resume marks, and actions when grouped.
3. `PinnedRow` (`tree/pinned.rs`) currently sends `GuiListAct::Toggle(key, false)` on press for all rows, including `GuiRowRole::Collection` bands, instead of revealing pinned category rows without closing them (this fix is idempotent with `homevideos-grouped-tree-view` and leaves this change completely independent of it).

No new external crates or dependency upgrades are required.

## Goals / Non-Goals

**Goals:**
- Reuse `GuiListShape::Tree` and the shared `band.rs` / `root.rs` / `pinned.rs` / `write.rs` tree machinery so Movies in Grouped mode matches TV Shows' accordion, section bands, and pinned behavior.
- Share one three-letter bucketing owner (`GuiLetterGroup`: `A-C` through `Y-Z`, `#` last) between TV Shows and Movies (invariant 38).
- Keep `crates/mbv-gui/src/window/` completely destination-neutral by introducing a generic `GuiHeaderSwitchFrame` on `GuiListHeaderFrame` (emitting existing `GuiListAct::Choose`) and enabling Fact-column fitting/painting on `GuiRowRole::Root` rows whenever `frame.header.columns` is non-empty.
- Preserve every movie row fact (`art`, `title`, `Year / Runtime / Genre` Fact columns, `play` marks, hover `Play / Enqueue`, context menu, multi-select, drag-and-drop, and Movie Hero) unchanged in Grouped mode.
- Derive `Recent` (latest 6 dated movies) and `Favourites` (`item.is_favorite`) directly from the loaded movies in `gui.emby_roots` (single library or checked aggregate members), requiring zero extra network requests and updating `Favourites` immediately on heart/menu writes.
- Persist both Movies view mode (`Grouped` / `Flat`, default `Grouped`) and open Grouped section per Movies library in `GuiLaunchState` with backward-compatible deserialization.
- Keep non-movie plain Emby libraries (music videos, boxsets, non-feed home videos, mixed, non-grouped music), TV Shows, Music, feed-group homevideos, Audiobooks, Podcasts, Feeds, Home, Search, and Playlists unchanged.

**Non-Goals:**
- Changing `GuiDestinationKind` (Movies stays `GuiDestinationKind::Library { lib_idx }` and dispatches via `is_movies_library(app, lib_idx)` so tab routing, launch identity, and aggregate plumbing stay intact).
- Adding List layout (`Compact / Large / Thumbnails`) or Sort controls to Grouped mode (those live in Flat mode).
- Adding a separate Emby `/Items/Latest` or `/Items?Filters=IsFavorite` request for Movies when `gui.emby_roots` already holds the complete `Movie` catalog with `DateCreated` and `UserData.IsFavorite`.
- Adding a TUI view (the GUI Client is the sole Client).

## Decisions

### D1: Shared three-letter bucketing (`GuiLetterGroup`) and Movies classification

- **Classification helper**: Add `pub(in crate::gui_core::gui_library) fn is_movies_library(app: &App, lib_idx: usize) -> bool` checking `app.emby_library_collection_type(lib_idx) == Some("movies")`. This holds for both single Movies libraries and aggregate Movies destinations (because `aggregate.rs` only aggregates libraries of the same `collection_type`, so an aggregate's lead always has `collection_type == "movies"`).
- **Shared three-letter group type**: Promote `GuiShowsLetterGroup` from `shows_projection/keys.rs` into a shared helper (e.g., `letter_group.rs` in `gui_library/` defining `GuiLetterGroup` with `Ac..Yz, Other`, `of(char)`, `key()`, `from_key()`, `title()`, and `pub type GuiShowsLetterGroup = GuiLetterGroup;` in `shows_projection/keys.rs`).
- **Why**: Both TV Shows and Movies group into the exact same 10 buckets (`A-C`, `D-F`, `G-I`, `J-L`, `M-O`, `P-R`, `S-U`, `V-X`, `Y-Z`, `#`). Sharing one type guarantees they can never drift (invariant 38) while keeping existing Shows callers/tests compiling unchanged.

### D2: Movies view mode (`GuiMoviesViewMode`) and dedicated Movies tree module

- **View mode enum**:
  ```rust
  #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
  pub enum GuiMoviesViewMode {
      #[default]
      Grouped,
      Flat,
  }
  ```
- **Core state (`GuiClientState`)**:
  - `pub(crate) movies_view_modes: Vec<(TabIdentity, GuiMoviesViewMode)>` — keyed by stable `TabIdentity` using the exact same `stored_by_identity` / `install_by_identity` pattern as `list_sorts` and `list_layouts`! This means saved modes restore before catalogs land and survive offline/connecting Services automatically without needing a separate retained-list field.
  - `pub(crate) movies_open_sections: HashMap<usize, Option<GuiMoviesSection>>` — mirroring `shows_open_sections` (default absent = all sections closed).
  - Both are cleared in `gui_settings/reset.rs` (`reset_ui_state`).
- **Dedicated module**: Add `crates/mbv-gui/src/gui_core/gui_library/movies_projection.rs` + `movies_projection/{keys.rs, neutral.rs, resolve.rs}` alongside `shows_projection`.
  - **Dispatch boundary**:
    - `emby_projection::neutral::section`, `emby_projection::resolve::resolve`, and `emby_projection::resolve::resolve_hero` check `is_movies_library(&core.app, lib_idx) && movies_view_mode(&core.app, &core.gui, lib_idx) == GuiMoviesViewMode::Grouped` and delegate to `movies_projection`.
    - When a Movies library is in `Flat` mode, it runs the existing flat `emby_projection` path (`emby_plain_projection` or `emby_aggregate_projection`), with `view_switch: Some(movies_view_switch(Flat))` and without the `All / Favourites` view dropdown.
  - **List IDs**:
    - Grouped mode: `GuiListId::new(format!("emby:{lib_idx}:movies-tree"))` (`GuiListShape::Tree`).
    - Flat mode: keeps `GuiListId::new(format!("emby:{lib_idx}:all"))` (`GuiListShape::Flat`).
    - Separate list IDs keep each mode's window `ListState` (scroll position, tree open nodes, filter text) cleanly separated without state collision.
  - **Alternative considered**: Adding a new `GuiDestinationKind::Movies { lib_idx }` variant. Rejected because Movies still shares `gui.emby_roots`, `emby_aggregate`, `emby_libs`, `GuiLayoutList::Library`, `GuiSortTarget::Library`, and `GuiRowArtScope::Emby`; keeping `GuiDestinationKind::Library { lib_idx }` avoids sprawling churn across tab/destination/routing code while keeping the Movies tree module cleanly isolated.

### D3: Destination-neutral toolbar switch (`GuiHeaderSwitchFrame`)

To keep `crates/mbv-gui/src/window/` completely destination-neutral (ADR 0042 / `crates/mbv-gui/AGENTS.md`):
- **Bridge frame (`crates/mbv-gui/src/bridge/frame/list.rs`)**:
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq)]
  pub struct GuiHeaderSwitchFrame {
      pub id: GuiChoiceId,
      pub label: String,
      pub options: Vec<GuiHeaderSwitchOptionFrame>,
  }

  #[derive(Debug, Clone, PartialEq, Eq)]
  pub struct GuiHeaderSwitchOptionFrame {
      pub key: GuiChoiceKey,
      pub label: String,
      pub active: bool,
  }
  ```
  Add `pub view_switch: Option<GuiHeaderSwitchFrame>` to `GuiListHeaderFrame` (`None` on every destination except Emby Movies libraries).
- **Intent reuse**: Pressing an option in `header.rs` calls `send.call(GuiListAct::Choose(switch_id.clone(), option_key.clone()))`.
  - **Why**: Reuses the existing `GuiListAct::Choose(GuiChoiceId, GuiChoiceKey)` intent so zero other list resolvers need new enum arms.
  - In `movies_projection` and `emby_projection`, `VIEW_MODE_CHOICE_ID = "view-mode"` with keys `"grouped"` and `"flat"` resolves to a new `GuiLibraryCommand::MoviesSetViewMode { lib_idx, mode }` command (which installs the mode in `gui.movies_view_modes` by destination `TabIdentity`, triggers `save_launch_location_if_changed`, and re-queues in-view row art fetches via `app.drop_pending_row_fetches()` if needed).
- **Window paint (`crates/mbv-gui/src/window/components/list/library/header.rs`)**:
  - Update `paints_band` to include `header.view_switch.is_some()`.
  - In `trail_slots`, render `header.view_switch` as a `BarSlot::Segment` (`BarSegmentProps`, `data-library-view-switch=""`, each tab with `data-library-view-choice="{key}"`, `aria-label="{label}"`) right after the Refresh button and before `layout_control`, `choices` dropdowns, and `sort_control`.
- **Alternative considered**: Putting `Grouped | Flat` inside a dropdown menu (`choices`). Rejected because the user asked for a toolbar toggle (direct one-click switch on the toolbar, like the Sort and Layout segmented controls).

### D4: Movies Grouped Tree hierarchy, keys, and sections

Mirror `shows_projection/neutral/rows.rs` exactly:

1. **Movie catalog source**:
   - Single Movies library: items from `gui.emby_roots.get(&lib_idx)` (`Loaded`, `Loading`, `Failed`), already in Emby's `SortName` ascending order.
   - Aggregate Movies library (`is_member_aggregate(app, lib_idx)`): de-duplicated union of checked members' `gui.emby_roots`, sorted by `emby_aggregate::sort_union_by_name` (`gui_title_sort_key(effective_sort_str(item))`, tie-break `item.id`), with `loading` true if any checked member is `Loading` or absent, and `failed` true if all checked members failed (or no loaded items and a member failed — matching `emby_aggregate_projection`).
2. **Top-level section rows (`GuiRowRole::Collection`, `depth: 0`, `expandable: true`, `hover_actions: { actions: [], toggle: true }`)**:
   - `GuiMoviesSection`:
     ```rust
     #[derive(Clone, Copy, Debug, PartialEq, Eq)]
     pub enum GuiMoviesSection {
         Recent,
         Favourites,
         Group(GuiLetterGroup),
     }
     ```
     Keys: `movies-section:recent`, `movies-section:favourites`, `movies-section:group-a-c`..`movies-section:group-other`.
   - **`Recent`**: Always emitted first (`title: "Recent"`, trailing `"{n} movie(s)"` when `n > 0`). Contains up to the **latest 6** movies that have a parseable `date_added` (`emby_date_added_secs(item).is_some()`), sorted newest-first by `GuiListSort::Newest.compare_date(...)` then `item.id`, truncated to `6`.
   - **`Favourites`**: Always emitted second (`title: "Favourites"`, trailing `"{n} favourite(s)"` when `n > 0`). Contains all movies in the library's active catalog with `item.is_favorite == true`, in Title order (`SortName` / `sort_union_by_name`). Because `favourites::apply_favourite_change` flips `item.is_favorite` directly in `gui.emby_roots` when a heart or menu write lands, `Favourites` updates immediately with zero extra network requests, and aggregate Movies libraries automatically scope `Favourites` to checked members.
   - **`Spacer`**: Key `movies-spacer:letters`, `GuiRowRole::Spacer`, `depth: 0` — emitted only when at least one movie exists in the catalog.
   - **Three-letter groups**: Grouped by `GuiLetterGroup::of(sort_letter(effective_sort_str(item)))` in `BTreeMap` order (`A-C`, `D-F`, `G-I`, `J-L`, `M-O`, `P-R`, `S-U`, `V-X`, `Y-Z`, `#`). Empty groups are omitted. Each band shows `group.title()` and trailing `"{n} movie(s)"`. Movies inside each group retain their Title order.
3. **Movie rows (`GuiRowRole::Root`, `depth: 1`, `expandable: false`)**:
   - Branch-scoped row keys so a movie present in `Recent`, `Favourites`, and its letter group has unique tree keys:
     - Under `Recent`: `movies-recent:{item_id}`
     - Under `Favourites`: `movies-fav:{item_id}`
     - Under letter group: `movies-letter:{item_id}`
   - **Unchanged movie row content (hard constraint)**: Built via the exact same `emby_projection::rows::plain_row` and `PLAIN_COLUMNS = [Year, Runtime, Genre]` used by flat Compact movie rows:
     - `title`: `row.title`
     - `subtitle`: `None`
     - `columns`: `[Year, Runtime, Genre]` (aligned to `header.columns = PLAIN_COLUMNS.to_vec()`)
     - `art`: `Some(row_thumb_frame(...))` (Compact `RowSize::Compact`)
     - `play`: `Some(GuiHomeRowStateFrame::from(&row.state))` (played/resume marks)
     - `hover_actions`: `{ actions: [Play, Enqueue] (plus Shuffle for Collection kind), toggle: false }`
4. **Header**:
   - `heading`: Emby Service mark
   - `filter`: `"Filter movies"` (or `"Filter {checked member names}"` for an aggregate with checked members)
   - `refresh`: `GuiListRefreshFrame::Idle` (filled with `InFlight` by `section.rs` from `gui_destination_refreshing`)
   - `view_switch`: `Some(Grouped [active] | Flat)`
   - `choices`: member-library dropdown only when `is_member_aggregate(app, lib_idx)` (never an `All / Favourites` view dropdown)
   - `sort: None`, `layout: None`, `columns: PLAIN_COLUMNS.to_vec()`, `letters: None`.
   - `open_seed`: `gui.movies_open_sections.get(&lib_idx).copied().flatten().map(|s| GuiRowKey::new(s.row_id()))`.

### D5: Preserving Fact columns on tree `Root` rows (`LibraryTreeView`)

To honor the hard constraint *"Nothing needs to change with the movie rows other than being grouped"*:
- **Column fit (`crates/mbv-gui/src/window/components/list/library/fact_columns.rs`)**:
  - Add `pub(super) fn fit_tree_fact_columns(list_width: f32, columns: &[GuiFactColumn]) -> usize`:
    - Reserves `TREE_BANDED_INSET_PX + TREE_INSET_PX + TREE_THUMB_WIDTH_PX + TITLE_MINIMUM_PX + PLAY_MARK_SLOT_PX + 2.0 * ROW_GAP_PX` (30 + 14 + 58 + 200 + 12 + 24 = 338 px) before the first column, then fits `columns` in priority order (`Year`, `Runtime`, `Genre`) using `column_width(*column) + ROW_GAP_PX`.
    - Returns `0` immediately when `columns.is_empty()`.
- **Tree row build & memoization (`tree.rs`, `tree/rows.rs`, `tree/paint.rs`)**:
  - In `LibraryTreeView` (`tree.rs`), compute `let rows_width = row_width(states.scroll(&id).viewport_width);` and `let shown_columns = fit_tree_fact_columns(rows_width, &frame.header.columns);`.
  - Pass `shown_columns` into `use_tree_rows` and store `shown_columns: usize` in `tree/rows.rs::Deps` (NOT raw `f32` width).
    - **Why**: Every tree with `columns.is_empty()` (Music, Shows, Playlists, homevideos, podcasts) keeps `shown_columns == 0`, so viewport resizes trigger zero extra tree rebuilds for them; Movies Grouped mode rebuilds its painted rows only when a resize crosses a column visibility threshold.
  - In `tree/paint.rs`, when `shown_columns > 0` and `row.role == GuiRowRole::Root`, populate `painted.fact_columns` by zipping `&frame.header.columns[..shown_columns]` with `row.columns` (sharing the same `FactColumnCell` mapping as `library/rows.rs`).
- **Tree root painter (`tree/root.rs`)**:
  - Render `for cell in row.fact_columns.iter() { {cells::fact_cell(cell)} }` right between `{title}` and `{trail}` (matching `host.rs::flat`).
  - Keep `tree/root.rs`'s existing `TREE_ROOT_ROW_HEIGHT`, banded indent, `tree_row_thumb`, played/resume marks, and hover actions intact.
- **Pinned category reveal (`tree/pinned.rs`)**:
  - In `PinnedRow`, when `row.role == GuiRowRole::Collection`, pressing the pinned row calls `set_scroll_top` without sending `GuiListAct::Toggle(..., false)` (keeping the category open and scrolling back to its band row), while non-category rows (`Root`, `Branch`) keep closing on press. (Idempotent if `homevideos-grouped-tree-view` lands first.)

### D6: Selection, Hero, Row Art, Refresh, and Removal of Movies `All / Favourites` View Dropdown

- **Selection preservation across Grouped ↔ Flat**:
  - Add `movies_item_id(row_key: &str) -> Option<&str>` in `movies_projection/keys.rs` parsing `movies-recent:{id}`, `movies-fav:{id}`, and `movies-letter:{id}`.
  - `select_emby` extracts `let item_id = movies_item_id(row).unwrap_or(row);` for `emby_row_known` validation, and stores the exact `row` string in `gui.emby_libs[lib_idx].picked_row`.
  - In **Grouped projection**:
    - If stored `picked_row` is a branch-scoped key whose exact branch currently holds that movie, use it as `selected` and build the Movie Hero for `item_id`.
    - Otherwise, extract `item_id = movies_item_id(stored).unwrap_or(stored)`; if the library's loaded movies still hold `item_id`, resolve `selected` to `movies-letter:{item_id}` and build the Movie Hero for `item_id`. (This seamlessly handles switching from Flat -> Grouped, unfavouriting a movie while viewing it under Favourites, "Go to Library" / `reanchor_landed_item`, and pre-change saved bare-id launch picks!)
    - Build the Movie Hero with `layout: None` (default portrait poster policy, never a Flat `Thumbnails` layout override).
  - In **Flat projection**:
    - `emby_selected` resolves `movies_item_id(picked).unwrap_or(picked)` against flat `rows` (bare `item_id`) so switching from Grouped -> Flat preserves the highlighted row and Movie Hero!
- **Row art (`rows_in_view.rs`)**:
  - Movies Grouped resolver extracts bare `item_id` when emitting `GuiLibraryCommand::RowsInView { scope: GuiRowArtScope::Emby, ids }`, so `emby_list_row_source` resolves items unchanged.
  - `scope_layout` in `rows_in_view.rs` returns `None` (`RowSize::Compact`) when `active_library_index(app)` is a Movies library in `Grouped` mode, and `list_layout(...)` in `Flat` mode.
  - Switching Grouped ↔ Flat drops pending row fetches (`app.drop_pending_row_fetches()`) and re-queues in-view row fetches so Large/Tile ↔ Compact art swaps cleanly.
- **Removal of `All / Favourites` view dropdown on Movies**:
  - Update `GuiLibraryView` gating (e.g., `offers_library_view(app: &App, lib_idx: usize) -> bool`, returning `false` for Movies, Shows, and Grouped Music, and `true` for non-movie plain Emby libraries).
  - `emby_projection/neutral.rs::header_choices` omits `view_choice` when `is_movies_library(app, lib_idx)` is true.
  - `emby_projection::gui_emby_projection`, `select_emby`, `emby_item_member`, `shows::set_library_view`, and `refresh.rs` never enter the separate `GuiFavouritesProjection` view for a Movies library.
  - Non-movie plain Emby libraries keep `All / Favourites` completely unchanged.
- **Refresh**:
  - Pressing Refresh in Movies (Grouped or Flat) runs the existing `emby::refetch_emby_root_items` across `scope_members`, keeping painted rows visible while loading and refreshing `Recent`, `Favourites`, and all letter groups together when the reload lands.

### D7: Launch-State Persistence (`mbv-config` + `launch.rs`)

Extend `crates/mbv-config/src/gui_launch_state.rs` without bumping `GUI_LAUNCH_STATE_VERSION`:
- Add `GuiLaunchMoviesMode` (`#[serde(rename_all = "snake_case")]`: `Grouped`, `Flat`) and `GuiLaunchMoviesViewMode { pub destination: TabIdentity, pub mode: GuiLaunchMoviesMode }`.
- Add `#[serde(default)] pub movies_view_modes: Vec<GuiLaunchMoviesViewMode>` to `GuiLaunchState` (and initialize empty in `first_launch()`). Absent entries default to `Grouped`.
- Add `GuiLaunchCollectionTarget::Movies` to `GuiLaunchCollectionTarget` to store the open section key (`"recent"`, `"favourites"`, `"group-a-c"`..`"group-other"`) for each Movies library in `GuiLaunchState::collections`, mirroring `GuiLaunchCollectionTarget::Shows` exactly:
  - `gui_launch_movies_entries(&self)` emits one entry per presented Movies library with an open section (alongside `Libraries` aggregate entries when aggregated, just like `Shows`).
  - `restore_gui_launch_entry` handles `GuiLaunchCollectionTarget::Movies` before `gui_collection_target`, restoring `movies_open_sections` via `GuiMoviesSection::from_key` without clobbering a session choice.
  - `restore_gui_launch_movies_view_modes` runs in `open_gui_launch_destination` (alongside `restore_gui_launch_sorts` and `restore_gui_launch_layouts`) since `movies_view_modes` keys by `TabIdentity` and is catalog-independent!
  - `CoreThread::save_launch_location_if_changed()` already runs after intent processing and diffs `gui_launch_state()`, so both mode toggles and `OpenCollection` changes persist immediately and at orderly exit.

## Risks / Trade-offs

- **[Risk] Tree row rebuild overhead on window resize** -> Mitigation: Memoize `use_tree_rows` on `shown_columns: usize` (the output of `fit_tree_fact_columns`), not raw float width, so trees without Fact columns (`shown_columns == 0`) never rebuild on resize and Movies Grouped mode rebuilds only when a column crosses a width threshold.
- **[Risk] Stale or branch-scoped `picked_row` when switching between Grouped and Flat modes** -> Mitigation: Normalize picks through `movies_item_id(key).unwrap_or(key)` in Flat mode and fall back to `movies-letter:{item_id}` in Grouped mode when a bare id or a removed `Recent`/`Favourites` branch key is still present in the library, so the Hero stays stable across switches, unfavourites, and "Go to Library" landings.
- **[Risk] Aggregate Movies library member toggling while in Grouped mode** -> Mitigation: Derive `Recent`, `Favourites`, and letter groups from `emby_aggregate::checked_members` (the exact same checked-member union as Flat mode), so checking/unchecking a member library updates all Grouped sections consistently, and keep the `Libraries` dropdown visible in both Grouped and Flat headers.
- **[Risk] Pre-existing tests assuming Movies is flat with `All / Favourites` view dropdown** -> Mitigation: Update Movies tests to reflect the new default (`Grouped`), add coverage for `Flat` mode toggling and persistence, and use a non-movie plain Emby library (e.g., `musicvideos` or `mixed`) in tests specifically verifying the plain-library `All / Favourites` view dropdown contract.
- **[Risk] Independent landing relative to `homevideos-grouped-tree-view`** -> Mitigation: This design introduces no dependency on `homevideos-grouped-tree-view` (`GuiHeaderSwitchFrame` uses `GuiListAct::Choose`, and `PinnedRow`'s `GuiRowRole::Collection` check is idempotent regardless of merge order).
