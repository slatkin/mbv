# Design

## Context

See `proposal.md` for the reason. The current state that shapes the approach:

- `crates/mbv-gui/src/window/components/library.rs` (`LibraryPanel`) paints the Wide Library as: list region (fixed width from `PanelWidthsStore`, default 368 px, minimum 320 px), the list divider (`DividerName::List`), then the Hero region (`flex-1`). In Narrow it paints the list alone, and the Hero mounts as an overlay with a `rgba` scrim. The panel provides `HeroPaneWidth` so that the Hero can bake its backdrop and lay out its cast grid.
- `crates/mbv-gui/src/window/arrangement.rs` holds the thresholds (Mini below 480 px, Wide from 880 px and 600 px height). `crates/mbv-gui/src/window/resize.rs` holds the list width clamp and `DraggedWidths { queue, list }`. `crates/mbv-config/src/gui_panel_widths.rs` persists `queue`, `list`, and `full_view`. The struct does not deny unknown fields.
- The Hero is one neutral `GuiHeroFrame` (`crates/mbv-gui/src/bridge/frame/hero.rs`): `header { title, title_link, pills }`, `detail { label, eyebrow, name, name_episode, pills, rows }`, `art`, `art_shape`, `overview`, `cast` (name, role, initials, photo), `actions`, `menu`, `favourite`, `body`. `HeroView` paints it through `hero/frame.rs`, `detail.rs`, `pills.rs`, `cast.rs`, `section.rs`, `art.rs`. The backdrop is baked on the core thread by `crates/mbv-gui/src/art/backdrop.rs` (`BackdropWorker`) from a tiny `ImageRendition::Backdrop` source (`crates/mbv-images/src/lib.rs`, `backdrop_cache_key`).
- A Library list is one `GuiListFrame`: `header` (heading, sort, choices, filter, refresh, expand/collapse all), `rows: Arc<[GuiListRowFrame]>`, `letters`, `selected`. A row carries `cells { number, title, subtitle, facts, trailing }`, `play`, `art`, `hover_actions`. Each destination's projection in `crates/mbv-gui/src/gui_core/gui_library/` fills the rows from a small row struct (`GuiEmbyRow`, `GuiEntryRow`, the Audiobooks row, `GuiHomeItemRow`, `GuiShowsRow`). These row structs do not carry genre, runtime, narrator, or description today, but the items the core holds do (the Emby browse `Fields` request carries `Genres`, `Overview`, `ProductionYear`, `RunTimeTicks`; `AudiobookshelfDownloadedEpisode` carries `description` and `duration_seconds`; Audiobookshelf books carry `narrator`, `genres`, `description`; a `FeedEntry` carries its duration in ticks).
- The list viewport (`components/list/viewport/`) windows rows by `RowHeights` per row role (flat row 56 px, letter heading 24 px, section heading 28 px). The scroller's `onresize` already measures its border box width (`viewport/shell.rs`).
- The list keys (`components/list/library/keys.rs`) scroll by "the row at the top edge" through LIST BASE's `scroll_step`. No Library list has a cursor.
- The list sort is core state per destination (`gui_core/gui_library/list_sort.rs`) and persists in `GuiLaunchState.sorts` (`crates/mbv-config/src/gui_launch_state.rs`, `#[serde(default)]`).
- Row images: `RowRendition { square, emby }` in `mbv-images`; the Emby row chain is `Thumb, Backdrop, Logo, Primary` (a landscape box).

## Goals / Non-Goals

**Goals:**

- One Library panel order (Hero pane, list, Queue) with no second panel component.
- The List layout, the Fact columns, and the Hero artwork rule decided in the core, so that image fetch sizes and the Hero art follow one state.
- The tile grid uses the existing list viewport, keys, hover, pointer target, and row menu. No second list component.

**Non-Goals:**

