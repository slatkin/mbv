# Proposal

## Why

The GUI top bar's horizontal destination tab strip breaks down as users enable more Services and libraries (Emby libraries, Audiobookshelf libraries, Subsonic music folders, OPDS Books, Feeds, and upcoming Filesystem folders): in Narrow and Wide arrangements the top bar spans only the Library column, leaving too little room for labelled pill tabs (especially when inline Search expands), and the sliding chevron overflow window fails to snap back when widened and can leave previously hidden buttons unresponsive. Moving library navigation out of the top bar into a vertical Library sidebar and right-edge Navigation rail eliminates horizontal tab overflow completely and gives the GUI one coherent vertical navigation model across every window width.

## What Changes

- **Top bar simplified to non-library icons and global controls**: Remove the horizontal destination tab strip and its chevron overflow window from the Narrow and Wide top bar. The top bar retains non-library routes (`Home`, `Playlists` outside Mini) and trailing options (`Search`, `Snapcast`, `Settings`, `Pin`, and `Close` when pinned). The Mini top bar (`Home` plus current section title and trailing options) stays unchanged.
- **New 240 px right-edge Library sidebar in Wide (when no Hero shows)**: Repurpose the right-edge Hero area in Wide as a scrollable 240 px Library sidebar whenever no Hero pane is open (fresh destination with no pick, Home with no pick, or Wide Snapcast). Each presented destination appears with its resolved library icon and name in catalog order, with no pinning.
- **Conditional Service headings in the Library sidebar**: Group destinations under a non-selectable Service heading only when that Service has more than one presented destination. Services with a single presented destination (for example OPDS Books, Feeds, or a one-library Emby or Subsonic setup) render directly without a heading and with visual separation from any preceding headed group.
- **Collapse to the 52 px right-edge Navigation rail**:
  - **Wide with Hero open**: The Hero pane sits beside the list, and the 52 px Navigation rail sits directly to the right of the Hero pane (reusing the same `NavigationRail` icon, tooltip, right-click pin, and overflow-paging mechanics as Mini, listing presented library destinations only).
  - **Wide with Hero collapsed**: The collapsed Hero bar becomes the 52 px right-edge Navigation rail carrying the library icon buttons and the Hero expand control at its floor (matching the Queue panel's collapsed rail pattern), retiring the separate 33 px empty Hero-collapsed strip.
  - **Narrow (`480–879 px`)**: Always shows the 52 px right-edge Navigation rail beside the list (Hero remains a modal overlay).
  - **Non-library screens**: Playlists (Narrow and Wide), Ebook Reader (normal mode; hidden in focus mode), and Settings (outside Mini) keep the 52 px right-edge Navigation rail so users can jump straight to any library in one click. Snapcast shows the 240 px Library sidebar in Wide and the 52 px Navigation rail in Narrow.
  - **Mini (`< 480 px`) and pinned Queue view**: Unchanged — keep the existing left-edge 52 px Navigation rail listing Queue, presented libraries, and Playlists.
- **Hero width clamping updated for the right rail**: Reserve the 52 px right Navigation rail width when clamping the Wide Hero pane (`368..568 px`) and the Playlists tree column so the Library list never narrows below its 320 px floor.
- **Library icons and pinned Full view aligned**: Library icon overrides apply immediately to both the Navigation rail and the Library sidebar; in the pinned Full view, pressing the active destination in either the Library sidebar or the right Navigation rail closes the Full view.

## Capabilities

### New Capabilities

- `gui-library-sidebar`: The 240 px right-edge Library sidebar in Wide when no Hero is shown (and on Wide Snapcast) — listing every presented library destination with its icon and name in catalog order, grouping under non-selectable Service headings only when a Service has more than one presented destination, scrolling vertically with no pinning, and yielding to the 52 px Navigation rail whenever a Hero is shown or collapsed, in Narrow, or on other screens.

### Modified Capabilities

- `gui-client`: Remove the destination tab strip from the Narrow and Wide top bar; update Wide/Narrow panel arrangement for the right-edge Library sidebar and right Navigation rail; reserve the 52 px right rail when clamping Hero pane and Playlists tree widths; replace the empty collapsed Hero strip with the right Navigation rail carrying the Hero expand control at its floor.
- `gui-navigation-rail`: Extend `NavigationRail` beyond Mini and pinned Queue view so it also paints on the right edge in Narrow, Wide (when a Hero is open or collapsed, on Playlists, and in non-focus Ebook Reader), and Settings (outside Mini), listing presented libraries only and hosting the Hero expand control at its floor when a Wide Hero is collapsed.
- `gui-library-icons`: Replace top-bar tab-strip icon alignment with Library sidebar and Navigation rail icon alignment so default icons and user overrides apply consistently across both.
- `gui-pin-window`: Update the Full view's active-destination close behavior to trigger from the Library sidebar and the right Navigation rail instead of top-bar destination tabs.
- `gui-settings-screen`: Place the 52 px right-edge Navigation rail beside the Settings screen content outside Mini so users can navigate directly from Settings to any library destination.

## Impact

- **`crates/mbv-gui`**:
  - Core/bridge (`gui_core/gui_library/tabs.rs`, `bridge/frame/library.rs`): carry neutral Service-group metadata on `GuiLibraryTabFrame` so the window groups multi-library Services without naming destinations or matching `TabIdentity` variants.
  - Window components (`window/components/library_top_bar.rs`, `window/components/bar/tabs.rs`, `window/components/bar.rs`, `window/components/bar/paint.rs`, `window/components/control/tab.rs`): remove `BarTabs`, `BarTabsProps`, `BarSlot::Tabs`, `TabKind::Bar`, and top-bar tab overflow state; keep `BarSegment`.
  - Window components (`window/components/library_sidebar.rs` [new], `window/components/navigation_rail.rs`, `window/components/library.rs`, `window/components/hero_footer.rs`, `window/components/settings_screen.rs`, `window/app.rs`, `window/app/render.rs`, `window/app/views.rs`): add the 240 px Library sidebar, extend `NavigationRail` for right-edge library-only mode plus optional collapsed-Hero floor expand control, retire `HERO_RAIL_WIDTH_PX` (`33 px`), and wire right-edge navigation across Library, Playlists, Snapcast, Reader, and Settings.
  - Layout/sizing (`window/arrangement.rs`, `window/resize.rs`): add `LIBRARY_SIDEBAR_WIDTH_PX` (`240.0`) and `NAV_RAIL_WIDTH_PX` (`52.0`), remove `HERO_RAIL_WIDTH_PX`, and subtract the 52 px rail width in `clamp_hero_width`.
  - Styling (`assets/app.css` + regenerated `assets/app.generated.css`): remove `[data-bar-tabs]` and `[data-library-hero-collapsed]` rules; add Library sidebar and right-edge rail styles.
- **`crates/mbv-client-core`**: No changes (tab positions, `Tab`/`Shift+Tab`, and digit shortcuts `1`–`7` continue to resolve against the same presented destination order).
- **Dependencies**: None added or upgraded.
- **Docs**: Add *Library sidebar* and update *Navigation rail*, *Full view*, and *Hero pane* in `CONTEXT.md`; update `docs/architecture/gui-client.md` (and `crates/mbv-gui/AGENTS.md`) to reflect the retired top-bar tab strip and new sidebar/rail layout.
