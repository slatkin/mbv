## Why

The GUI facelift is dropped (user decision 2026-12-18). The window keeps its
pre-refresh layout, spacing, and colours. Three problems remain.

1. **The window bundles two families.** IBM Plex Sans paints text and JetBrains
   Mono paints numbers, caps runs, and names. The mono face makes a name or a
   title hard to read, and the two families do not match.
2. **The carousel card holds its still back.** The card is 204 px tall: a 148 px
   still and a 56 px title band under it. The band takes 56 px from the still,
   and it puts the title away from the art it names.
3. **The seasons run together.** The series Hero paints every season as one run
   of rows. A season header looks like an episode row, so the seasons are hard
   to tell apart.

## What Changes

- **The window uses one family: Lexend Deca.** The binary bundles Lexend Deca
  300, 400, 500, and 600 as woff2 for Blitz, with its OFL text. IBM Plex Sans
  and JetBrains Mono go. The sizes, weights, and tracking of the canvas apply
  at the existing level tokens and part constants. Durations, times, and counts
  take tabular figures. No type-role module, no tokens module, and no new
  colour role are added.
- **The carousel card carries its titles on its still.** The still keeps the
  height of the pre-refresh art box. The show title and the episode line paint
  on the image over a scrim. One constant selects the scrim: a solid band (the
  default, because mbv keeps its no-transparency rule) or a gradient. The card
  shows four states: unplayed, hover or focus, in progress, and watched.
- **Each season of a series Hero is its own block.** A gap separates the
  seasons. A season header carries the season's colour on its bottom edge,
  open or closed. Each episode is its own block: a title line and a synopsis
  line. The old runtime total and the `Seasons` label are not built.

Nothing else moves. The column layout, the tree and its behaviour, the season
chips and tray in the tree, every existing colour, the top bar, the letter
groups, the show and child rows, the detail-pane buttons, the carousel's side
controls, and the panel's header and body keep their pre-refresh form.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `gui-library-summary-panel`: a carousel card shows its titles on its art, at
  one height for every card, with its played state on the card.
- `gui-client`: each season of a series Hero is its own block, and each episode
  row is its own block.

The type sizes, weights, tracking, colours, radii, and the scrim variant are
paint. By ADR 0031 they are not spec text, and they need no spec delta.

## Non-Goals

- No facelift: no new layout, no new spacing, no new colour role, and no accent
  per library.
- No `TypeRole` module and no tokens module. The sizes go on the tokens and the
  part constants that already carry them.
- No move of the carousel's previous and next controls into the toolbar.
- No three-row List mode. List mode keeps its five rows.
- No season runtime total and no `Seasons` label in the detail pane.
- No en dash in a letter group. The hyphen stays.

## Impact

- `crates/mbv-gui/assets/fonts/`: four Lexend Deca woff2 files and its OFL
  text; the four JetBrains Mono files and the three IBM Plex Sans files go.
- `crates/mbv-gui/assets/app.css` and `assets/app.generated.css`
  (`make gui-css`): the `@font-face` rules, `--font-sans` and `--font-mono`,
  the size and weight tokens, and `font-variant-numeric`.
- `crates/mbv-gui/src/window/net.rs` (the font route and the `include_bytes!`
  constants), `src/window/truncate.rs` (the face list of the measure), and the
  paint sites that carry a size, a weight, or a letter spacing.
- `src/window/components/list/summary_panel/carousel.rs` (split into
  `carousel.rs` and `carousel/card.rs`).
- `src/window/components/list/workspace/section_header.rs`, `episode_row.rs`,
  `heights.rs`, `source.rs` (the season split).
- `docs/architecture/gui-client.md` ("Text and icons", the stylesheet notes,
  the summary panel paragraph, the series Hero season band).
- No new crate dependency. One new font asset: `@fontsource/lexend-deca`
  (OFL-1.1), latin subset.