- No change to the Queue panel, the player, Mini, Narrow, the Narrow overlay's scrim, or the pinned views.
- No List layout for tree lists, Search, Hero list bands, or the Playlists screen.
- No Fact columns in tree lists.
- No drag from a tile. The in-progress change `gui-native-drag-and-drop` gives rows a drag; whichever change merges second makes sure a tile starts none.
- No new crate and no new dependency.

## Decisions

### D1. The Wide panel order: Hero pane, divider, list

`LibraryPanel` paints, in Wide: the Hero region (`data-library-region="hero"`, fixed width, `overflow-y: auto`, `flex-none`), the divider (renamed `DividerName::Hero`, on the Hero region's right edge), then the list region (`flex-1`, `min-w-0`). While `neutral.hero` is `None`, the Hero region and its divider are absent and the list region fills the Library column. Narrow and Mini paint as today.

*Alternative:* keep the list fixed and let the Hero flex. Rejected: the user's goal is that the list takes the remaining width.

### D2. The Hero pane width replaces the list width

`resize.rs` gets `HERO_PANE_DEFAULT_WIDTH_PX = 260.0`, `HERO_PANE_MIN_WIDTH_PX = 220.0`, and keeps `LIBRARY_LIST_MIN_WIDTH_PX = 320.0` as the list's minimum. `clamp_hero_width(width, library_column) = round(width).clamp(220, max(220, round(library_column) − 320))`. `DraggedWidths.list` becomes `DraggedWidths.hero`, `PanelWidths.list` becomes `PanelWidths.hero`, and `drag_list_width`/`reset_list_width` become `drag_hero_width`/`reset_hero_width`. `LIBRARY_LIST_DEFAULT_WIDTH_PX` and `HERO_MIN_WIDTH_PX` go. A drag of the Hero divider to the right makes the Hero wider (the same `DividerSide::Left` sense the list divider has today: the dragged column is at the left of the divider).

`GuiPanelWidths` drops the `list` field and adds `#[serde(default)] pub hero: Option<u32>`. Serde ignores the unknown `list` key of an older file, so an older file loads with `hero: None` (the 260 px default), and the next save writes no `list` key. The arrangement thresholds do not change: at the Wide threshold the list gets 880 − 260 = 620 px.

*Alternative:* load the saved list width as the Hero width. Rejected: it measured the other column (user decision 6).

### D3. The Hero frame becomes one stack

`GuiHeroFrame` replaces `header` and `detail` with:

- `title: String` — the picked item's own name (the old `detail.name` when present, else the old `header.title`).
- `title_link: bool` — true only when the item has a library place and no larger unit.
- `meta: Vec<GuiHeroMetaFrame>` — the meta line, in paint order. `GuiHeroMetaFrame { segments: Vec<GuiMetaSegmentFrame>, link: Option<String>, place: bool }`: `link` is an external URL (IMDb), `place` marks the larger unit's name as the Home library-place link. The larger unit's name is the first entry. The old header and detail pills follow in their old order.
- `rows: Vec<GuiHeroFactRowFrame>` — the old `detail.rows`.

`cast` becomes `Vec<String>` (names only, directors already excluded by `hero_facts.rs`). `art_shape` stays. The `body` (list band) does not change.

`HeroView` paints the stack in `hero/frame.rs` with the order of the `gui-client` requirement "The Hero paints one stacked column": `art.rs` (the existing max image width), the title, the meta line (a new `hero/meta.rs` that replaces `pills.rs`), `actions.rs` with `heart.rs`, the overview (D4), `fact_rows.rs`, `cast.rs` (a plain list), then the body. `detail.rs` and `pills.rs` go. `HeroPaneWidth` goes: nothing in the Hero reads the pane width after this change.

The Music album's selected collections leave the Hero (user-visible in the Library Status bar). The `GuiHeroAct::Title` act stays; the meta entry with `place: true` sends it, or the title when `title_link` is true.

*Alternative:* keep the frame and only change the painter. Rejected: the painter would have to re-derive the title rule from `header`/`detail`, which puts a domain rule in the window.

### D4. The overview cut is window state

The overview paints in a box with `max-height` equal to six times its line height and `overflow: hidden` while cut. A hidden copy is not used. The inner text block carries an `onresize` handler (the `natural_size.rs` pattern) that reports its full height; the control shows only when that height is larger than the cut height. The expanded fact is window state in `LibraryState`, keyed by the Hero's item key, so a new pick shows the cut overview. No `-webkit-line-clamp`, no transition: Blitz does not support line clamping, and no width or height animates.

### D5. The backdrop bake goes

The Hero paints no backdrop. `crates/mbv-gui/src/art/backdrop.rs` and `art/backdrop/worker.rs` with their tests, the `BackdropWorker` in `core_thread.rs`, the `backdrop/` path in `art.rs`, `gui_backdrop_source`, `ImageRendition::Backdrop`, and `backdrop_cache_key` go. The TUI-era `dim_backdrop_active` is a different thing and stays.

### D6. The core stops fetching cast photos

`hero_facts.rs` and `artwork.rs` stop requesting person images, and `GuiHeroCastMemberFrame` goes with its photo, role, and initials. The Emby `People` field stays in the browse request: the director row and the cast names read it.

### D7. The List layout is core state per destination

A new `gui_core/gui_library/list_layout.rs` holds `GuiListLayout { Compact, Large, Thumbnails }` (default `Compact`) in a map keyed by the destination's `TabIdentity`, beside the list sort store. It is core state, not window interaction state, because it decides the row image size (D10) and the Hero artwork (D11), and it persists in the launch location the core saves. The header frame gets `layout: Option<GuiListLayout>`: `Some` exactly on the lists that the `gui-library-layouts` requirement names, `None` on trees, Shows Upcoming, Search, Hero bodies, and Playlists. A press sends `GuiListAct::Layout(GuiListLayout)`; the core resolves it per destination (an exhaustive arm in each projection's `resolve`, no wildcard). `GuiLaunchState` gets `#[serde(default)] pub layouts: Vec<GuiLaunchListLayout { destination: TabIdentity, layout: GuiLaunchLayout }>`, saved and restored where `sorts` is.

