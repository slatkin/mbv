# Design

## Context

See [proposal.md](proposal.md) for motivation and scope.

Today in `crates/mbv-gui`:
- `LibraryTopBar` (`src/window/components/library_top_bar.rs`) mounts `BarSlot::Tabs` (`src/window/components/bar/tabs.rs`) in Narrow and Wide arrangements. Because two-column layouts scope the top bar to the Library column (`top_bar_in_library` in `src/window/app.rs`), the tab strip has as little as ~264–292 px at Narrow's 480 px threshold (shrinking further when `LibrarySearchControl` expands +228 px inline).
- Mini (`< 480 px`) and the pinned Queue view already use `NavigationRail` (`src/window/components/navigation_rail.rs`) with pure overflow arithmetic (`navigation_rail/overflow.rs`), custom library icons (`gui-library-icons`), hover tooltips, and persisted right-click pins (`GuiRailPin`).
- In Wide (`>= 880 px` Library column and `>= 600 px` height), `LibraryPanel` (`src/window/components/library.rs`) places the list on the left and the Hero pane (`368..568 px`) on the right. Collapsing the Hero pane via `HeroFooter` (`src/window/components/hero_footer.rs`) leaves an empty `33 px` strip (`HERO_RAIL_WIDTH_PX`).
- `GuiLibraryTabFrame` (`src/bridge/frame/library.rs`) carries `{ position, label, icon, identity }` and no Service grouping metadata; `crates/mbv-gui/AGENTS.md` forbids window modules from naming destinations or matching on destination identities.

## Goals / Non-Goals

**Goals:**
- Remove horizontal destination tab strips and chevron overflow state from the top bar completely.
- Provide a 240 px vertical `LibrarySidebar` on the right edge in Wide when no Hero is mounted (and on Wide Snapcast) with conditional Service headings and vertical scroll.
- Reuse the single `NavigationRail` component (`52 px`) on the right edge in Narrow, Wide with an open or collapsed Hero, Playlists, non-focus Ebook Reader, and non-Mini Settings.
- Merge the collapsed Wide Hero strip into the right-edge `NavigationRail` floor, mirroring the Queue panel's collapsed rail.
- Keep Mini and pinned Queue view's left-edge `NavigationRail` and top bar untouched.
- Preserve strict `mbv-gui` boundaries: no destination names in `window/`, no new dependencies, and no dead code left behind.

**Non-Goals:**
- Changing keyboard destination cycling (`Tab` / `Shift+Tab`) or digit shortcuts (`1`–`7`).
- Making the 240 px `LibrarySidebar` user-resizable or adding pinning to it.
- Changing Mini (`< 480 px`) or pinned Queue view's left-edge `NavigationRail` layout.
- Moving the Settings screen into a separate OS window (tracked independently in `gui-settings-window`).

## Decisions

### D1: Single `RightNavMode` decision owner at the window root

Own the choice between no right-edge nav, the 240 px `LibrarySidebar`, and the 52 px right-edge `NavigationRail` in one pure function `right_nav_mode(...) -> RightNavMode` in `src/window/app/views.rs`, mounted at the column/row level in `src/window/app.rs` and `src/window/app/render.rs`:

```rust
pub(crate) enum RightNavMode {
    None,
    Sidebar,
    Rail { hero_collapsed: bool },
}
```

