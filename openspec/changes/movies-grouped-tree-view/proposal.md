# Proposal

## Why

An Emby Movies library in the GUI Client currently opens as one long flat list with a view dropdown to reach Favourites and no dedicated Recent section. Migrating Movies libraries to the same grouped accordion tree view used by TV Shows puts Recent (latest 6 movies), Favourites, and three-letter alphabetical groups (`A-C` through `Y-Z` and `#`) directly in one scannable list by default, while a toolbar toggle lets the user switch to the full flat list with its letter rail, List layout switch, and sort controls whenever they want to browse the whole catalog at once.

## What Changes

- **BREAKING (GUI default navigation for Emby Movies libraries)**: Emby Movies libraries (`collection_type == "movies"`, single and aggregate) now open in **Grouped** mode (`GuiListShape::Tree`) by default, and remove the `All / Favourites` view dropdown from both Grouped and Flat modes (since `Favourites` is a top-level band in Grouped mode).
- **Toolbar Grouped / Flat view toggle**: Add a destination-neutral segmented toggle (`Grouped` / `Flat`) to the list header toolbar of Emby Movies libraries (right after the Refresh button).
  - **Grouped mode (default)**: Paints a `Tree` list with no letter rail, no sort control, and no List layout switch (`Compact / Large / Thumbnails`). An aggregate Movies destination keeps its member-library dropdown.
  - **Flat mode**: Paints the full flat movie catalog with the A–Z letter rail (when sorted by Title), the List layout switch (`Compact / Large / Thumbnails`), the sort control (`Title / Newest / Oldest`), and the `Year, Runtime, Genre` Fact columns — dropping only the `All / Favourites` view dropdown. An aggregate Movies destination keeps its member-library dropdown.
  - Switching between Grouped and Flat preserves the Hero selection (resolving between branch-scoped tree row keys and bare item IDs).
- **Grouped mode top-level category bands (matching TV Shows)**:
  - `Recent`: shows the **latest 6** movies by `date_added` (`DateCreated`), newest first (excluding undated movies), with trailing count `"{n} movie(s)"` when non-empty. Always present even when empty.
  - `Favourites`: shows the library's favourited movies (`is_favorite == true`), ordered alphabetically by Title, with trailing count `"{n} favourite(s)"` when non-empty. Always present even when empty, and updates immediately when a movie's favourite state changes.
  - `Spacer`: separates `Recent` and `Favourites` from the alphabetical groups (omitted when the library has no movies).
  - Three-letter groups (`A-C`, `D-F`, `G-I`, `J-L`, `M-O`, `P-R`, `S-U`, `V-X`, `Y-Z`, and `#` last): non-empty groups only, reusing TV Shows' exact three-letter bucketing over article-stripped `SortName`, with movies in alphabetical Title order and trailing count `"{n} movie(s)"`.
- **Unchanged movie rows (hard constraint)**: Movie rows inside Grouped mode keep the exact same movie row content and Fact columns (`Year`, `Runtime`, `Genre`), poster thumb, title, played/resume marks, hover actions (`Play`, `Enqueue`), right-click context menu, multi-select, drag-and-drop, and Movie Hero as flat Compact movie rows — nothing changes about the movie rows other than being grouped under category bands.
- **Accordion, pinning, and pure category bands**: All top-level Movies category rows (`Recent`, `Favourites`, `A-C`..`#`) behave as pure expand/collapse category bands matching TV Shows sections: at most one section open without a filter, starting all closed when unsaved, pinned-band reveal on press without closing, and no pick/Hero change/play/enqueue/shuffle/menu/drag on category bands.
- **Persistence**: Persist both the **Grouped / Flat mode** (default `Grouped`) and the **open Grouped section** (default all closed) per Movies library in `GuiLaunchState` whenever changed and at orderly exit, retaining unpresented destinations across early saves. `Reset UI State` clears both back to defaults (`Grouped`, all sections closed).

## Capabilities

### New Capabilities

<!-- None: GUI tree navigation, Movies header controls, layout placement, and Emby favourites live in the existing capabilities below. -->

### Modified Capabilities

- `gui-tree-navigation`: Add the Movies grouped tree structure (`Recent` with latest 6 movies, `Favourites`, spacer, and non-empty three-letter groups `A-C`..`Y-Z` and `#`), pure category band behavior, no letter rail in Grouped mode, open-section persistence, pinned category reveal without closing, and Fact-column rendering on tree item rows when a tree names Fact columns.
- `gui-client`: Add the `Grouped` / `Flat` toolbar toggle on Emby Movies libraries (default `Grouped`, persisted per Movies library in `GuiLaunchState`), remove the `All / Favourites` view dropdown from Movies libraries (keeping it on non-movie plain Emby libraries), update Movies sort/header/rail placement to reflect Grouped vs Flat mode, and preserve the Hero pick across mode switches.
- `gui-library-layouts`: Scope Movies List layouts (`Compact / Large / Thumbnails`) to Flat mode only (offering no List layout in Grouped mode), while preserving `Year, Runtime, Genre` Fact columns in both Flat and Grouped modes.
- `emby-favourites`: Move Movies libraries from the `All / Favourites` view dropdown to the Movies grouped tree's `Favourites` section (matching TV libraries), updating the section immediately on favourite changes.

## Impact

- **`crates/mbv-config`**: Extend `GuiLaunchState` (`gui_launch_state.rs`) with `movies_view_modes: Vec<GuiLaunchMoviesViewMode>` (`#[serde(default)]`, `Grouped` / `Flat`) and add `GuiLaunchCollectionTarget::Movies` to persist each Movies tree's open section (no launch-state version bump).
- **`crates/mbv-gui` bridge (`src/bridge/frame/list.rs`)**: Add a destination-neutral `GuiHeaderSwitchFrame` (`view_switch: Option<GuiHeaderSwitchFrame>`) on `GuiListHeaderFrame` whose options emit the existing `GuiListAct::Choose(id, key)` intent (requiring no new `GuiListAct` variant).
- **`crates/mbv-gui` window (`src/window/components/list/library/`)**:
  - Paint `header.view_switch` as a `BarSlot::Segment` right after the Refresh button in `header.rs`.
  - Support Fact columns on tree `Root` rows (`fact_columns.rs`, `tree.rs`, `tree/rows.rs`, `tree/paint.rs`, `tree/root.rs`) when `frame.header.columns` is non-empty, so Movies tree rows paint the exact same `Year / Runtime / Genre` columns as flat Compact movie rows without affecting any other tree.
  - Ensure `PinnedRow` (`tree/pinned.rs`) reveals pinned `GuiRowRole::Collection` bands without collapsing them (idempotent with `homevideos-grouped-tree-view`).
- **`crates/mbv-gui` core (`src/gui_core/gui_library/`)**:
  - Share the three-letter bucketing type (`GuiLetterGroup`) between Shows and Movies.
  - Add a dedicated Movies tree projection and resolver (e.g., `movies_projection/` with `keys.rs`, `neutral.rs`, `resolve.rs`) dispatched from `emby_projection` when a Movies library is in `Grouped` mode.
  - Keep the existing flat projection for Movies in `Flat` mode (with `view_switch` and without the `All / Favourites` view dropdown), and leave non-movie plain Emby libraries, TV Shows, Music, feed-group homevideos, Audiobooks, Podcasts, Feeds, Home, Search, and Playlists unchanged.