The switch paints in `components/list/library/header.rs` as one segmented control of three icon buttons, directly after the refresh control. The icons are Lucide `list` (Compact list), `layout-list` (Large list), and `layout-grid` (Thumbnails), drawn as inline SVG in `window/icons.rs`. Each button carries an accessible name.

*Alternative:* window-owned layout in `ListStates`. Rejected: the core could not size the row images or pick the Hero art.

### D8. Fact columns are typed, aligned cells

`GuiListHeaderFrame` gets `columns: Vec<GuiFactColumn>` in priority order (`GuiFactColumn { Year, Date, Runtime, Duration, Genre, Narrator, Description, Trailing }`). `GuiListRowFrame` gets `columns: Vec<Option<GuiMetaSegmentFrame>>` aligned to the header's columns (`None` is an empty cell) and `description: Option<String>` (the Large layout's line). The window decides how many columns show with one pure function, `fit_fact_columns(list_width, columns, layout) -> usize`, from fixed widths per column kind: Year 48 px, Date 72 px, Runtime 64 px, Duration 72 px, Genre 140 px, Narrator 140 px, Trailing 88 px, Description at least 200 px (it takes the rest), a title minimum of 200 px, the thumb, the mark place, and the cell gaps. The Large layout skips `Description` (the row paints its description line). The measured width is the scroller's border box (`viewport/shell.rs`), written into the list's window state.

Per destination, in priority order (the `gui-library-layouts` requirement "Each destination names its Fact columns"):