Resolution rules:
- **Settings open (`settings_open`)**: `Rail { hero_collapsed: false }` when `settings_screen_arrangement != GuiArrangement::Mini`; `None` in Mini. Mounted at the right edge of the Settings row alongside `SettingsScreen`.
- **Mini arrangement or pinned Queue view**: `None` (the existing left-edge `NavigationRail` owns navigation).
- **Ebook Reader focus mode (`reader.focus()`)**: `None`.
- **Two-column mode (Narrow, Wide, or pinned Full view)**:
  - `SlotScreen::Playlists` or non-focus `SlotScreen::Reader` -> `Rail { hero_collapsed: false }`.
  - `SlotScreen::Snapcast` -> `Sidebar` in Wide, `Rail { hero_collapsed: false }` in Narrow.
  - Library / Home (`slot.is_none()`):
    - Narrow -> `Rail { hero_collapsed: false }`.
    - Wide with `!hero_presents` -> `Sidebar`.
    - Wide with `hero_presents && !hero_collapsed` -> `Rail { hero_collapsed: false }` (mounted beside `LibraryPanel`, which paints `[List][Divider][Hero]`).
    - Wide with `hero_presents && hero_collapsed` -> `Rail { hero_collapsed: true }` (mounted beside `LibraryPanel`, which paints `[List]` alone).

*Rationale:* Mounting right-edge navigation once in `app/render.rs` avoids duplicating `LibrarySidebar` or `NavigationRail` inside `LibraryPanel`, `PlaylistsScreen`, `SnapcastScreen`, `ReaderHost`, and `SettingsScreen`, and makes the entire layout state machine unit-testable in one `#[rstest]` table.

*Alternative considered:* Mounting the sidebar and right rail inside `LibraryPanel` alone. Rejected because Playlists, Snapcast, Reader, and Settings replace `LibraryPanel`, which would either strand users without library navigation on those screens or duplicate rail mounting across four components.

### D2: Neutral Service-group label on `GuiLibraryTab` / `GuiLibraryTabFrame`

Add `pub service: String` to `GuiLibraryTab` (`src/gui_core/gui_library/tabs.rs`) and `GuiLibraryTabFrame` (`src/bridge/frame/library.rs`), populated by an exhaustive match on `GuiDestinationKind`:
- `Music { dest }` -> `"Emby"` or `"Subsonic"` (from `dest.service`; future Services add their arm at compile time)
- `Shows` / `Library` -> `"Emby"`
- `Audiobooks` / `Podcasts` -> `"Audiobookshelf"`
- `Books` -> `"OPDS"`
- `Feeds` -> `"Feeds"`

In `src/window/components/library_sidebar.rs`, a pure grouping function `sidebar_groups(tabs: &[GuiLibraryTabFrame])` partitions contiguous runs sharing `tab.service` (matching `presented_destinations` catalog order):
- When a run has `len() > 1`, emit a `SidebarGroup::Headed { heading: service, tabs }` block (non-selectable Service heading + indented library rows).
- When a run has `len() == 1`, emit a `SidebarGroup::Single(tab)` row directly with no heading and no indent; if immediately preceded by a `Headed` group, render a subtle divider/gap so the single-library destination cannot read as a child of the preceding Service.

*Rationale:* Exhaustive match in `gui_core` guarantees every new Service (such as the in-progress `add-filesystem-service`) names its group at compile time, while `window/` stays completely destination-neutral and never matches on `ServiceKind` or `TabIdentity`.

*Alternative considered:* Inspecting `TabIdentity` variants inside `window/components/library_sidebar.rs`. Rejected because `crates/mbv-gui/AGENTS.md` forbids window modules from naming destinations or Services.

### D3: `LibrarySidebar` built on CONTROL BASE `Row` (`RowLook::LibraryNav`)

Create `src/window/components/library_sidebar.rs` (240 px wide via `LIBRARY_SIDEBAR_WIDTH_PX: f32 = 240.0` in `src/window/arrangement.rs`), painting:
- Container: `nav` with `aria-label="Libraries"`, `data-library-sidebar`, `data-pointer-zone="library"`, `overflow-y: auto`, `border-l` using `--canvas-border`, `background: var(--canvas-dim)`.
- Entries: CONTROL BASE's `Row` (`src/window/components/control/row.rs`) with a new `RowLook::LibraryNav` variant that enables `Truncate` at `TextStyle::sans(14.0, 400.0)`, leading `16 px` `ControlGlyph::Library(tab.icon)`, `indent: true` for rows inside headed Service groups, `state: RowState { current, cursor: false }`, `aria-current="page"` when active, and `onclick` calling `library_section::open_destination`.
- Service headings: non-selectable `div` (`data-library-sidebar-heading`), styled consistently with `SettingsSidebar`'s `SERVICES` heading (`uppercase`, muted ink, non-interactive).
- No pinning: right-click performs no pin toggle and `GuiRailPin` is not read.

