# Proposal

## Why

An Emby `homevideos` library in feed-group mode (such as a YouTube library configured in `feed_view_libraries`) currently presents a flat list gated behind a header collection dropdown. Switching between the all-videos stream, Favourites, and individual channel folders requires opening a dropdown menu every time, and the All stream pulls every video across the library with no rolling recency window. Replacing that dropdown with a grouped tree view matching TV Shows puts Incoming, Favourites, and every channel folder directly in one scannable accordion list, with a quick 7 / 14 / 30 day window toggle right on the Incoming group row.

## What Changes

- **BREAKING (GUI navigation for feed-group `homevideos` libraries)**: Remove the collection dropdown, sort control, List layout switch, and Fact columns from an Emby `homevideos` library in feed-group mode (`feed_view_libraries`), replacing its flat list with a `Tree` list (`GuiListShape::Tree`) matching the TV Shows and Music tree hierarchy.
- **Top-level category bands**:
  - `Incoming`: covers the library-wide stream (all videos across the library, including loose root videos), ordered newest-first by `date_added` (`DateCreated`), filtered to a rolling day window.
  - `Favourites`: lists the library's favourited videos, ordered newest-first by `date_added`.
  - A `Spacer` row separates `Incoming` and `Favourites` from the folder groups (omitted when no folder groups exist).
  - One folder group band per non-empty root folder in the Service's folder order, showing its folder name and video count (from folder-level counts, without fetching folder videos ahead of open). Opening a folder group lazily fetches and displays that folder's videos, ordered newest-first by `date_added`.
- **Inline recency-window toggle on `Incoming`**: The `Incoming` group band carries a destination-neutral single-choice segmented toggle (`7d` / `14d` / `30d`, defaulting to `7d`). Pressing an option changes the rolling window and updates the `Incoming` rows and count without toggling or collapsing the `Incoming` band (both inline and while pinned).
- **Accordion, pinning, and pure category bands**: All top-level group rows (`Incoming`, `Favourites`, folder groups) behave as pure expand/collapse category bands (matching Music collections and TV Shows sections): at most one group open without a filter, pinned-band reveal on press, no letter rail, and no play/enqueue/shuffle/menu/drag on group bands. Video rows under each group retain selection (Hero with full `Added` date), play, enqueue, context menu, played/resume marks, multi-select, and drag-and-drop.
- **Persistence**: Persist both the open group and the `Incoming` window (`7d` / `14d` / `30d`) per library in `GuiLaunchState` whenever changed and at orderly exit, starting with all groups closed and `7d` selected when unsaved. An older launch file that saved a single checked feed-group folder migrates to that folder open; saved All or multiple checked folders start with all groups closed. Reset UI State clears both to defaults.

## Capabilities

### New Capabilities

<!-- None: GUI tree navigation, category bands, and launch persistence live in the existing capabilities below. -->

### Modified Capabilities

- `gui-tree-navigation`: Add the Emby `homevideos` feed-view tree structure (`Incoming`, `Favourites`, spacer, and folder category rows), the inline `7d` / `14d` / `30d` window toggle on `Incoming`, lazy loading on group open (with retry on reopen after failure), pinned category reveal without closing, and open-group + window persistence.
- `feed-home-video-group-view`: Update the Emby homevideos group-view contract from pill rows to top-level tree group bands — replacing `All` with windowed `Incoming` (7/14/30 days, excluding undated videos, no age-group headings), ordering folder group lists newest-first by date added, and updating lazy-load wording from pills to group bands.
- `gui-client`: Remove the collection dropdown, view dropdown, and header sort control from Emby feed-group libraries (leaving Podcasts and Feeds on the collection dropdown), and update launch-location persistence for feed-group libraries to store the open tree group and Incoming window.
- `gui-library-layouts`: Move Emby feed-group libraries from flat lists offering Compact/Large/Thumbnails and Fact columns to tree lists offering no List layout and no Fact columns (matching Music and Shows).

## Impact

- **`crates/mbv-config`**: Extend `GuiLaunchState` (`gui_launch_state.rs`) with an optional per-destination Incoming window setting (`7`, `14`, or `30` days, defaulting to `7` when absent) and reuse `GuiDestinationCollections` (target `EmbyFeed`) for the single open group id (plus backward-compatible migration of older saved folder sets).
- **`crates/mbv-gui` core (`src/gui_core/gui_library/`)**: Replace the flat feed-group projection, collection-dropdown site, and multi-folder checked set with a tree projection (`GuiListShape::Tree`), branch-scoped row keys (`incoming`, `favourites`, `folder:{id}`), lazy per-group ensure/refresh, and `Incoming` rolling-window filtering (`7d` / `14d` / `30d`).
- **`crates/mbv-gui` bridge (`src/bridge/`)**: Add a destination-neutral row segmented-switch data field on `GuiListRowFrame` and a corresponding `GuiListAct::RowChoice(GuiRowKey, GuiChoiceKey)` intent variant with exhaustive dispatch across all list resolvers.
- **`crates/mbv-gui` window (`src/window/components/list/library/tree/`)**: Paint the neutral inline segmented switch inside `band.rs` for any `Collection` row that carries one, stopping press propagation so pressing a window option neither toggles the band nor triggers pinned-band scroll.
- **Plain Emby libraries & other destinations**: Movies, non-feed-view libraries, TV Shows, Music, Podcasts, Audiobooks, and Feeds are unaffected.
