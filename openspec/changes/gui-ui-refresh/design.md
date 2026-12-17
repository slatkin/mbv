## Context

See `proposal.md` for the why. The source design is the Claude Doc "mbv UI refresh — type, colour and carousel spec" (`HzWZF5cViFUcniVEji3X2a`) and its canvas (`32NYDqD48W1Ybr7f5wpnt5`): `project/Main.dc.html` (the TV library board at 1820 px), `project/CardStates.dc.html`, and `project/TypeColour.dc.html`. The values in this design come from those files.

The current state that shapes the approach:

- **Type.** `assets/app.css` and the Rust painters use sizes 8, 11, 12, 13, 14, 16 px and weights 400 to 700. About 59 files under `src/window/` set a size, a weight, or a `TextStyle`. `theme.rs` `HEADING_STYLE` makes titles mono 500 at 0.14em. Many caps runs (tree band, summary tabs, queue) are mono 12 px at 0.14em.
- **Faces.** The binary bundles IBM Plex Sans 400/500/600 and JetBrains Mono 400/500/600/700 (`@fontsource` 5.3.0). `src/window/net.rs` serves them, and `src/window/truncate.rs` measures with them.
- **Colour.** Four layers: `--mbv-*` (the theme frame), `--canvas-*` (the canvas hexes and the data-type hues of design D14 of `add-gui-settings-screen`), `--ef-*` (Everforest Dark Hard, `theme.rs` `EfToken`), and the per-level look tokens (`--list-*`, `--control-*`, `--dialog-*`, `--menu-entry-*`, `--bar-*`, `--settings-*`).
- **Blitz gaps** (`docs/architecture/gui-client.md` "Blitz gaps"). Blitz paints no `text-overflow` and no line clamp (`Truncate` and `TruncateLines` cut the text). An inset `box-shadow` averages the corner radii and needs an alpha colour for a soft edge. `aspect-ratio` and `linear-gradient` paint (`art_stage.rs`, `hero/art.rs`, the hover veil).
- **No-transparency rule.** The tree fills and the pinned band are opaque (`gui-tree-row-roles`, `tree-accordion-library-roots`, `tree-list-visual-hierarchy`). The design spec says "default to solid band if the no-transparency rule stands". The rule stands.
- **Summary panel.** `list/summary_panel/carousel.rs` paints a 204 px card (148 px art and a 56 px title band) in a 220 px body (`SUMMARY_BODY_HEIGHT_PX` = 5 × `TREE_ROOT_ROW_HEIGHT` 44). The previous and next controls sit in 28 px gutters beside the strip. The header band is 32 px.
- **Series Hero.** The `Seasons` look of WORKSPACE (`workspace/section_header.rs`, `episode_row.rs`, `heights.rs`) paints the season headers and episode rows as one run of virtual rows. The core builds the header's subtitle (the episode count) in `shows_projection/neutral/hero.rs` `season_heading_row`.

User decisions (2026-12-17) that this design applies:

1. Additive. The colour-by-data-type system and the Queue's progress colours stay. The new roles apply where the design spec names a colour and no data-type hue paints today.
2. The top-bar tabs show the Service icon in the library accent, in place of the colour dot.
3. The Library list header keeps its Service mark and shows no library name. It gets no library icon tile.
4. Accents go by library kind. Every other plain Emby library takes the Movies orange.
5. The summary panel body becomes one card's height, and List mode shows three rows.

## Goals / Non-Goals

**Goals:**

- One type scale and one token block for the whole window, so that a size or a face is named in one place.
- The canvas's Library board, card states, and season blocks, at 1820 px, with the user decisions above.

**Non-Goals:**

- No change to layout or column order, the tree's structure and behaviour, the child tray's structure, the accordion rules, or any key binding.
- No change to `mbv-theme` or to the TUI palette. The `--mbv-*` theme frame stays.
- No removal of the data-type hues, the played-art dim, a hover control, or the season overview.

## Decisions

### D1. One tokens module: `src/window/tokens.rs` and one `:root` block

A new module `crates/mbv-gui/src/window/tokens.rs` holds the type scale and the colour roles. `EfToken` and `ef_var` move there from `theme.rs`, and `theme.rs` re-exports them, so the callers do not change in this step. `theme.rs` keeps the theme-frame code (`role_property`, `role_var`, `canvas_var`).