*Rationale:* Reusing `control::row::Row` obeys Invariant 38 (*A repeated GUI shape has one mechanics owner*), automatically handles Blitz text truncation (`Truncate`), and keeps visual consistency with `SettingsSidebar`.

*Alternative considered:* Building bespoke buttons inside `library_sidebar.rs`. Rejected under Invariant 38.

### D4: Extend `NavigationRail` for right-edge library-only placement and collapsed Hero floor

Add a placement enum to `NavigationRailProps` (`src/window/components/navigation_rail.rs`):

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RailPlacement {
    #[default]
    Left,
    Right { hero_collapsed: bool },
}
```

- `RailPlacement::Left` preserves existing Mini / pinned Queue view behavior verbatim: sections are `[Queue, ...tabs..., Playlists]`, left edge styling, no floor band.
- `RailPlacement::Right { hero_collapsed }`:
  - Sections are `[...tabs...]` only (Queue and Playlists omitted). Before calling `overflow::window`, `NavigationRail` filters the resolved `rail_pins(&props.pins)` down to keys present in `sections` and passes that filtered pin slice to both `overflow::window(sections.len(), slots(height), filtered_pins.len())` and `overflow::rail_row(&sections, &filtered_pins, window, set)`. Passing the unfiltered `pins.len()` to `window()` would otherwise reduce `per_set` (`sections.saturating_sub(pins)`) and hide trailing libraries when saved `GuiRailPin::Queue` or `GuiRailPin::Playlists` entries exist. Persisted pins remain untouched.
  - Right-click pinning and overflow paging continue to work identically via `ToggleRailPin` and `LibraryState::advance_rail_set`.
  - When `hero_collapsed` is `true`, mount `HeroFooter { collapsed: true }` (or the Hero expand band carrying `data-hero-footer-collapse`) at the bottom floor of the 52 px rail (`40 px` height, aligned with `BarLook::HeroFooter` and the Queue rail's floor expand band).
  - Measure section-area height on the `flex-1 min-h-0` wrapper around the section buttons rather than the outer rail box when `hero_collapsed` is true (or subtract `HERO_FOOTER_HEIGHT_PX` / let the inner box's `onresize` report the exact height above the floor band), so `overflow::slots(height)` never overflows into the floor expand control.
- Remove `HERO_RAIL_WIDTH_PX` (`33.0`) from `src/window/arrangement.rs` and remove the collapsed Hero branch in `src/window/components/library.rs`. In Wide, `LibraryPanel` mounts the Hero pane + divider only when `wide && hero_presents && !hero_collapsed`.

*Rationale:* One `NavigationRail` component and one `overflow.rs` arithmetic owner serve both edges cleanly; measuring the inner section box guarantees the floor expand button and section slots never collide.

*Alternative considered:* Keeping a separate 33 px collapsed Hero strip beside the 52 px rail (85 px total). Rejected — wastes 33 px with an empty column and breaks the symmetry with the Queue panel's collapsed rail.

### D5: Retire top-bar destination tabs cleanly without dead code

- `src/window/components/library_top_bar.rs`: In non-Mini mode, set `title: None` and `spacer: true` on `Bar` (reusing `BarProps::spacer` which already pushes `trail` to the far edge), leaving `lead: vec![home, playlists]` and `trail: [Search (unless Settings), Snapcast, Settings, Pin, Close (if pinned)]`. In Mini mode, keep `lead: vec![home]`, `title: Some(BarSlot::Text(section_title(...)))`, and `trail`.
- `src/window/components/bar.rs`, `bar/paint.rs`, `bar/tabs.rs`: Remove `BarSlot::Tabs`, `BarTabs`, `BarTabsProps`, `TabWindow`, `CHEVRON_WIDTH`, `TAB_CHROME`, `TAB_LEAD_WIDTH`, `tab_width`, `tab_widths`, `tab_window`, `start_showing`, and `bar/tabs/tests.rs`. Keep `BarSegment`, `BarSegmentProps`, and `BarTab` (dropping unused `BarTab::lead`).
- `src/window/components/control/tab.rs`: Remove `TabKind::Bar`, `LEAD_GLYPH`, and `TabProps::lead` (or simplify `Tab` to segment-only if no other `TabKind` exists; check all callers). Keep `IconButtonLook::TabsChevron`, `ControlGlyph::ChevronStepLeft`, and `ControlGlyph::ChevronStepRight` because `list/summary_panel/carousel.rs` uses them.
- `crates/mbv-gui/assets/app.css`: Remove `[data-bar-tabs]`, `[data-control="tab"][data-control-kind="bar"]`, and `[data-library-hero-collapsed] [data-bar="hero-footer"]` rules; add `[data-library-sidebar]`, `[data-library-sidebar-heading]`, `[data-library-sidebar-divider]`, `[data-control="row"][data-control-kind="library-nav"]`, and right-rail border rules. Regenerate `assets/app.generated.css` via `make gui-css`.

*Rationale:* Satisfies the workspace anti-dead-code rule (no lint suppressions, delete unused code and its tests) while leaving `BarSegment` and carousel chevrons intact.

### D6: Reserve `NAV_RAIL_WIDTH_PX` (`52.0`) in width clamping

Add `pub const NAV_RAIL_WIDTH_PX: f32 = 52.0;` and `pub const LIBRARY_SIDEBAR_WIDTH_PX: f32 = 240.0;` to `src/window/arrangement.rs`.

Update `clamp_hero_width` in `src/window/resize.rs`:

```rust
let room = library_column.round() - NAV_RAIL_WIDTH_PX - LIBRARY_LIST_MIN_WIDTH_PX;
```

Check bounds:
- At Wide minimum (`library_column = 880 px`): `room = 880 - 52 - 320 = 508 px`, keeping the full `368..508 px` Hero drag range (default `368 px` leaves `460 px` for the list) and the full `220..368 px` Playlists tree range.
- No change to `GuiArrangement` thresholds (`Mini < 480`, `Narrow 480..879`, `Wide >= 880 && height >= 600`). At Narrow minimum (`480 px`), `480 - 52 = 428 px` remains for the list (`> 320 px` floor).
- `SnapcastScreen` (`src/window/app/render.rs`) receives the actual painted pane width `widths.library_column - right_nav_width` (`240.0` for `RightNavMode::Sidebar`, `52.0` for `RightNavMode::Rail { .. }`, `0.0` for `RightNavMode::None`) so `SnapcastView`'s volume `track_width` and `NARROW_HEADER_PX` (`560 px`) threshold reflect the space left beside the sidebar or rail. `LibraryPanel` and `PlaylistsScreen` keep full `widths.library_column` because `clamp_hero_width` already subtracts `NAV_RAIL_WIDTH_PX`.

*Rationale:* Ensures dragging the Hero or Playlists divider can never squeeze the list below its 320 px minimum and keeps Snapcast's header/slider layout honest now that right-edge navigation sits inside the Library column.

### D7: Settings screen right-edge rail & interaction with `gui-settings-window`

In `src/window/app.rs`, when `settings_open` is true and `settings_screen_arrangement != GuiArrangement::Mini`, render the right-edge `NavigationRail` (`RailPlacement::Right { hero_collapsed: false }`) beside `SettingsScreen` inside the panel row. Clicking any destination calls `library_section::open_destination`, which sends `GuiLibraryCommand::OpenDestination` — `GuiCore` already closes Settings and switches to that destination.

Note on `gui-settings-window`: when the separate-window Settings change lands later, Settings will open in its own window while the main window keeps its normal panels and right-edge navigation untouched; no conflict exists in either landing order.

### D8: Leaving the Ebook Reader on a destination press

`GuiCore::open_gui_library_position` closes Snapcast and Settings, not the Ebook Reader, and `use_reader_reset` watches only Settings, Playlists, and Snapcast. In `src/window/app.rs`'s `on_destination_opened`, when `HeaderPress::Destination(_)` arrives while `reader_slot.peek().shows()` is true — including a press on the currently active destination (for example `Books`) — request close through the reader's own close path by setting `reader_keys.write().request = Some(ReaderRequest::Close)`. That path runs `Reader`'s close effect (`src/window/components/reader.rs`), which reports `ProgressKind::Close` with the live reading position before calling `on_close` (`ReaderWindow::close()`); resetting `ReaderSlot` or calling `ReaderWindow::close()` directly would skip that progress report.

In `destination_pressed` (`src/window/app/views.rs`), pass whether the reader was open (`reader_open`) and treat a destination covered by the reader as not `already_active`, so pressing `Books` from the Ebook Reader in the pinned Full view closes the reader into `Books` rather than collapsing the Full view.

### D9: Dependencies

No new or upgraded crate dependencies. All UI work uses existing pinned `dioxus-native =0.8.0-alpha.4`, `blitz-* =0.3.0-beta.6`, and Tailwind standalone CLI v4.3.5 (`make gui-css`).

## Risks / Trade-offs

- **[Risk] `HeroFooter` collapse state persists across destinations if a user collapses the Hero on Movies and switches to Shows (which has no pick yet)** → In `right_nav_mode`, `hero_collapsed` only applies when `hero_presents` is true; on Shows (`!hero_presents`), Wide shows the 240 px `LibrarySidebar` automatically, and returning to Movies (where `hero_presents` is true) cleanly resumes the collapsed Hero + right rail with its expand button.
- **[Risk] Right-edge `NavigationRail` shares `LibraryUiState::rail_set_index` with the left-edge Mini rail** → Acceptable: `NavigationRail` clamps `rail_set_index` to `window.sets - 1` on every render (`overflow::rail_row`), and left/right rails never mount simultaneously.
- **[Risk] Existing headless tests assert `[data-library-tab]`, `[data-library-tabs]`, or `[data-library-hero-collapsed]`** → Update affected tests (`library_top_bar/tests.rs`, `library/tests.rs`, `navigation_rail/tests.rs`, `app/tests/rail.rs`, `resize.rs` tests) in the same change to assert the new contracts.
- **[Risk] Pressing a destination in the right-edge rail while on Settings leaves Settings open if `on_destination_opened` has side effects** → `destination_pressed` in `app/views.rs` ignores non-Mini, non-pinned presses (and in pinned Full view closes Full view as specified), while `GuiLibraryCommand::OpenDestination` closes Settings cleanly in `GuiCore`.
- **[Risk] Narrow Hero overlay covers the Library panel while the right-edge rail sits outside `LibraryPanel`** → In Narrow, the Hero modal overlay mounts inside `LibraryPanel` (covering the list, leaving the 52 px rail visible at the right edge — clicking a destination in the rail switches destination and `reset_for_destination` sets `hero_dismissed = true`, cleanly closing the overlay).

## Migration Plan

- No configuration file schema or state file format changes: existing `[library_icons]` overrides, `GuiRailPin` entries, and `gui-panel-widths.toml` load unchanged (saved `hero` widths automatically re-clamp through the updated `clamp_hero_width`).
- Regenerate `crates/mbv-gui/assets/app.generated.css` with `make gui-css` before finishing implementation.
- Update `CONTEXT.md` (add *Library sidebar*; update *Navigation rail*, *Full view*, *Hero pane*) and `docs/architecture/gui-client.md` alongside the implementation, and verify with `make docs-links`.