| Destination | Columns |
| --- | --- |
| Plain Emby library (Movies and other plain libraries), its Favourites | Year, Runtime, Genre |
| Emby library in feed-group mode (YouTube) | Date, Runtime |
| Podcasts | Date, Duration (time left once started), Description |
| Audiobooks | Duration, Narrator, Genre |
| Feeds | Date, Duration |
| Shows New | Date |
| Home | Trailing (time left or date) |

The projections stop putting a column's fact in `subtitle` or `trailing`: the plain Emby subtitle (year, else runtime) goes, the date and duration trailing texts move into their columns. The Podcasts subtitle (the show name) stays under the title. The row structs (`GuiEmbyRow`, `GuiEntryRow`, the Audiobooks row, `GuiShowsRow`, `GuiHomeItemRow`) get the fields they need, read from the items the core already holds; no Service request changes. The played mark keeps its own place after the columns (`host/cells.rs`).

*Alternative:* let the window split `facts` into columns. Rejected: the window would have to know which fact is which.

### D9. The Thumbnails grid is a derived row model on the same viewport

`components/list/library/` gets a `grid.rs` that turns the frame's rows into display rows for the viewport: one `TileRow` per run of up to `cols` items, and the heading and spacer rows as they are. A heading or spacer always ends the current tile row (so a letter bucket or a Home section starts a new tile row). The viewport windows these display rows with heights from `grid_heights`: `cols = max(1, floor((width + 16) / (160 + 16)))` and `tile_width = (width − (cols − 1) × 16) / cols`. Each tile's art box takes its item's media shape, as `library-row-artwork` requires: `tile_width × 1.5` tall for a video item, `tile_width` square for an audio item. A tile row's height is its tallest art box — the video height while the row holds a video tile, else the square height — plus a 36 px title band and a 16 px gap, so a mixed row of video and audio tiles keeps one height and each audio tile's square box top-aligns in it, its title directly beneath its own box. All sizes are explicit pixels computed from the measured width, so nothing depends on CSS `aspect-ratio` or CSS grid in Blitz. A tile is a flex child with a fixed width; a tile row is a flex row.

The box shape never reads the loaded image's pixels: the row frame carries the item's media kind on every `GuiRowThumbFrame` state (`Image` and `Loading` included, not only the `Missing` and `NoSource` fallbacks of `row_thumb_frame`), so a Large row and a tile paint their media-shaped box before the image arrives and for a video item whose art is square-shaped.

Each tile paints through the row host (`host.rs`) with the same `GuiRowKey`, pointer marker, hover controls, press, double-click, right-press menu, played and unplayed mark, played look, and progress mark (along the bottom of the art). The row frame's `art` thumb paints in the tile's art box. A tile sets no drag handler.

The Up and Down keys need no new code: `scroll_step` steps by the display row at the top edge, which is a tile row. Left and Right over a Thumbnails list return the key unconsumed-and-ignored (no open or close act; flat rows in this layout do not toggle). The letter rail maps a letter to the display row that holds the item's index. A resize keeps the picked tile in view through the existing "A resize keeps the selected row in view" path, with the display row that holds the picked key.

A layout change scrolls to the display row that holds `frame.selected`, else to the top (window-side, in the list's state, on the frame's layout change).

The Large layout uses the same viewport with a root and leaf height of 112 px. Its thumb is 64 × 96 px for video and 96 × 96 px for audio. The description is one line under the title, cut by `Truncate`.

*Alternative:* a CSS grid of all items in one scroll box. Rejected: no windowing, so a long library would paint every tile.

### D10. Row images get a size class

`RowRendition` gets `size: RowSize { Compact, Large, Tile }`. Compact requests and keys stay as today. Large and Tile request the Emby `Primary` image (the poster or the cover) at twice the painted width (Large: 128 px wide for video, 192 px for audio; Tile: 400 px wide), and an Audiobookshelf cover at the same width. The cache key gets a `:L` or `:T` suffix. The core reads the destination's List layout when it builds the row requests for the rows in view, so a layout change requests the new size for the rows in view and the window paints the loading state until it arrives.

