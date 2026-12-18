## Context

See `proposal.md` for the why. The values in this design come from the user's
canvas of 2026-12-18 (a design mockup: read the values, do not port the code)
and the user's redirect of the same date: keep the pre-refresh layout, spacing,
and colours, and change three things only. A fourth source is the reverted
facelift: its design D5 fixed the carousel card's in-progress and watched
states, and those states stay as it wrote them.

The current state that shapes the approach:

- **Faces.** `crates/mbv-gui/assets/fonts/` holds IBM Plex Sans 400, 500, and
  600, JetBrains Mono 400, 500, 600, and 700, the password-dots face, and two
  OFL texts. `src/window/net.rs` serves them from `mbv-asset://localhost/font/`
  and compiles them in with `include_bytes!`. `src/window/truncate.rs` lists the
  seven faces for the measure's `parley` context. `assets/app.css` declares the
  seven `@font-face` rules and sets `--font-sans` and `--font-mono`.
  `theme.rs`'s `HEADING_STYLE` paints a heading on the mono face at weight 500
  and 0.14em tracking, and the Hero's title builds on it.
- **Sizes.** The sizes live in two places, and no third place exists: the CSS
  level tokens (`--control-font-size`, `--list-heading-size`, `--bar-font-*`,
  `--field-input-font-size`, `--menu-entry-font-size`, `--dialog-*`,
  `--settings-*`, `--dropdown-font-*`) and the Rust part constants
  (`TREE_ROW_FONT_PX`, `LEAF_ROW_FONT_PX`, `WORKSPACE_ROW_FONT_PX`,
  `HERO_TITLE_PX`, `TAB_LABEL_FONT_PX`, `HEADER_FONT_PX`, and their
  neighbours). The measure reads the Rust values through `TextStyle`.
- **Carousel card.** `list/summary_panel/carousel.rs` is 776 lines. It paints a
  `CARD_HEIGHT_PX` of 204: a `CARD_ART_HEIGHT_PX` of 148 and a title band of
  56. `card` and `card_art` carry the face, the marks, the resume run along the
  art's bottom edge, and the hover controls. The panel's body is 220 px (five
  List rows), its header 32 px, and the previous and next controls sit in 28 px
  gutters beside the strip.
- **Series Hero.** The `Seasons` look of WORKSPACE paints the season headers
  and the episode rows as one run of virtual rows (`workspace/heights.rs`,
  `source.rs`, `section_header.rs`, `episode_row.rs`). `SECTION_HEADER_HEIGHT`
  is 28 and `DETAILED_ROW_HEIGHT` is the row plus the cut description. Nothing
  separates one season from the next, and a header carries no bottom border.
  `workspace/header.rs` paints a column header row for the `Table` look only.
- **Blitz gaps** (`docs/architecture/gui-client.md` "Blitz gaps"). Blitz paints
  no `text-overflow` and no line clamp: `Truncate` and `TruncateLines` cut the
  text. It paints `linear-gradient` and `aspect-ratio`. An outer `box-shadow`
  spread has no proven support.
- **No-transparency rule.** The tree fills, the pinned band, and the card's
  title band are opaque. The rule stands, so the scrim defaults to a solid band.

## Goals / Non-Goals

**Goals:**

- One family, at the sizes, weights, and tracking of the canvas, applied where
  the sizes already live.
- A carousel card whose still keeps its height and whose titles paint on it.
- A series Hero in which each season and each episode reads as its own block.

**Non-Goals:**

- No change to the layout, the column order, the tree's structure and its
  behaviour, the season chips and the tray in the tree, the top bar, the letter
  groups, the show and child rows, the detail-pane buttons, or the panel's
  header, body, and toolbar.
- No new colour role, no accent system, no `TypeRole` enum, and no tokens
  module. Every value goes on a token or a constant that already exists.
- No new spec text for paint. No test that asserts a size, a face, or a colour.

## Decisions

### D1. One family: Lexend Deca 300, 400, 500, and 600

**Files.** Add four latin woff2 files to `crates/mbv-gui/assets/fonts/`
(`lexend-deca-latin-{300,400,500,600}-normal.woff2`) from the
`@fontsource/lexend-deca` package's `files/` entries, with the package's OFL
text (`lexend-deca-OFL-1.1.txt`). Remove the four `jetbrains-mono-*` faces,
their OFL text, the three `ibm-plex-sans-*` faces, and their OFL text. The
password-dots face stays: it is a glyph face, not text.

**Registration.** The three sites of the current faces change together:

