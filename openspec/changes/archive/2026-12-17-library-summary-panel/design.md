# Design

## Context

See `proposal.md` for motivation and scope.

Today in `crates/mbv-gui/`:
- **Shows** (`shows_projection.rs`, `shows_projection/neutral/rows.rs`), **Movies Grouped** (`movies_projection.rs`), and **Emby homevideos feed-view** (`emby_projection/feed_tree.rs`) each emit their summary categories (`Recent`, `Incoming`, `Upcoming`, `Favourites`) as top-level `GuiRowRole::Collection` accordion bands at the top of a `GuiListShape::Tree` list, separated from catalog bands by a `GuiRowRole::Spacer`.
- **Plain Emby libraries** (`emby_projection.rs`, `library_view.rs`, `favourites.rs`) offer a header `All` / `Favourites` dropdown (`GuiLibraryView`) that replaces the entire list column with a separate `GuiFavouritesProjection` list, and have no `Recent` category.
- **Movies Flat mode** has neither `Recent` nor `Favourites`.
- **Audiobookshelf Podcasts** currently renders a flat list (`podcasts_projection.rs`), while the in-progress change `openspec/changes/podcasts-grouped-tree-view/` introduces a grouped tree with an `Incoming` (`7d`/`14d`/`30d`) band above subscribed show bands.
- **Window rendering** (`crates/mbv-gui/src/window/`): `LibraryPanel` (`components/library.rs`) renders one `GuiLibrarySection { list, hero, tabs, current_tab, home_active }`. `LibraryListView` (`list/library/view.rs`) and `LibraryTreeView` (`list/library/tree.rs`) each render `library_list_header` above their scroller; after this change the composite paints that band once, as `LibraryListHeader`, and both views paint their rows alone. Blitz has no `ResizeObserver` and relies on explicit `onresize` border-box measurements and Rust-driven virtualized/slotted layouts.
- **Row artwork fetching** (`gui_core/gui_library/rows_in_view.rs`): `GuiCore` tracks one `rows_in_view` vector per `GuiRowArtScope` and queues fetches for the single active scope. Mounting two simultaneously visible item surfaces (the summary panel and the main list below) requires keeping their in-view sets and image fetch sizes separate.

**Dependencies**: No new crates or dependency upgrades are introduced. All persistence, rendering, and image fetching reuse existing workspace crates (`mbv-config`, `mbv-client-core`, `mbv-ui-model`, `mbv-gui`, `dioxus-native`).

## Goals / Non-Goals

**Goals:**
- Provide one destination-neutral `LibrarySummaryPanel` component and neutral bridge frame (`GuiSummaryFrame`) so `crates/mbv-gui/src/window/` remains completely destination-neutral (per ADR 0042/0043 and `gui-client` "Every GUI shape has one component").
- Keep the summary panel structurally outside the main list/tree: fixed non-responsive height (`220 px` content area, exact match for `5 * 44 px` tree rows), always open, immune to the header `/` filter and main list scrolling.
- Deliver crisp, mouse-driven Carousel navigation (responsive `>= 3` cards, shape-sized per media kind, single-card stepping via `<` / `>` controls and mouse wheel that moves selection and updates the Hero) and a 5-row scrollable List view reusing existing row presentation, actions, marks, and drag-to-queue.
- Load summary-panel artwork independently of the main list at appropriate resolution (card resolution in Carousel mode, compact thumb resolution in List mode) without starving or overwriting the main list's `RowsInView`.
- Persist per-library summary preferences (`mode`, `hide_played`, and rolling `window`) in `GuiLaunchState` with backward-compatible deserialization and clean Reset UI State behavior.
- Coordinate cleanly with `podcasts-grouped-tree-view` so Podcasts gets the same `Recent` (`7d`/`14d`/`30d`) summary panel whether applied before or after the Podcasts tree change.