### D11. The Hero artwork follows the layout in the core

The Hero projection reads the destination's List layout. In Compact, Large, or a list with no layout: as today (poster for video, cover for audio). In Thumbnails: for a video item, a Hero request with the image chain `Backdrop, Primary` under its own cache key (consumer-isolated, as the `library-list-hero` requirement on cache keys asks), with `art_shape` landscape when the backdrop answers; for an audio item, `art: None`.

### D12. Workspace tables drop columns in a narrow Hero

The Workspace header and rows (`components/list/workspace/`) read the Hero pane's measured width through the same fit function pattern as D8: below the width that holds number, title, duration, and progress run, the progress run goes first and the duration next.

### D13. Names in CONTEXT.md

`List layout` and `Fact column` are new terms. `Hero pane` keeps its name and gets its new place. `Fact pill (GUI)` becomes `Hero meta line`. `Hero backdrop (GUI)` goes. The `gui-client` spec's `## Related` links update at archive.

### D14. User-directed Hero pane polish (2026-12-07)

A real-window look directed five appearance changes, all in the window code:

The Hero pane caps at 368 px: `resize.rs` adds `HERO_PANE_MAX_WIDTH_PX = 368.0` and `clamp_hero_width` clamps between 220 px and `min(368, library_column − 320)`, so a narrow Library column still clamps to the column and the list keeps its 320 px.

The Hero pins its header over a scrolling body: `hero/frame.rs` paints the art box and the title outside the body's scroll, so they never leave the pane's top, and the meta line through the body band scrolls under them. The art box fills the pane's inner width (the pane width less the column's padding) and caps at `ART_MAX_HEIGHT_PX = 320.0` px tall; taller art crops inside the rounded box, never stretched. The body keeps a minimum of 120 px of scroll room at every supported pane height (worst case 126 px under a three-line title at the shortest Wide pane, 560 px tall). The 120 px is a stated budget: an art-box or title change that eats the body below it is a defect, not a look.

The cast keeps D6's names-only content but paints in the old cast card's presentation: one bordered, rounded card, a padded row per name, the rows alternating the artboard's two opaque fills, one column.

An in-progress Workspace row in the Hero's list band paints the progress circle the queue rows paint, in its mark slot at the row's own fraction; the played and unplayed arms stay as they were.

The Shows episode band paints bare, as the Music track band does, without the "Episodes" label rule; the Audiobooks and Feeds bands keep their titled headers.

## Risks / Trade-offs

- [A 260 px Hero crowds the action row (Play, Shuffle, Enqueue, More actions, heart).] → The row wraps to a second line; the user resizes the Hero pane; values are the user's to tune after implementation (user direction 2026-12-07).
- [Blitz may clip `overflow: hidden` text by box but report the inner height late.] → The control shows from the inner block's own `onresize`, so a late report only delays the control by one frame.
- [Many projections change at once (every Hero and every flat row).] → Tasks go one destination at a time; the frame fields are added first with empty values, so each unit builds.
- [Removing the backdrop deletes a worker thread and its tests.] → It is dead after D3; deletion follows the no-dead-code rule.
- [The `gui-native-drag-and-drop` change edits the same row host.] → Whichever change merges second rebases; this change adds no drag handler to tiles.
- [The pre-existing MODIFIED requirements in `gui-client` are longer than 500 characters, so `openspec validate --strict` warns.] → The blocks stay whole, as the delta rules ask; the warnings existed before this change.

## Migration Plan

- `gui-panel-widths.toml`: an older file's `list` key is ignored and dropped at the next save; the Hero pane opens at 260 px.
- `gui-launch-state`: an older file has no `layouts`; every destination opens in Compact.
- Row image cache: Compact keys do not change; Large and Tile keys are new.
- The `backdrop/` cache entries become unused and age out with the cache.
- Rollback: revert the change; an older build ignores the `hero` and `layouts` keys (neither struct denies unknown fields).