- `src/window/net.rs`: the `include_bytes!` constants and the match in
  `font_bytes` name the four Lexend Deca files.
- `src/window/truncate.rs`: `FACE_FILES` lists the four faces, and the two
  `TextStyle` constructors (`sans` and `mono`) both build on `Lexend Deca`.
  Both keep their names for now, so no call site changes; the measure reads one
  family at two sizes and two weights as before.
- `assets/app.css`: five `@font-face` rules (four Lexend Deca weights and the
  password dots) in place of the seven. `--font-sans` and `--font-mono` both
  name `'Lexend Deca'`, with `system-ui, sans-serif` and `monospace` as the
  fallbacks. Both variables keep their names: about twenty level tokens read
  `var(--font-mono)`, and a rename is a separate change.

`HEADING_STYLE` in `theme.rs` loses its mono face and its 0.14em tracking. A
name or a title never paints on the caps face again.

**Sizes.** The canvas names a size for each piece of text. Apply each value at
the token or the part constant that already carries it. A literal `font-size` or
`font-weight` in a Rust style string takes the canvas value for its text, or a
part constant where two sites share it. Do not add a role enum.

| Size, weight, tracking | Paints | Token or constant |
|---|---|---|
| 11, 500, uppercase, 0.14em | shelf tabs and their counts | `TAB_LABEL_FONT_PX`, `TAB_LABEL_WEIGHT`, `TAB_LABEL_TRACKING_EM`, `TAB_COUNT_FONT_PX` (`summary_panel/header.rs`) |
| 11 | counts, the queue index and duration, art badges, the queue header count | `SMALL_FONT_PX` (`list/queue/row.rs`), `INDEX_FONT_PX` (`tree/leaf.rs`), `TRAIL_FONT_PX` (`list/host/cells.rs`), `COUNT_FONT_PX` (`tree/band.rs`), `BADGE_FONT_PX` (`list_drag/preview.rs`) |
| 12, 400, 0.04em | the detail-pane meta line | `META_STYLE` (`hero/meta.rs`) |
| 12, 600 | an episode title; the season header's count | `WORKSPACE_ROW_FONT_PX` (`workspace/row.rs`); the count constant in `workspace/section_header.rs` |
| 12, 300, line 18 | a synopsis; the carousel's episode line | `DESCRIPTION_FONT_PX`, `DESCRIPTION_LINE_HEIGHT` (`workspace/heights.rs`); `CARD_SUBTITLE_FONT_PX` (`carousel.rs`) |
| 13, 500 | a tree row, a child row, a queue row, a season name | `TITLE_FONT_PX` (`tree/branch.rs`), `LEAF_ROW_FONT_PX`, `COLUMN_FONT_PX` (`queue/row.rs`), `HEADER_FONT_PX` (`workspace/section_header.rs`) |
| 13, 400 | a button, the filter input | `--control-font-size`, `--field-input-font-size` |
| 13, 600, line 18 | the detail pane's Play; the carousel's show title | the accent pill's weight token; the card's title constant in `carousel/card.rs` |
| 13, 300, line 21 | the detail pane's description | `OVERVIEW_FONT_PX` (`hero/overview.rs`) |
| 14, 400, uppercase, 0.14em | the nav tabs, the library name, a letter-group label | `--bar-font-*`; `LABEL_FONT_PX`, `LABEL_WEIGHT` (`tree/band.rs`); the heading line in `list/library/header.rs` |
| 15, 500, 0.04em, line 22 | the now-playing title | `queue_playback_panel.rs`, `panel/strip.rs` |
| 18, 500, 0.04em, line 24 | the detail pane's title | `HERO_TITLE_PX` (`hero/frame.rs`) |