The type scale is one enum, `TypeRole`. Each role gives a CSS declaration string (`TypeRole::css()`) and the `TextStyle` that `Truncate` measures with (`TypeRole::text_style()`), so the paint and the measure use one value.

| `TypeRole` | Family | Size / line (px) | Weight | Case and tracking | Used for |
|---|---|---|---|---|---|
| `Label` | Plex Mono | 11 / 16 | 500 | uppercase, 0.08em | shelf tabs, section labels (Now playing, Seasons), art badges, settings tags, key hints |
| `SmallNumber` | Plex Mono | 12 / 16 | 400 | none | durations, dates, counts, queue index, clocks, count pills (line 18 in a pill) |
| `SmallProse` | Plex Sans | 12 / 16 | 400 | none | episode title on a card, toggle segments, captions, field errors |
| `Synopsis` | Plex Sans | 12 / 18 | 400 | none | episode synopses, season overview |
| `Body` | Plex Sans | 14 / 20 | 400 | none | buttons, menus, filter input, dialogs, settings rows |
| `BodyMedium` | Plex Sans | 14 / 20 | 500 | none | nav tabs, tree rows, child rows, queue titles, secondary buttons |
| `BodyStrong` | Plex Sans | 14 / 20 | 600 | none | active nav tab, selected tree row, card title, Play button |
| `Paragraph` | Plex Sans | 14 / 22 | 400 | none | Hero description |
| `Heading` | Plex Sans | 16 / 24 | 600 | none | letter-group headers, season headers, now-playing title, settings card headings |
| `Title` | Plex Sans | 20 / 28 | 600 | none | Hero title, screen titles |

`assets/app.css` gets one `:root` block, "The type scale and colour roles (gui-ui-refresh D1)", before the `--canvas-*` block. It declares `--font-sans`, `--font-mono`, and for each role `--type-<role>-family`, `-size`, `-line`, `-weight`, `-tracking`, `-case`. Every per-level look token that names a size, a weight, or a family (`--control-font-size`, `--dialog-*-size`, `--menu-entry-*-size`, `--bar-font-*`, `--settings-*-size`, `--field-*-size`, `--list-heading-*`, `--list-rail-letter-*`, `--dropdown-font-*`) keeps its name and takes a `var(--type-…)` value. Thus the level tokens of `gui-component-architecture` D10 stay as the levels' slots, and the scale is the one source of their values.

Each 13 px value goes to 14 (`Body`) where it is a control or row text, and to 12 where it is a count or a caption. The 8 px menu trail mark is a glyph size, not text, and it stays as a part constant. Weight 700 goes away.

The contract test is `every_font_declaration_is_on_the_type_scale` in `src/window/tokens/tests.rs`. It reads `assets/app.css` and every `.rs` file under `src/window/` and fails on any `font-size` or `font-weight` literal, and on any `TextStyle::sans` or `TextStyle::mono` call, outside `tokens.rs` and the `:root` type block. It also fails on a size outside 11, 12, 14, 16, 20 px or a weight outside 400, 500, 600. This test owns the acceptance item "only the five sizes and three weights appear". It replaces no other test.

Alternative considered: one CSS-only scale with Rust constants copied beside it. Rejected: `Truncate` needs the numbers in Rust, and two copies drift.

### D2. The mono face is IBM Plex Mono 400 and 500

Add `ibm-plex-mono-latin-400-normal.woff2` and `ibm-plex-mono-latin-500-normal.woff2` from `@fontsource/ibm-plex-mono` **5.3.2** (the latest stable on 2026-12-17, OFL-1.1) to `crates/mbv-gui/assets/fonts/`, with `ibm-plex-mono-OFL-1.1.txt`. The files are the `files/` entries of that package version (`https://cdn.jsdelivr.net/npm/@fontsource/ibm-plex-mono@5.3.2/files/…`). Mono is used only for numbers and labels at 400 and 500, so the binary bundles no mono 600.

Remove the four `jetbrains-mono-*` faces and `jetbrains-mono-OFL-1.1.txt`. Change `net.rs` (the `include_bytes!` constants and the font route match), the `@font-face` rules in `app.css`, `--font-mono` (`'IBM Plex Mono', ui-monospace, monospace`), and the face list of the `parley` context in `truncate.rs`.

IBM Plex Sans stays at the bundled 5.3.0 files although 5.3.1 is the latest. Reason: this change does not touch those faces, and a re-download would change the glyph files with no benefit to this change.

