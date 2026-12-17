# Proposal

## Why

Summary categories (`Recent`, `Incoming`, `Upcoming`, `Favourites`) are currently scattered across different patterns in the GUI Client: collapsible tree bands in Shows, Movies Grouped, and Emby homevideos feed views (and planned for Podcasts), a header `All` / `Favourites` dropdown in plain Emby libraries, and absent altogether in Movies Flat mode. Consolidating them into one fixed, always-open, tabbed summary panel at the top of each eligible library gives every library a consistent, scannable entry point with a mouse-driven responsive carousel, a persistable 5-row scrollable list view, and a per-library Hide played filter.

## What Changes

- **New fixed Library Summary Panel (destination-neutral component)**: Add one always-open tabbed panel mounted at the top of the Library list column (directly below the list header and above the main scrolling list/tree) — separate from the list tree, styled consistently with existing rows and bands, with a fixed non-responsive height regardless of whether it displays Carousel or List mode.
- **Unified summary tabs across eligible libraries**:
  - **Emby Shows**: `Recent`, `Upcoming`, `Favourites` (omitted when empty; favourite series appear as flat selectable items that open the Series Hero).
  - **Emby Movies** (both `Grouped` and `Flat` modes): `Recent` (up to 20 newest dated movies), `Favourites` (omitted when empty).
  - **Emby Homevideos (feed-view)**: `Recent` (**renamed from `Incoming`**, keeping its `7d` / `14d` / `30d` rolling-window switch), `Favourites` (omitted when empty).
  - **Plain Emby libraries** (non-movie, non-feed-view, non-Shows, non-Grouped-Music): `Recent` (up to 20 newest dated items), `Favourites` (omitted when empty).
  - **Audiobookshelf Podcasts** (coordinating with in-progress `podcasts-grouped-tree-view`): `Recent` (renamed from `Incoming`, keeping its `7d` / `14d` / `30d` rolling-window switch).
  - **Unchanged**: Home, Music, Audiobooks, Feeds, Search, and Playlists paint no summary panel.
- **BREAKING (retire summary tree bands and plain Emby Favourites view dropdown)**:
  - Remove `Recent`, `Upcoming`, and `Favourites` bands (and their top spacer) from the Shows tree, `Recent` and `Favourites` bands (and their top spacer) from the Movies grouped tree, and `Incoming` and `Favourites` bands (and their top spacer) from the Emby homevideos feed-view tree (and supersede the `Incoming` band planned in `podcasts-grouped-tree-view`). Those trees now contain only their catalog/letter/folder/show groups.
  - Remove the `All` / `Favourites` header view dropdown and standalone Favourites list replacement from plain Emby libraries.
- **Carousel and List modes with fixed height**:
  - **Carousel mode (default)**: Shows at least 3 cards at a time and grows responsively in card count as panel width increases, with shape-sized card slots per media kind (portrait for Movies/Shows, square for Podcasts, landscape for Homevideos/Episodes). Mouse-driven navigation steps one card at a time via previous/next controls and mouse wheel, updating the selected item and Hero as you step; clicking a card selects it directly.
  - **List mode**: Displays 5 rows at a time inside the same fixed height, scrolling vertically for additional items, preserving existing row actions, played/resume marks, context menus, and drag-to-queue.
- **Panel toolbar & per-library persistence**:
  - Each summary panel carries a **Carousel / List** mode toggle (defaulting to Carousel) and a **Hide played** toggle (defaulting to off / show all; omitted on Shows `Upcoming` since premieres carry no played state), alongside any tab-specific control (`7d` / `14d` / `30d` window switch on Homevideos and Podcasts `Recent`).
  - Both Carousel/List mode and Hide played state persist per library in `GuiLaunchState` (in addition to the existing per-library rolling window) and reset to defaults on Reset UI State. The active summary tab starts on `Recent` at launch.
- **Independent filter & eager `Recent` load**:
  - The Library header's `/` filter narrows only the main list/tree below and leaves the summary panel untouched.
  - Because the summary panel is always open on `Recent`, opening a Homevideos or Podcasts destination automatically triggers the `Recent` load for its active rolling window (while Homevideos folder groups and Podcasts show groups remain lazily loaded on expand).

## Capabilities

### New Capabilities

- `gui-library-summary-panel`: Fixed, always-open tabbed summary panel at the top of eligible GUI Library destinations, including tab set and ordering, fixed height across Carousel and List modes, responsive >= 3-card mouse-driven single-card stepping carousel, 5-row scrollable list view, Hide played and mode toolbar toggles, rolling-window switching on `Recent`, item actions, and per-library launch-state persistence.

### Modified Capabilities

- `gui-client`: Remove `Recent`, `Upcoming`, and `Favourites` from the Shows tree; move Shows `Upcoming` display-only behavior to the summary panel; remove the plain Emby `All` / `Favourites` header view dropdown and standalone Favourites view replacement; show the Movies summary panel in both `Grouped` and `Flat` modes.
- `gui-tree-navigation`: Restrict Shows, Movies Grouped, and Emby homevideos feed-view trees to their catalog/letter/folder bands only; remove the inline row switch exception on pinned category rows; migrate legacy saved open-section entries for `incoming`/`recent`/`upcoming`/`favourites` to all-closed; update homevideos lazy-loading and refresh rules so `Recent` loads eagerly on library open and refetches on Refresh alongside favourites and the open folder.
- `emby-favourites`: Present every non-music Emby library's favourites in the `Favourites` tab of its summary panel (hidden when empty) instead of a standalone Favourites view or tree band, updating immediately on favourite toggles and Refresh.
- `gui-library-layouts`: Remove the retired standalone Favourites view from the set of flat lists offering the List layout switch.

## Impact

- **`crates/mbv-config`**: Extend `GuiLaunchState` with per-destination summary preferences (view mode: Carousel/List; Hide played: bool) and generalize `incoming_windows` (keeping `#[serde(alias = "feed_incoming_windows")]` for backward compatibility). No version bump required (`#[serde(default)]`).
- **`crates/mbv-gui` bridge & window (`src/bridge/`, `src/window/components/`)**: Add neutral `GuiSummaryFrame` (carried on `GuiLibrarySection`), `GuiSummaryIntent` / `GuiSummaryAct`, and a single destination-neutral `LibrarySummaryPanel` component mounted between the list header and list viewport in `LibraryListView` / `LibraryTreeView` (and retire the unused `GuiRowSwitchFrame` tree-band switch once moved to the summary toolbar).
- **`crates/mbv-gui` core (`src/gui_core/gui_library/`, `src/gui_core/gui_client_state/`, `src/gui_core/gui_settings/reset.rs`)**: Build destination summary projections for Shows, Movies, Homevideos, Plain Emby, and Podcasts; remove summary bands from Shows/Movies/Homevideos trees; retire `GuiLibraryView` (`All`/`Favourites` dropdown) and standalone `GuiFavouritesProjection` list replacement; update pick resolution, row-art `RowsInView` tracking, refresh, launch-state save/restore, and Reset UI State.
- **In-progress change coordination (`openspec/changes/podcasts-grouped-tree-view`)**: Podcasts' planned `Incoming` tree band is superseded by the `Recent` tab of `LibrarySummaryPanel`; the Podcasts tree retains only its subscribed show bands, while reusing the same `IncomingWindow` (`7d`/`14d`/`30d`) and bounded fan-out machinery.
- **Dependencies**: No new crates or dependency upgrades.