A size the canvas does not name keeps its current value. Such text only loses
the second family and any weight 700. A glyph size (the 8 px menu trail mark,
the art badges' icons) is not text and stays.

**Tabular figures.** Lexend Deca is proportional, so a duration, a time, or a
count needs `font-variant-numeric: tabular-nums`. The sites that paint a
duration, a time, or a count already carry the class or the token; the task
checks each one and adds the property where it is missing. The two
`font-variant-numeric` rules in `assets/app.css` stay the model.

**The detail-pane button gap (D1 of the user's list).** The actions row
(`hero/frame.rs`) is a wrapping flex row at a `gap: 8px` today, and it holds
Play, Shuffle, Enqueue, and the heart. Keep 8 px while all four controls stay on
one row at the pane's narrowest; otherwise set the gap to 6 px.

The measure is the pane's narrowest width less the body's padding. The code and
the main spec give that width as `HERO_PANE_MIN_WIDTH_PX` = 220 px, and the
body's `0 16px 18px` padding leaves 188 px. The brief named 300 px less 32 px of
padding; the pre-refresh value governs, because this change adds no width. The
task measures the four controls in Lexend Deca at their own sizes, adds three
gaps, and compares the sum with 188 px. The sum decides the gap, and the result
goes in one constant beside the row. If the row wraps at 220 px, the gap is
6 px.

### D2. The carousel scrim is one constant, and the default is the solid band

The card is the art alone. `CARD_HEIGHT_PX` becomes `CARD_ART_HEIGHT_PX` (148):
the still keeps the height of the pre-refresh art box, and one height serves
every art shape. The panel keeps its 220 px body and its 32 px header, and the
strip centres the cards, so nothing around the strip moves. The previous and
next controls keep their 28 px gutters. `CARD_GAP_PX` stays `TREE_GAP_PX`, and
the target widths stay.

**One constant selects the scrim.** `carousel/card.rs` holds
`const SCRIM: Scrim = Scrim::SolidBand;` with `enum Scrim { SolidBand, Gradient }`.
The solid band is the default, because mbv keeps its no-transparency rule. A
reader changes one word to compare the two.

| Variant | Fill | Padding (top, sides, bottom) |
|---|---|---|
| `SolidBand` | `--ef-bg-dim` (#1E2326), opaque | 7, 10, 8 |
| `Gradient` | `linear-gradient(to top, #1E2326 0%, rgba(30,35,38,.88) 45%, transparent 100%)`, the alpha through `color-mix` as `--canvas-hover-veil` does | 32, 10, 8 |

The band sits on the art's bottom edge, inside the card's bounds. Line 1 is the
show title: 13 px, weight 600, line 18, colour `--ef-fg`, one `Truncate` line.
Line 2 is the episode line: 12 px, weight 400, line 16, colour `--ef-fg`, one
`Truncate` line. The gap between the lines is 1 px. The band paints no played
mark of its own: the card's marks below carry the state.

**The card's states.**

- **Unplayed.** A 9 px dot in `--ef-green` with a 2 px `--ef-bg-dim` border (13
  px in all), 10 px from the top edge and 10 px from the right edge. The border
  is a border, not a `box-shadow`, because Blitz has no outer shadow spread.
- **Hover and focus.** A 2 px ring in `--ef-green`. The card carries a 2 px
  transparent border at rest, on an absolutely placed span at `inset: 0`, and
  the border turns green on hover or focus. Nothing shifts, because the border
  exists before the state changes. No `box-shadow`.
- **In progress.** A 3 px band on the top edge of the title band: a
  `--ef-bg2` track, with a 3 px run in the existing yellow (#DBBC7F) at the
  progress percent. The run reads `episode_progress` as it does today. The
  progress run does not move the ring.
- **Watched.** Both lines paint `--ef-grey2`, and the title's weight is 500. A
  20 px `--ef-bg-dim` circle holds a 12 px `--ef-grey2` Lucide `Check`, 8 px
  from the top edge and 8 px from the right edge, in place of the dot.

No colour role is added. The values map to tokens that exist: `--ef-bg-dim`,
`--ef-bg0`, `--ef-bg1`, `--ef-bg2`, `--ef-fg`, `--ef-grey2`, `--ef-green`, and
the existing yellow `--canvas-tree-swatch-3` for the progress run.

**The file split.** `carousel.rs` is 776 lines before this work and the marks
push it past the 800-line limit at push time. Move the card painter out: the
`card` and `card_art` functions, the card's constants (`CARD_*`, the scrim, the
band's styles, the marks), and their tests go to
`summary_panel/carousel/card.rs`. `carousel.rs` keeps the strip, the geometry,
the run, the stepping, and the wheel. The module keeps its one `mod card;`.

### D3. The season split: one block per season, one block per episode

The rows stay one virtual run, so the viewport, the fold, and the drag see the
same rows (`workspace/sections.rs`). The painters give each row its block.

**Values.**

- A gap of 18 px separates one season's block from the next season's block.
- A season header is 34 px tall, on `--ef-bg0` (#272E33), with a 12 px side
  padding. The name is 13 px at weight 500 in the season's swatch colour. The
  episode count is 12 px in `--ef-fg`. The chevron is 12 px in `--ef-grey2`,
  pointing down while the season is open and right while it is closed. A 2 px
  bottom border in the season's swatch colour shows on an open season and on a
  closed one.
- An open season paints its header, a 6 px gap, then its episodes.
- Each episode is its own block: `--ef-bg0`, padding 9 px above and below and
  12 px at the sides, `--ef-bg1` on hover, and no divider line. Row 1 carries
  the title (12 px, weight 600, in the existing yellow #DBBC7F, one `Truncate`
  line), the unplayed dot, and the duration (12 px, tabular, `--ef-fg`). Row 2
  carries the synopsis (12 px, weight 300, line 18, `--ef-grey2`, cut to two
  lines by `TruncateLines`). The rows sit 4 px apart.
- A gap of 6 px separates one episode block from the next, and from the header.
- No square chip and no tray styling paint in the detail pane.

**The heights.** `workspace/heights.rs` gains `SEASON_BLOCK_GAP` (18),
`SEASON_EPISODE_GAP` (6), and `EPISODE_BLOCK_PADDING_Y` (9). It sets
`SECTION_HEADER_HEIGHT` to 34 and `DETAILED_ROW_HEIGHT` to 74: 9 px above, a
16 px title line, a 4 px gap, two 18 px synopsis lines, and 9 px below. The run
adds these gaps through `ListRow::extra_height`, as the overview block does
today, so no row's own height carries a gap.

**The painters that change.**

| File | Change |
|---|---|
| `workspace/heights.rs` | the three new gaps, the 34 px header, the 74 px episode row |
| `workspace/source.rs` | the extra height a header takes above itself and an episode block takes above and below itself |
| `workspace/section_header.rs` | the 34 px header on `--ef-bg0`, the name at 13/500 in the swatch colour, the count at 12 px, the 12 px chevron, the 2 px swatch bottom border on open and on closed seasons |
| `workspace/episode_row.rs` | the episode block, its two rows, the yellow title, the synopsis cut to two lines, the hover fill, and no divider |
| `workspace/row.rs` | the row's type, where the shared row constants set it |
| `workspace/header.rs` | no change: it paints the `Table` look's column header row only, and no `Seasons` label is added |

Find the sites with
`rg -n "SECTION_HEADER_HEIGHT|DETAILED_ROW_HEIGHT|extra_height|SEASON_" crates/mbv-gui/src/window/components/list`.

**The pane's ground (task 3.3b, built).** The Wide Hero pane in
`components/library.rs` painted `--canvas-library-column` (#272e33), the same
fill as the season bars and the episode blocks (`--ef-bg0`), so a block and the
18 and 6 px gaps between two blocks were invisible at rest. The pane's
background becomes the canvas's dim, `var(--canvas-dim)` (#1e2326), so the
blocks read against it. The pane's width, its border colour, and its border
width stay, and no other surface moves. The Hero paints no fill of its own
(`hero.rs`), so its text already sits on the pane's ground: the canvas reads
`fg` and `grey2` on the dim, the tones the Hero's parts use, and no contrast
depends on the old fill. No class string changes, so the stylesheet stays as it
is.

**Not built.** The season runtime total of the reverted design (its D9) and the
`Seasons` label of the reverted design (its D8) stay out. No core frame field
and no projection change is needed, so this change adds no bridge field.

### D4. Docs

`docs/architecture/gui-client.md`:

- "Text and icons": the one face, its four weights, the sizes, and the measure.
- "Clocks, the stylesheet, and the ellipsis": the `@font-face` count and the
  measure's face list.
- The Library panel's summary panel paragraph: the card's height, its titles on
  the art, and its four states.
- The series Hero's season band paragraph: the season blocks, the episode
  blocks, and no label above them.

## Risks / Trade-offs

- [A card is 148 px tall in a 220 px body, so 36 px of the body shows above and
  below the strip] → Accepted: the body keeps its pre-refresh height, and the
  strip centres its cards.
- [A 2 px ring inside the card covers 2 px of the art] → Accepted, and it is
  the design rule: an outer `box-shadow` spread is not proven in Blitz.
- [Lexend Deca measures differently from the two old faces, so a cut text and a
  fixed row height can change] → The row heights are part constants, and each
  task runs `make test PKG=mbv-gui`. A test that asserts a size or a face goes,
  as the repository rule says.
- [`carousel.rs` is at 776 lines] → Move the card painter first, in the task
  that changes it, and run `make check-code-file-lines` before the push.
- [The brief named 300 px as the detail pane's narrowest] → The code and the
  main spec say 220 px. The task measures at 220 px and records the reason.

## Migration Plan

No persisted value changes. The launch file, the summary preferences, and the
open-section keys keep their formats. The faces are inside the binary, so a
rollback is a revert of the commits.