### D3. Colour roles are added, and the data-type hues stay

The `--ef-*` block gets the roles that it does not have yet: `--ef-bg-blue: #384b55`, `--ef-blue: #7fbbb3`, `--ef-yellow: #dbbc7f`, `--ef-purple: #d699b6`. `EfToken` gets `BgBlue`, `Blue`, `Yellow`, and `Purple`. The existing `every_ef_token_names_a_stylesheet_property` test covers them.

Where each role paints (from the spec's table, user decision 1 applied):

| Role | Paints |
|---|---|
| `bg_dim` #1E2326 | Queue column, top bar, Hero pane, card band, child tray, filter input, segmented-control track |
| `bg0` #272E33 | Library column, season blocks |
| `bg1` #2E383C | hover fill, season headers, secondary buttons |
| `bg2` #374145 | borders, count pills, active toggle segment, card progress track |
| `bg_blue` #384B55 | selected tree row |
| `fg` #D3C6AA | primary text |
| `grey2` #9DA9A0 | secondary text, watched text, the dimmest text |
| `green` #A7C080 | Play buttons, now-playing, unplayed dot |
| `yellow` #DBBC7F | card in-progress bar |
| `aqua` #83C092 | links |

Rules:

- **A data-type hue wins.** A value that paints a `--canvas-type-*` hue today keeps it: a tree count, a time, a date, a Hero meta segment, an art badge. The spec's grey2 applies only to text that has no data-type hue today. The Hero meta line keeps its typed segments, so the season count is not repainted in the accent.
- **Text keeps 4.5:1.** No text paints `--ef-grey1` (#859289, 4.24:1 on bg0) or `--canvas-ordinal` / `--canvas-faint` (#7F897D, 3.79:1). Those text uses take `--ef-grey2` (5.65:1 on bg0): the queue ordinal, the played mark tone, the summary tab at rest, the tree band's closed label. `--ef-grey1` and `--ef-grey0` stay for borders and glyph strokes only.
- **Repeat opacity.** `--canvas-type-repeat-opacity` goes from 0.65 to 0.9. 0.9 is the lowest value that keeps every data-type hue at or over 4.5:1 on bg_dim, bg0, and bg1 (the lowest is 4.51). The repeat rule stays.
- **Selected rows.** On a `bg_blue` row, every typed segment and every grey2 text paints `fg`, because count orange (3.95:1), purple (3.94:1), date blue (4.19:1), aqua (4.30:1), and grey2 (3.74:1) fall under 4.5:1 on bg_blue. This extends today's rule that a selected row paints without `repeat`.
- The Queue's progress colours, the queue fills, and the menus keep their tokens.

### D4. The library accent is a core-computed neutral value

New CONTEXT.md term *Library accent*: the one colour a Library destination's tab and its small marks paint in.

The core computes it from `GuiDestinationKind` in `gui_core/gui_library/tabs.rs` (`fn library_accent(&self, kind) -> Option<GuiLibraryAccent>`):

| Destination kind | Accent |
|---|---|
| `Shows` | `Blue` |
| `Library` that is an Emby homevideos feed view (`config.is_feed_view_library(name)`, the check `aggregate.rs` uses) | `Red` |
| `Library`, every other plain Emby library (movies, box sets, music videos, mixed) | `Orange` |
| `Music` (Emby or Subsonic) | `Aqua` |
| `Audiobooks` | `Yellow` |
| `Podcasts` | `Purple` |
| `Feeds` | `Green` |
| `Home` | none |

`GuiLibraryAccent` is a closed enum in `src/bridge/frame/library.rs`. The window names no destination: it maps the enum to a token. Following invariant 7, the accent is its own concept with its own tokens, `--accent-orange` … `--accent-green`, each aliasing its `--ef-*` hue, and `--accent-tint-<name>`:

| Accent | Hue | Tint (pill fill) |
|---|---|---|
| Orange | #E69875 | #4D4340 |
| Blue | #7FBBB3 | #384B55 (bg_blue) |
| Red | #E67E80 | #4C3743 (Everforest bg_red) |
| Purple | #D699B6 | #4A434D |
| Yellow | #DBBC7F | #45443C (Everforest bg_yellow) |
| Aqua | #83C092 | #394B46 |
| Green | #A7C080 | #3C4841 (Everforest bg_green) |

The three tints that Everforest does not name are the hue at 20% over bg0, opaque, which is the mix that gives bg_blue from blue. `fg` on each tint is 5.27:1 or more.

The frames:

- `GuiLibraryTabFrame` gets `mark: GuiServiceMarkFrame` (the same value the list header's mark comes from) and `accent: GuiLibraryAccent`.
- The library section frame (`GuiLibrarySection` in `src/bridge/frame/library.rs`, beside `tabs`) gets `accent: Option<GuiLibraryAccent>`: the active destination's accent.

The window writes `--library-accent` and `--library-accent-tint` on the Library panel's root from the section's accent, and on each top-bar tab from its own accent. The parts read only those two properties. The accent paints in exactly these places:

1. The tab's Service icon (16 px), in the top bar and in the Mini dropdown's rows.
2. The active tab's 2 px underline.
3. The active shelf tab's 2 px underline, and its count pill's fill (the tint).
4. The open letter group's chevron and range label.
5. The carousel card's hover and selected ring, its Play button, and its band's top edge on hover.

### D5. The carousel card

The card is the art alone (`carousel.rs`). Values (canvas `CardStates`, solid-band row):

- Height `CARD_HEIGHT_PX` = 136 for every art shape. The target widths stay (Portrait 112, Square 156, Landscape 210). `CARD_GAP_PX` = 16, the panel's own gap, no longer `TREE_GAP_PX`. At 1820 px the strip is about 992 px wide and shows four landscape cards of about 236 × 136, which is 16:9 to within 1%. A fixed height, and not `aspect-ratio`, keeps the panel's fixed height (spec "The summary panel keeps a fixed height regardless of mode or width").
- Radius 8, `overflow: hidden`. The art fills the card (`object-cover`). A missing image paints the `bg1` well and the media icon, as today. The played-art dim (`RowPlay::thumb_opacity`) stays.
- **Band (scrim).** The "solid band": opaque `bg_dim`, pinned to the bottom edge, padding 8 px top, 12 px sides, 9 px bottom, gap 2 px. Line 1 is the title (`BodyStrong`, `fg`). Line 2 is the subtitle (`SmallProse`, `fg`). Each is one `Truncate` line. The gradient variant is not built (no-transparency rule).
- **Unplayed.** A 10 px green dot at 10 px from the top and right edges, with a 2 px `bg_dim` ring drawn as a 2 px border on a 14 px circle, not a `box-shadow`.
- **Hover and selected.** A 2 px ring in the accent, drawn as a `border` on an absolutely placed span at `inset: 0` with radius 8, so no outer shadow is needed. The band's top edge gets a 2 px accent border. The card that `frame.selected` names shows the same ring and border at rest (spec "The picked card shows the hover mark"), and that replaces today's selected face fill.
- **Hover controls.** The shared `host::hover_actions` stays the one owner of the controls' acts (invariant 38). It gets a `look: HoverActionsLook` parameter, which it passes to `RowHoverActions` (`components/row_hover_actions.rs`): `Row` is today's look for every existing caller, and `Card` is the card's. In the `Card` look the Play control is a 44 px accent circle with an 18 px `bg_dim` play glyph, and the Enqueue control is a 32 px `bg_dim` circle with an `fg` plus glyph, 8 px to the right of Play. The pair is centred in the art area above the band. A display-only card (Shows Upcoming) shows no ring and no controls.
- **In progress.** The band gets a 3 px `bg2` top border, and a 3 px yellow run at the progress percent paints over it. While the card is hovered or selected, the progress run stays and the ring shows. The accent band border shows only on a card with no progress.
- **Watched.** Both lines paint `grey2`, and the title weight is 500 (`BodyMedium`). A 20 px `bg_dim` circle with a 12 px `grey2` Lucide `Check` sits at 8 px from the top and right edges, in place of the dot.

The marks come from the `RowPlay` facts that the card reads today (`mark_of_row`, `episode_progress`). No new frame field is needed.

### D6. The summary panel header row and body height

- Header row `SUMMARY_HEADER_HEIGHT_PX` = 34, its own constant, no longer `TREE_BAND_ROW_HEIGHT`. 14 px space under it. The tabs are 20 px apart. Each tab is the label (`Label`; `fg` when active, `grey2` at rest) and its count pill (`SmallNumber` at line 18, padding 0 × 7, radius 9, `bg2` and `fg`; the active pill takes `--library-accent-tint`). The active tab has a 2 px accent underline.
- The toolbar, right-aligned in this order: the rolling-window switch (where it shows today), the Hide played control as an `All | Unplayed` segmented control (Unplayed = Hide played on), the `Carousel | List` segmented control, then in Carousel mode the previous and next controls (32 px icon buttons with a 1 px `bg2` border, 4 px apart). Segmented control: `bg_dim` track, 1 px `bg2` border, radius 8, padding 2; segment 26 px tall, padding 0 × 10, `SmallProse` 500, `grey2`; the active segment is `bg2` and `fg`.
- `SUMMARY_BODY_HEIGHT_PX` = 152: the card's 136 plus 8 px above and below. `ROWS_IN_VIEW` = 3. A List row is `TREE_ROOT_ROW_HEIGHT` (48, see D7), and the List viewport is 144 px with 4 px padding above and below. Both modes keep one height.
- The strip takes the full content width: the 28 px gutters go away. Stepping, wheel, and the in-view report do not change.

### D7. The library shell, the tree, and the Queue column

All values are paint and follow the spec's "Library shell":

- **Top bar.** 56 px on `bg_dim`. A nav tab has 14 px horizontal padding, an 8 px gap between the icon and the label, `BodyMedium` `grey2` at rest, and `BodyStrong` `fg` when active, with the 2 px accent underline. The Service icon is the `ServiceMark` painter that the list header uses, at 16 px, filled with `--library-accent` (user decision 2).
- **List header.** The Service mark stays, with no name (user decision 3). The filter field is 36 px, `bg_dim`, with a 1 px `bg2` border and `Body` type. The refresh control is 36 px with a 1 px `bg2` border.
- **Letter-group header** (`list/library/tree/band.rs`, the root row). 44 px, 16 px chevron, the range at `Heading`, the count at `SmallNumber` (its data-type hue stays). The open group's chevron and range take `--library-accent`. The painted range uses an en dash ("A–C"). The row key and the saved open-section value keep the hyphen, so a saved launch file still matches. No row dividers.
- **Tree row.** `TREE_ROOT_ROW_HEIGHT` 44 → 48. Thumb 64 × 36, radius 5. Title `BodyMedium`, selected `BodyStrong`. Hover `bg1`; selected `bg_blue` (the tree's `--list-row-fill-selected` changes from `--ef-bg2` to `--ef-bg-blue`). A selected row's count paints `fg` (D3).
- **Child tray.** Structure unchanged: the solid `bg_dim` well with no shadow (the inset shadow of the canvas is a Blitz gap), 36 px rows, 12 px chip. Label `Body`, count `SmallNumber`.
- **Queue column.** Art badges at `Label` on solid `bg_dim`. Times at `SmallNumber`. A new `Now playing` label (`Label`, green) above the now-playing title, which changes from JetBrains Mono 700 to `Heading`. Queue row: index and duration `SmallNumber`, title `BodyMedium`.
- **Hero.** Title `Title`. Meta line `SmallNumber` with its typed segments (D3). Action buttons 36 px tall, 6 px apart: Play is `BodyStrong` on green with `bg_dim` ink, the raised pills are `BodyMedium` on `bg1` with a 1 px `bg3` border, and the round controls are 36 px. Description `Paragraph`.
- **Every other screen** (Settings, Snapcast, Playlists, menus, dialogs, toasts, tooltips) takes the scale through its level tokens (D1). No layout changes there.

### D8. Season blocks in the series Hero

The rows stay one virtual run, so the viewport, the fold, and the drag see the same rows (`workspace/sections.rs`). A block is painted per row:

- `heights.rs` gets `SEASON_BLOCK_GAP` = 16, `SEASON_BLOCK_INSET` = 6 (the episode list's padding inside a block), `SECTION_HEADER_HEIGHT` = 48 (12 + 24 + 12, the open border inside the box), and `DETAILED_ROW_HEIGHT` = 78 (10 + 20 + 2 + 36 + 10). Every header except the first adds `SEASON_BLOCK_GAP` above itself, through `ListRow::extra_height`, as the overview block does. The first and last episode rows of an open season add `SEASON_BLOCK_INSET` above and below.
- **Block.** Fill `bg0`, radius 10. The header row paints the top corners, and also the bottom corners while the season is closed or holds no episode row. The last painted row of an open season paints the bottom corners. Each row clips to its own corners.
- **Header.** A full-width button on `bg1`, padding 12 × 14. The name is `Heading` in the season's branch-swatch colour. The subtitle is `SmallNumber` (`6 episodes · 2h 23m`, in the tone it paints today). The chevron is 16 px `grey2`, down when open and right when closed. While open, a 2 px bottom border in the swatch colour; while closed, no border. The hover Play, Shuffle, and Enqueue take the subtitle's place, as today.
- **Overview.** Kept. It paints under the header line inside the block, at `Synopsis` `grey2`, padding 10 × 14, cut by `TruncateLines` as today.
- **Episode row.** A grid with columns 24 px | 1fr | auto, column gap 10, row gap 2, padding 10 × 8, radius 8, hover `bg1`, no dividers. Row 1: the two-digit episode number (`SmallNumber`, swatch colour), the title (`BodyMedium`, one `Truncate` line), then the unplayed dot (8 px green) and the runtime (`SmallNumber`). Row 2, columns 2 to 3: the description (`Synopsis`, `grey2`), cut to two lines by `TruncateLines`. The playing mark, the played and resume marks, the hover controls, and the double-click play stay.
- **Seasons label.** `workspace/header.rs` paints a `Seasons` label (`Label`, `grey2`) for the `Seasons` look in the place where the `Table` look paints its column header. It is not a row, so the virtual run does not change. 16 px under it.

### D9. The season runtime total is built in the core

`shows_projection.rs` `season_episodes` also returns the season's total runtime: the sum of `runtime_ticks` over the landed episodes whose runtime is over zero, in whole seconds. It is `None` while the list has not landed or when no episode names a runtime. `GuiShowsSeasonSection` gets `runtime_secs: Option<i64>`.

`season_heading_row` builds the subtitle as `"{count text} · {runtime}"` when both are known, else the count text alone. The runtime text is `fmt_season_runtime(secs)` in `shows_projection/neutral/hero.rs`: the total rounded to the nearest minute, as `"{h}h {m}m"` at one hour or more, `"{h}h"` when the minutes are zero, and `"{m}m"` under one hour. No TUI formatter is shared, because the TUI shows no season total.

The contract test extends `src/gui_core/tests/gui_library_shows.rs` "the heading carries the season's episode count" with a `#[case]` table: landed with runtimes (`6 episodes · 2h 23m`), landed with no runtime (count only), not landed (count only).

### D10. Docs

- `docs/architecture/gui-client.md`: "Text and icons" (the faces, the scale, `tokens.rs`), the stylesheet notes (the `:root` type block), "Theme mapping" (the new `--ef-*` roles and the accent tokens), "Colour by data type" (the repeat opacity and the selected-row rule), the summary panel paragraph (card, toolbar row, 152 px body, three rows), the series Hero season band (blocks, runtime total, Seasons label), and the top bar (the tab icon and the accent).
- `CONTEXT.md`: the new term *Library accent* under the GUI section, with its *Avoid* line ("library colour", "tab colour").
- `crates/mbv-gui/AGENTS.md` "Style": one line that sizes, weights, and faces come from `TypeRole`, and colours from `tokens.rs`.

## Risks / Trade-offs

- [The change touches about 59 window files and the stylesheet] → Tasks go one level at a time. D1's test fails on every site that is not moved yet, so it lands with the last migration task, and each earlier task records the sites it moved.
- [Row heights change (44 → 48, the new season rows), and the virtual lists measure from constants] → `heights.rs`, `geometry.rs`, and the summary constants change in the same task as their painters. The existing height tests are updated in that task.
- [A border ring inside the card covers 2 px of the art] → Accepted. An outer `box-shadow` spread is not in the Blitz gap table, but it is not proven either, and the band is opaque.
- [The data-type hues keep the screens more colourful than the canvas] → This is user decision 1. The user can compare it with the canvas in the live test.
- [`make gui-css` needs the Tailwind standalone CLI on `PATH`] → Each task that adds a class string runs it, as `crates/mbv-gui/AGENTS.md` says.
- [The en dash is paint only] → The key keeps the hyphen, so no launch-file migration is needed.

## Migration Plan

No persisted value changes. The launch file, the summary preferences, and the open-section keys keep their formats. A rollback is a revert of the commits. The font asset change is inside the binary.