**Non-Goals:**
- Adding a summary panel to Home, Music, Audiobooks, Feeds, Search results, or Playlists.
- Making the summary panel collapsible or resizable in height.
- Adding keyboard navigation or shortcut bindings dedicated to switching summary tabs or stepping carousel cards (navigation is mouse-driven; pointer-target `Enter` and `a` chords over a hovered playable row/card work through `data-pointer-list` / `data-pointer-row` markers and the one route in `window/components/list/library/keys.rs`, which reads the marked list's `ListCaps`).
- Allowing expandable tree children (seasons/episodes) inside Shows `Favourites` in the summary panel (favourite series are flat items that select into the Series Hero).
- Re-introducing a standalone Favourites view or header `All` / `Favourites` dropdown.

## Decisions

### D1: Neutral Frame and Intent Boundary (`GuiSummaryFrame` + `GuiSummaryIntent`)

Extend `GuiLibrarySection` (`crates/mbv-gui/src/bridge/frame/library.rs`) with:
```rust
pub summary: Option<GuiSummaryFrame>,
```
Define `GuiSummaryFrame` in a new module `crates/mbv-gui/src/bridge/frame/summary.rs`:
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSummaryFrame {
    /// Stable list id for the summary surface (e.g. `summary:shows:{lib_idx}`),
    /// distinct from the main list's `GuiListId` so `ListStates` scroll/width
    /// and drag-source specs never collide.
    pub id: GuiListId,
    /// Tabs in paint order; exactly one has `active == true`.
    pub tabs: Vec<GuiSummaryTabFrame>,
    /// Active presentation mode for this library.
    pub mode: GuiSummaryMode,
    /// `Some(bool)` when the active tab supports Hide played; `None` on Shows Upcoming.
    pub hide_played: Option<bool>,
    /// Optional tab-specific segmented switch (7d / 14d / 30d on Homevideos & Podcasts Recent).
    pub window_switch: Option<GuiRowSwitchFrame>,
    /// Card art shape used in Carousel mode.
    pub art_shape: GuiSummaryArtShape,
    /// Selected item key when the destination's current pick belongs to the active summary tab.
    pub selected: Option<GuiRowKey>,
    /// Items of the active tab in paint order (already filtered by `hide_played` on the core).
    pub rows: Arc<[GuiListRowFrame]>,
    /// Optional loading or empty notice while `rows` is empty.
    pub notice: Option<GuiListNoticeFrame>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GuiSummaryMode {
    #[default]
    Carousel,
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuiSummaryArtShape {
    Portrait,
    Square,
    Landscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuiSummaryTab {
    Recent,
    Upcoming,
    Favourites,
}
```
- **Intents**:
  - Add `GuiSummaryIntent` / `GuiSummaryAct` in `crates/mbv-gui/src/bridge/intent.rs` (routed on `CoreLink::summary` and `CoreRequest::Summary` in `core_thread.rs`):
    - `SelectTab(GuiSummaryTab)`
    - `SetMode(GuiSummaryMode)`
    - `SetHidePlayed(bool)`
    - `SetWindow(GuiChoiceKey)`
  - Item interactions (`Press`, `Activate`, `Menu`, `RowAction`, `Drop`, `RowsInView`) reuse `GuiListIntent` with `summary.id`:
    - In `core_thread/intents.rs` (`resolve_list`), accept `intent.list == painted.library?.summary.as_ref()?.id` alongside `painted.library?.list.id`.
    - Intercept `GuiListAct::RowsInView` when `intent.list` is `summary.id` and emit `GuiLibraryCommand::RowsInView { scope: GuiRowArtScope::Summary, .. }` directly (since `resolve_library_list` does not receive `intent.list`).
    - Route all other summary item acts (`Press`, `Activate`, `Menu`, `RowAction`, and `Drop` via `resolve_list_drop`) through `resolve_library_list`. Because every summary row carries a branch-scoped `GuiRowKey` (e.g. `shows-recent:{id}`, `shows-upcoming:{id}`, `shows-fav-series:{id}`, `shows-fav-ep:{id}`, `movies-recent:{id}`, `movies-fav:{id}`, `feed-recent:{id}`, `feed-fav:{id}`, `emby-recent:{id}`, `emby-fav:{id}`, `podcast-recent:{id}`), destination resolvers dispatch them directly and drag-to-queue (`Drop`) works with zero duplicate drag plumbing.
  - In `window/components/list/library/keys.rs` (`route_library_list_key`), add a `section.summary` branch (matching `section.summary.as_ref().map(|s| &s.id) == Some(id)`) that maps bare `Enter` -> `Activate` and `a` -> `RowAction(Enqueue)` on `pointer.row` (leaving movement/`/`/arrow keys unhandled), and emit `data-pointer-list` / `data-pointer-row` markers on `LibrarySummaryPanel` items.
- **Why**: Keeping summary chrome on `GuiSummaryIntent` avoids polluting `GuiListAct` (which serves Queue, Workspace, Search, and Playlists too), while reusing `GuiListRowFrame` and `GuiListIntent` for item actions preserves Invariant 38 (one mechanics owner for row actions, context menus, and drag-to-queue).
- **Alternative considered**: Embedding the summary panel as a special pinned row inside `GuiListFrame`. Rejected because the summary panel is explicitly NOT part of the list tree, must not participate in tree expansion/filter/pinning, and has its own fixed-height viewport and horizontal carousel.

### D2: Placement in the Library Column

Mount `LibrarySummaryPanel` (`crates/mbv-gui/src/window/components/list/summary_panel.rs` + `summary_panel/`) inside the `data-library-region="list"` column directly between the list header and the main list scroller:
- `LibraryPanel` (`components/library.rs`) mounts the three itself, in this order, and no list view carries the panel:
  1. `LibraryListHeader` (`flex-none`) — the list level's band, its own component over the section handle, so it re-renders for the list state it reads while the composite re-renders for a new section alone
  2. `if let Some(summary) = summary_frame { LibrarySummaryPanel { section: summary, drag: true } }` (`flex-none`)
  3. the FLAT or TREE view, its rows and optional letter rail (`min-h-0 flex-1`)
- One `use_frames` hook in `components/library.rs` caches the list frame's and the panel's handles against the section's own handle, so an unrelated panel repaint re-renders neither.
- `LibraryListView` and `LibraryTreeView` take the frame and the drag flag alone: Search results and Playlists mount them without a panel.
- **Why**: The Library header (Service mark, `Grouped|Flat`, Filter, Refresh, member selector, Sort, List layout) stays anchored at the very top of the column; the fixed-height summary panel sits directly beneath it; the main list/tree fills the remaining height below and scrolls/filters independently. In Narrow arrangement, the `heroOverlay` (`absolute inset-0`) still covers the entire list column cleanly.

### D3: Fixed Height, Carousel Geometry, and Single-Card Stepping

- **Fixed height**:
  - **Header / tab bar**: `32 px` (`TREE_BAND_ROW_HEIGHT`, matching existing collection band styling: `--ef-bg1` raised band surface, mono uppercase tab labels with trailing counts, active tab highlight, right-aligned toolbar holding optional `7d|14d|30d` segmented switch, Hide played toggle button, and Carousel/List segmented toggle).
  - **Body box**: fixed **`220 px`** (`SUMMARY_BODY_HEIGHT_PX = 5.0 * TREE_ROOT_ROW_HEIGHT = 220.0`), non-responsive (`height: 220px; flex: none; overflow: hidden;`) on `--ef-bg0` recessed surface in both Carousel and List modes.
  - Total summary panel height is therefore constant (`252 px` plus a small bottom gap separating it from the main list below) regardless of mode, item count, or window width.
- **List mode (`GuiSummaryMode::List`)**:
  - Renders a vertical scroller (`height: 220px`, `overflow-y: auto`) over `summary.rows` using the existing tree-root `44 px` row geometry (`TREE_ROOT_ROW_HEIGHT`, `58 x 32` thumb, title, subtitle, trailing date/meta, played/resume mark, hover Play/Enqueue, right-click menu, and `DragSourceSpec` for drag-to-queue).
  - Exactly 5 rows are visible at once (`5 * 44 = 220 px`); > 5 items scroll vertically within this box via native/list scroll and report visible keys through `GuiListAct::RowsInView` on `summary.id`.
  - When `summary.selected` changes to a row in `summary.rows`, the list scrolls that row into view if outside the 5-row window.
- **Carousel mode (`GuiSummaryMode::Carousel`)**:
  - Uses explicit `onresize` border-box width measurement (deduped at `0.5 px`, no `ResizeObserver`) on the carousel track container.
  - Reserves fixed left/right chevron button gutters (`28 px` each) beside the card track; computes responsive card count `visible_cols >= 3`:
    - Target slot width by `GuiSummaryArtShape` inside the `204 px` card height (`148 px` art box + `56 px` two-line title/subtitle + play-mark band, with `8 px` vertical padding and `10 px` card gap):
      - `Portrait` (Movies, Shows): target `112 px` wide (`2:3` feel — e.g. `100x148` art box, fitting 3 cards narrow, 4–7+ cards wide)
      - `Square` (Podcasts): target `156 px` wide (`1:1` feel — `148x148` art box, fitting 3 cards narrow, 4–5+ cards wide)
      - `Landscape` (Homevideos, Plain Emby): target `210 px` wide (`16:9` feel — cover-filled landscape art, fitting 3 cards narrow, 4+ cards wide)
    - Formula: `cols = floor((track_width + gap) / (target_width + gap)).max(3)` and `card_width = ((track_width - (cols - 1) * gap) / cols).max(0.0)`.
    - Because `cols >= 3` is enforced as a floor, even at narrow Library widths at least 3 cards fit cleanly inside the fixed `220 px` height without clipping or wrapping, and as the panel widens `cols` grows responsively.
    - When `rows.len() < cols`, render `rows.len()` cards left-aligned at `card_width` (no stretching a single card across the whole panel).
  - **Window-local carousel offset & mouse-driven single-card stepping**:
    - Window state holds `offset: usize` per `(GuiListId, GuiSummaryTab)` (resetting to `0` on tab change, Hide played toggle, or window switch, and clamped to `rows.len().saturating_sub(cols)`).
    - **Stepping forward (`>` button or wheel down/right)** / **stepping backward (`<` button or wheel up/left)**:
      - Let `current_idx` be the index of `summary.selected` inside `summary.rows`.
      - **Playable tabs**:
        - If `current_idx` is `Some(i)`: `next_idx = (i + 1).min(len - 1)` for forward, `i.saturating_sub(1)` for backward.
        - If `current_idx` is `None` (e.g. Hero currently shows an item from the main list below): forward picks `(offset + 1).min(len - 1)` (or `0` when `offset == 0` and nothing is selected, wait — picking `offset` on first step or `offset + 1`? Picking `0` if `offset == 0` is clearest; if already scrolled, pick `offset` for backward and `(offset + 1).min(len - 1)` for forward).
        - Adjust `offset` minimally so `next_idx` is inside `[offset, offset + cols - 1]` (if `next_idx < offset`, `offset = next_idx`; if `next_idx >= offset + cols`, `offset = next_idx + 1 - cols`), AND emit `GuiListAct::Press(rows[next_idx].key)` so the core selects `next_idx` and updates the Hero!
      - **Display-only tab (Shows `Upcoming`)**:
        - Stepping shifts `offset` by `±1` clamped to `[0, len.saturating_sub(cols)]` and emits **no** `Press` act (preserving `Shows Upcoming rows are display-only`).
    - Direct click on any visible card emits `GuiListAct::Press(row.key)` (keeping `offset` unchanged since the clicked card is already visible).
    - Carousel cards reuse the shared hover Play/Enqueue buttons, double-click `Activate`, right-click `Menu`, `PlayMark`, and resume progress bar along the art bottom edge (no drag on carousel cards, matching Thumbnails tiles).
    - Reports the currently visible slice `rows[offset .. (offset + cols).min(len)]` (plus 2-card overscan on each side) via `GuiListAct::RowsInView` on `summary.id`.
    - Prev/Next buttons disable visually and ignore presses when stepping cannot move further (at start/end of the list).

### D4: Per-Destination Summary Projections & Tree Cleanup

1. **Emby Shows (`shows_projection.rs`, `shows_projection/neutral/`, `shows_projection/resolve.rs`)**:
   - **Summary tabs**:
     - `Recent` (always present): existing `projection.recent` episodes (last 7 days across active TV library / aggregate members, newest first).
     - `Upcoming` (always present): existing `projection.upcoming` premieres (soonest first, display-only, `hide_played: None`).
     - `Favourites` (omitted when `favourite_series.is_empty() && favourite_episodes.is_empty()`): flat list of `projection.favourite_series` (Title order, key `shows-fav-series:{id}`, flat selectable item with series art, season count subtitle, Play/Enqueue hover actions, context menu) followed by `projection.favourite_episodes` (key `shows-fav-ep:{id}`).
   - **Art shape**: `Portrait` on `Favourites` (mostly series posters) and `Landscape` on `Recent`/`Upcoming` — or `Portrait` uniformly for Shows since `GuiShowsRow` uses series Primary poster art (verified in `shows_projection.rs` / `artwork.rs`: `upcoming_row_source` and `shows` series rows use Primary portrait art, while episodes use Primary/Thumb). Let's derive `art_shape` per active tab cleanly on the core: `GuiSummaryArtShape::Portrait` for Movies and Shows `Favourites`/`Upcoming`, `Landscape` for Shows `Recent`, Homevideos, and Plain Emby, and `Square` for Podcasts! (Still fixed `220 px` height regardless of tab!)
   - **Tree cleanup**: Remove `Recent`, `Upcoming`, `Favourites`, and `shows-spacer:letters` from `shows_projection/neutral/rows.rs`. `GuiShowsSection` shrinks to `Group(GuiShowsLetterGroup)` only.
   - **Hide played**: Filters `Recent` episodes and `Favourites` items whose `MediaSemanticState` is `Played` (series whose `UserData.Played == true` or played episodes). Omitted on `Upcoming`.

2. **Emby Movies (`movies_projection.rs`, `movies_projection/neutral.rs`, `emby_projection/neutral.rs`)**:
   - **Summary tabs** (emitted in BOTH `Grouped` and `Flat` modes!):
     - `Recent` (always present): up to **20** newest dated movies from `movie_catalog` (bump `dated.truncate(6)` -> `dated.truncate(20)`), newest first, undated excluded.
     - `Favourites` (omitted when empty): favourited movies from `movie_catalog` in Title order.
   - **Art shape**: `GuiSummaryArtShape::Portrait`.
   - **Tree cleanup**: Remove `GuiMoviesSection::Recent`, `GuiMoviesSection::Favourites`, and `SPACER` from `movies_projection.rs`. `GuiMoviesSection` becomes `Group(GuiLetterGroup)` only.
   - **Flat mode**: `emby_projection/neutral.rs` attaches the same `movies_summary_frame` when `is_movies_library(app, lib_idx)`, so switching Grouped <-> Flat preserves the summary panel, active tab, and pick.

3. **Emby Homevideos feed-view (`emby_projection/feed_tree.rs`, `emby_feed.rs`)**:
   - **Summary tabs**:
     - `Recent` (always present, **renamed from `Incoming`**): all library videos (including loose root videos) whose `date_added` falls within the active `IncomingWindow` (`7d`/`14d`/`30d`), newest first; carries `window_switch: Some(window_switch(window))`.
     - `Favourites` (omitted when empty): library favourite videos newest-first by `date_added`.
   - **Art shape**: `GuiSummaryArtShape::Landscape`.
   - **Tree cleanup**: Remove `Incoming`, `Favourites`, and the top spacer from `feed_tree.rs`. `GuiEmbyFeedGroup` shrinks to `Folder(String)` only. Remove `GuiRowSwitchFrame` wiring from `band.rs` / `GuiListRowFrame::switch` once no tree band uses it.
   - **Eager `Recent` load & Refresh**: In `ensure.rs` and `refresh.rs`, opening a homevideos feed-view library automatically ensures `FeedHomeVideoTarget::AllVideos` (for `Recent`) alongside favourites and root folder listing/counts — without fetching closed root folders. Refresh refetches `AllVideos`, favourites, root folders, and the currently open folder (if any).

4. **Plain Emby libraries (`emby_projection.rs`, `emby_projection/neutral.rs`, `favourites.rs`)**:
   - **Summary tabs**:
     - `Recent` (always present): up to **20** newest dated items from the library's loaded root items (or checked-member union on an aggregate), newest first, undated excluded.
     - `Favourites` (omitted when empty): the library's favourites from `favourites.rs` (collections first in Title order, then media items in Title order — keeping `emby-favourites` ordering).
   - **Art shape**: `GuiSummaryArtShape::Landscape` (or `Portrait` if collection type is `movies`, which is already handled by Movies above).
   - **Retire `GuiLibraryView` (`All`/`Favourites` header dropdown)**: Remove `GuiLibraryView`, `library_views`, `VIEW_CHOICE_ID`, and the standalone `emby_favourites_projection` replacement path. Opening a plain Emby library eagerly fetches its favourites list (same as Homevideos and Shows) so the `Favourites` tab appears when non-empty and updates immediately on favourite toggles and Refresh.

5. **Audiobookshelf Podcasts (`podcasts_projection.rs`, `podcasts.rs`)**:
   - **Summary tabs**:
     - `Recent` (always present, labeled `"Recent"`): downloaded episodes across all subscribed shows whose `published_at` falls within the active `IncomingWindow` (`7d`/`14d`/`30d`, defaulting to `7d`), newest first, undated excluded; carries `window_switch: Some(window_switch(window))`.
   - **Art shape**: `GuiSummaryArtShape::Square`.
   - **Coordination with `podcasts-grouped-tree-view`**:
     - Works cleanly whether Podcasts' main list below is the current flat list OR the grouped show tree from `podcasts-grouped-tree-view`.
     - If `podcasts-grouped-tree-view` has not landed yet: the `Recent` tab reads directly from `AudiobookshelfBrowseState::detail_cache` (which is already populated by the existing show fan-out on Podcasts open) and adds per-library `IncomingWindow` state (`gui.podcast_windows` / shared `incoming_windows`).
     - When `podcasts-grouped-tree-view` lands (or is reconciled): the Podcasts tree emits only its subscribed show bands (no `Incoming` tree band, no top spacer), and opening a Podcasts library commits `PodcastDetailScope::AllShows` eagerly so the always-open `Recent` summary tab populates automatically (closed show bands below remain collapsed until opened, and opening a show band uses the already-cached episodes or retries failed shows).

6. **Shared Hide Played rule**:
   - Evaluated in one shared helper `is_played(row: &GuiListRowFrame) -> bool`: returns `true` when `row.play == Some(GuiHomeRowStateFrame::Played)`.
   - Applied on the core when building `GuiSummaryFrame::rows` whenever `hide_played == Some(true)` (never on `Upcoming`, where `hide_played` is `None`).
   - Tab `count` reflects the filtered item count shown in the tab when `hide_played` is active (or total count? Reflecting the displayed count keeps the tab badge consistent with the visible items in the panel).

### D5: Dual-Scope Row Artwork (`GuiRowArtScope::Summary`)

In `crates/mbv-gui/src/gui_core/gui_library/rows_in_view.rs`:
- Replace `GuiRowArtScope::Favourites` with `GuiRowArtScope::Summary`.
- When a `GuiListAct::RowsInView(keys)` arrives with `intent.list == summary.id`, store those keys under `GuiRowArtScope::Summary` (without touching the main destination's `GuiRowArtScope::{Shows, Emby, Podcasts}`).
- Update `queue_in_view_row_fetches(app, gui)` so when the active destination presents a summary panel, it collects `ImageFetchReq`s from **both** the main scope and `GuiRowArtScope::Summary` into one combined `Vec<ImageFetchReq>` before calling `app.fetch_row_images(requests)`.
- Define one shared helper `summary_row_layout(mode: GuiSummaryMode) -> Option<GuiListLayout>`:
  - Returns `Some(GuiListLayout::Thumbnails)` for `GuiSummaryMode::Carousel` (so carousel cards use the existing Thumbnails image-size tier).
  - Returns `None` for `GuiSummaryMode::List` (compact `58 x 32` row thumbs).
- `scope_layout(app, gui, GuiRowArtScope::Summary)` returns `summary_row_layout(mode)` for the active library's summary mode, AND every destination's summary-row builder passes the same `summary_row_layout(mode)` into `row_art(app, layout, source)` (instead of reusing Compact-built `GuiShowsRow::art` / `plain_row(app, None, ...)` / main-list layout art). Because `row_art` and `row_fetch_req` both key the image cache by `painted_row_size(layout)`, sharing this one helper guarantees Carousel reads and fetches always address the same cache key.
- `row_source` for `GuiRowArtScope::Summary` resolves the item's `GuiRowSource` from its branch-scoped key across Shows, Movies, Homevideos, Plain Emby, and Podcasts.

### D6: Core State and Persistence (`mbv-config` + `launch.rs` + `reset.rs`)

- **Core state (`GuiClientState`)**:
  - `summary_tabs: HashMap<TabIdentity, GuiSummaryTab>` — session-only active tab per library (defaults to `GuiSummaryTab::Recent`, not persisted; if `Favourites` becomes empty, falls back to `Recent`).
  - `summary_modes: HashMap<TabIdentity, GuiSummaryMode>` — persisted per library (defaults to `Carousel`).
  - `summary_hide_played: HashMap<TabIdentity, bool>` — persisted per library (defaults to `false`).
  - `incoming_windows: HashMap<TabIdentity, IncomingWindow>` — unified per-library rolling window for both Homevideos and Podcasts (replacing `emby_feed_windows`, defaulting to `Days7`).
  - Clear all four maps in `gui_settings/reset.rs` (`reset_ui_state`).
- **On-disk launch state (`crates/mbv-config/src/gui_launch_state.rs`)**:
  - Keep `GUI_LAUNCH_STATE_VERSION = 1` (backward-compatible additive fields with `#[serde(default)]`):
    ```rust
    #[serde(default, alias = "feed_incoming_windows")]
    pub incoming_windows: Vec<GuiLaunchIncomingWindow>,
    #[serde(default)]
    pub summary_prefs: Vec<GuiLaunchSummaryPrefs>,
    ```
    where:
    ```rust
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum GuiLaunchSummaryMode {
        #[default]
        Carousel,
        List,
    }

    #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    pub struct GuiLaunchSummaryPrefs {
        pub destination: TabIdentity,
        #[serde(default)]
        pub mode: GuiLaunchSummaryMode,
        #[serde(default)]
        pub hide_played: bool,
    }
    ```
  - Retain unpresented destinations' `summary_prefs` and `incoming_windows` in `GuiClientState` so early saves before a Service connects never drop saved state.
  - Trigger an immediate launch-state save when `SetMode`, `SetHidePlayed`, or `SetWindow` changes state (and at orderly exit).
  - **Legacy migration**:
    - Saved `GuiLaunchState::collections` entries naming moved summary bands (`"recent"`, `"upcoming"`, `"favourites"`, `"incoming"`) for Shows, Movies, or EmbyFeed do not match any remaining tree group and cleanly restore all tree groups closed.
    - Saved `GuiLaunchPickScope::Favourites` picks remain readable (mapped to the destination's primary pick if still present, or ignored cleanly when absent).

### D7: Pick Resolution Across Summary Panel and Main List

Each eligible destination continues holding **one** Hero pick (`selected`), shared between the summary panel and the main list below:
- Pressing an item in the summary panel stores its branch-scoped row key (e.g. `movies-recent:{id}`, `feed-recent:{id}`, `shows-fav-series:{id}`), highlights that item in the summary panel, and drives the destination's Hero.
- The destination's one pick reaches the window on the main list frame's `selected`, whether the pressed row is the list's or the panel's card, so no window file reads a second frame to find it. `GuiCore::destination_section` (`gui_core/gui_library/section.rs`) places it there once for every destination, from the panel's pick while the panel paints it and the list's own otherwise. `painted_pick` in `window/components/list/library/source.rs` fills the frame's key, and a key no row paints fills nothing, so a card's key marks the panel alone; the window's own `ListStates::selected` fills only a list the core picks no row of (the Search results and the Playlists screen), and the window needs no ghost-highlight gate.
- In `window/components/library.rs` (`hero_item`), the Hero's item is `neutral.list.selected.clone()` — that same one field — so per-item Hero overview expand state works for summary picks too.
- Pressing an item in the main list below stores that row's key, clears highlight in the summary panel (keeping branch-scoped keys in the summary panel guarantees only the clicked surface highlights while the Hero shows the item), and drives the Hero.
- Switching Movies `Grouped` <-> `Flat` keeps the Movie Hero pick intact.

## Risks / Trade-offs

- **[Risk] Eager `Recent` loading on Homevideos and Podcasts increases initial requests on library open** -> Mitigation: Homevideos `AllVideos` is a single Emby query; Podcasts uses the existing bounded fan-out (`MAX_PODCAST_DETAILS_IN_FLIGHT = 4`) and populates `Recent` progressively while individual folder/show bands below stay collapsed and unloaded (for Homevideos) or instantly cached (for Podcasts).
- **[Risk] Dual `RowsInView` surfaces (summary panel + main list) competing for image cache fetch slots** -> Mitigation: `GuiRowArtScope::Summary` is stored separately and merged with the main scope in a single `queue_in_view_row_fetches` pass so neither overwrites or cancels the other's pending fetches.
- **[Risk] Carousel cards becoming unreadable at very narrow Library widths** -> Mitigation: Enforce `cols >= 3` with `Truncate` titles/subtitles and fixed `220 px` height; at narrow widths (e.g. Narrow arrangement ~360 px minus 56 px nav chevrons = ~300 px), 3 cards are ~93 px wide each, still legible for cover art + truncated title, and expand smoothly as the panel widens.
- **[Risk] Interaction with in-progress `podcasts-grouped-tree-view`** -> Mitigation: Keep `GuiSummaryFrame` and `incoming_windows` (with `#[serde(alias = "feed_incoming_windows")]`) identical in shape so `library-summary-panel` works cleanly on current `main` (flat Podcasts) and requires only removing `podcasts-grouped-tree-view`'s `Incoming` tree band when both are combined.
- **[Risk] Removing `GuiLibraryView` (`All`/`Favourites`) breaks existing plain-Emby Favourites tests** -> Mitigation: Migrate plain-Emby favourites tests to verify the summary panel's `Favourites` tab (ordering, live updates, hide-when-empty, Hero heart sync).
