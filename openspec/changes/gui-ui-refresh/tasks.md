# Tasks

Paths are under `crates/mbv-gui/` unless they start with `docs/`, `openspec/`,
or `CONTEXT.md`. Run `make format` after each Rust change, and `make gui-css`
after each task that adds or changes a class string in the Rust sources or a
token in `assets/app.css`. A unit does not need to pass the full gates when its
task names the later task that completes the work. This change adds no tests.
When a changed value breaks an existing test that checks a style or a size,
delete that check. Do not update it. Existing behaviour tests stay, and they
change only to find a part in its new place. Each task names its own sites:
run the `rg` hint first, because a line number in this file dates quickly.

## 1. One family: Lexend Deca

- [x] 1.1 Bundle the new faces and register them. Add
  `assets/fonts/lexend-deca-latin-{300,400,500,600}-normal.woff2` and
  `lexend-deca-OFL-1.1.txt` from the `@fontsource/lexend-deca` package (latin
  subset, `files/` entries). Remove the four `jetbrains-mono-*.woff2` files and
  their OFL text, and the three `ibm-plex-sans-*.woff2` files and their OFL
  text. Keep `mbv-password-dots.woff2`: it is a glyph face. In
  `src/window/net.rs`, change the `include_bytes!` constants and the `font_bytes`
  match to the four new files. In `src/window/truncate.rs`, change `FACE_FILES`
  to the four faces and point both `TextStyle` constructors at `Lexend Deca`
  (the names `sans` and `mono` stay, so no call site changes). In
  `assets/app.css`, replace the seven `@font-face` rules with five (the four
  weights and the password dots), set `--font-sans` and `--font-mono` to
  `'Lexend Deca'` (design D1), and run `make gui-css`. Hint:
  `rg -n "jetbrains|plex|woff2|FACE_FILES|font-sans|font-mono" crates/mbv-gui/src crates/mbv-gui/assets/app.css`.
  Verify: `make checks PKG=mbv-gui` passes, the net route tests pass with the
  new file names, and `rg -n -i "jetbrains|ibm plex" crates/mbv-gui` finds
  nothing.

- [x] 1.2 Apply the size, weight, and tracking table of design D1 at the
  existing level tokens and part constants. In `assets/app.css`, the size and
  weight tokens (`--control-*`, `--list-heading-*`, `--list-rail-letter-*`,
  `--bar-font-*`, `--field-*`, `--menu-entry-*`, `--dialog-*`, `--settings-*`,
  `--dropdown-font-*`) take the canvas values, and no rule keeps a literal
  `font-size` or `font-weight`. In Rust, the part constants take them:
  `TREE_ROW_FONT_PX`, `LEAF_ROW_FONT_PX`, `LIBRARY_ROW_TITLE_WEIGHT`
  (`components/tree_row.rs`, `library.rs`), `TITLE_FONT_PX`, `FACTS_FONT_PX`,
  `LABEL_FONT_PX`, `LABEL_WEIGHT`, `COUNT_FONT_PX`
  (`list/library/tree/{branch,band}.rs`), `WORKSPACE_ROW_FONT_PX`,
  `DESCRIPTION_FONT_PX`, `DESCRIPTION_LINE_HEIGHT`, `HEADER_FONT_PX`
  (`list/workspace/{row,heights,section_header}.rs`), `HERO_TITLE_PX`
  (`hero/frame.rs`), `OVERVIEW_FONT_PX` (`hero/overview.rs`), `META_STYLE`
  (`hero/meta.rs`), `COLUMN_FONT_PX`, `SMALL_FONT_PX` (`list/queue/row.rs`),
  `TAB_LABEL_FONT_PX`, `TAB_LABEL_WEIGHT`, `TAB_LABEL_TRACKING_EM`,
  `TAB_COUNT_FONT_PX` (`list/summary_panel/header.rs`), `CARD_SUBTITLE_FONT_PX`
  (`list/summary_panel/carousel.rs`), `NOTICE_FONT_PX` (`list/notice.rs`), and
  the drag preview's constants (`list_drag/preview.rs`). Every literal
  `font-size` or `font-weight` in a Rust style string takes the canvas value for
  that text, or a part constant where two sites share it. Remove the mono face
  and its 0.14em tracking from `HEADING_STYLE` in `theme.rs`, so a name or a
  title never paints on the caps face. A size the canvas does not name keeps
  its current value. Hint:
  `rg -n "_FONT_PX|_WEIGHT|TRACKING|font-size|font-weight" crates/mbv-gui/src/window crates/mbv-gui/assets/app.css`.
  Verify: `make gui-css`, then `make test PKG=mbv-gui` passes.

- [x] 1.3 Tabular figures on every duration, time, and count. Lexend Deca is
  proportional, so each such site needs `font-variant-numeric: tabular-nums`;
  the two rules that already carry it in `assets/app.css` are the model. Hint:
  `rg -n "tabular-nums|font-variant-numeric" crates/mbv-gui/src crates/mbv-gui/assets/app.css`.
  Verify: `make gui-css`, then `make test PKG=mbv-gui` passes.

- [x] 1.4 Measure the detail-pane button gap, and record the decision. The
  actions row in `src/window/components/hero/frame.rs` holds Play, Shuffle,
  Enqueue, and the heart at `gap: 8px` today. Measure the four controls in
  Lexend Deca at their own sizes, add three gaps, and compare the sum with the
  content width at the pane's narrowest: `HERO_PANE_MIN_WIDTH_PX` (220 px, in
  `src/window/resize.rs`) less the body's 32 px of padding, which is 188 px
  (design D1). If 8 px fits, keep it; else set the row's gap to 6 px and record
  the measured sum in a comment on the constant. Hint:
  `rg -n "gap: 8px|HERO_PANE_MIN_WIDTH_PX|actions" crates/mbv-gui/src/window/components/hero/frame.rs crates/mbv-gui/src/window/resize.rs`.
  Verify: `make test PKG=mbv-gui` passes, and the user sees one row of four
  controls at the pane's narrowest in the live test.

## 2. The carousel card and its scrim

- [x] 2.1 Split the card painter out, and put the titles on the still. Move
  `card`, `card_art`, and the card's constants (`CARD_HEIGHT_PX`,
  `CARD_ART_HEIGHT_PX`, `CARD_RADIUS_PX`, `CARD_ICON_PX`, `CARD_PROGRESS_PX`,
  `CARD_SUBTITLE_FONT_PX`, `FACE_STYLE`, `BAND_STYLE`, `LINE_STYLE`) and their
  tests from `list/summary_panel/carousel.rs` to
  `list/summary_panel/carousel/card.rs`; `carousel.rs` keeps the strip, the
  geometry, the run, the stepping, and the wheel (design D2). The card is the
  art alone at `CARD_ART_HEIGHT_PX`, so `CARD_HEIGHT_PX` goes. Add the scrim
  constant and its two variants, with `Scrim::SolidBand` as the default, and
  paint the show title (13/600, line 18) and the episode line (12/400, line 16)
  on the art's lower part in `--ef-fg`, one `Truncate` line each. Keep the
  panel's header, body, gutters, `CARD_GAP_PX`, and target widths as they are.
  Hint: `rg -n "fn card|CARD_|FACE_STYLE|BAND_STYLE|LINE_STYLE" crates/mbv-gui/src/window/components/list/summary_panel`.
  Verify: `make format`, `make gui-css`, `make test PKG=mbv-gui` passes, and
  `make check-code-file-lines` passes.

- [x] 2.2 Paint the card's four states (design D2). The unplayed mark: a 9 px
  `--ef-green` dot with a 2 px `--ef-bg-dim` border, 10 px from the top and
  right edges. The hover and focus ring: a 2 px `--ef-green` border on the
  always-present 2 px transparent border of an `inset: 0` span, so nothing
  shifts and no `box-shadow` is used. The in-progress run: a 3 px `--ef-bg2`
  band on the title band's top edge with a 3 px yellow (#DBBC7F) run at the
  progress percent, from `episode_progress`. The watched state: both lines in
  `--ef-grey2`, the title at weight 500, and a 20 px `--ef-bg-dim` circle with
  a 12 px `--ef-grey2` Lucide `Check` 8 px inside the top and right edges. The
  band paints no played mark of its own. Hint:
  `rg -n "mark_of_row|episode_progress|CARD_PROGRESS_PX|PlayMark" crates/mbv-gui/src/window/components/list/summary_panel crates/mbv-gui/src/window/components/play_mark.rs`.
  Verify: `make format`, `make gui-css`, `make test PKG=mbv-gui` passes, and
  `make check-code-file-lines` passes.

## 3. The season split in the detail pane

- [x] 3.1 Set the heights and the gaps: `SEASON_BLOCK_GAP` (18),
  `SEASON_EPISODE_GAP` (6), `EPISODE_BLOCK_PADDING_Y` (9),
  `SECTION_HEADER_HEIGHT` (34), and `DETAILED_ROW_HEIGHT` (74) in
  `list/workspace/heights.rs`. Add each gap through `ListRow::extra_height` in
  `list/row.rs`, and supply it per row in `list/workspace/source.rs`: a header
  takes the block gap above itself except the first, and an episode block takes
  the episode gap above and below itself (design D3). Hint:
  `rg -n "extra_height|SECTION_HEADER_HEIGHT|DETAILED_ROW_HEIGHT" crates/mbv-gui/src/window/components/list`.
  Verify: `make test PKG=mbv-gui` passes.

- [x] 3.2 Paint the season header in `list/workspace/section_header.rs`: 34 px
  tall on `--ef-bg0` with a 12 px side padding; the name at 13/500 in the
  season's swatch colour; the count at 12 px in `--ef-fg`; the chevron 12 px in
  `--ef-grey2`, down while open and right while closed; and a 2 px bottom
  border in the season's swatch colour on an open season and on a closed one
  (design D3). The overview block, the hover Play, Shuffle, and Enqueue, and the
  open state mark stay. Hint:
  `rg -n "HEADER_FONT_PX|SECTION_TITLE_STYLE|section_header_text_style|swatch" crates/mbv-gui/src/window/components/list/workspace crates/mbv-gui/src/window/theme.rs`.
  Verify: `make format`, `make gui-css`, and `make test PKG=mbv-gui` passes.

- [x] 3.3 Paint the episode block in `list/workspace/episode_row.rs`: the block
  on `--ef-bg0` with a 9 px vertical and 12 px side padding, `--ef-bg1` on
  hover, and no divider line. Row 1 carries the title (12/600 in the existing
  yellow #DBBC7F, one `Truncate` line), the unplayed dot, and the duration
  (12 px, tabular, `--ef-fg`). Row 2 carries the synopsis (12/300, line 18,
  `--ef-grey2`) cut to two lines by `TruncateLines`. The rows sit 4 px apart.
  The playing mark, the played and resume marks, the hover controls, and the
  double-click play stay. `list/workspace/header.rs` does not change: no
  `Seasons` label is added, and no runtime total is built. Hint:
  `rg -n "DESCRIPTION_|episode_row|DETAILED_ROW_HEIGHT|TruncateLines" crates/mbv-gui/src/window/components/list/workspace`.
  Verify: `make format`, `make gui-css`, and `make test PKG=mbv-gui` passes.

- [x] 3.3b Set the detail pane's fill to the canvas's dim, so the blocks read.
  The Wide Hero pane in `src/window/components/library.rs` painted
  `--canvas-library-column` (#272e33), the same fill as the season bars and the
  episode blocks (`--ef-bg0`), so a block and the gaps between two blocks were
  invisible at rest. The pane's background becomes `var(--canvas-dim)`
  (#1e2326); its width and its border stay, and no other surface moves. No
  class string changes, so the stylesheet stays as it is (commit `200fe99e3`).
  Verify: `make test PKG=mbv-gui` passes.

- [x] 3.4 Update `docs/architecture/gui-client.md`'s series Hero season band
  paragraph: one block per season with a gap between the blocks, one block per
  episode with its title line and its synopsis line, the season colour on the
  header's bottom edge, no label above the blocks, and no runtime total.
  Verify: `make docs-links` passes.

## 4. Docs and gates

- [x] 4.1 Update `docs/architecture/gui-client.md`: "Text and icons" (one
  family, Lexend Deca 300 to 600, the sizes, the measure's face list), "Clocks,
  the stylesheet, and the ellipsis" (five `@font-face` rules, and the measure's
  faces), and the Library panel's summary panel paragraph (the card is the art
  alone at the old art height, its titles on the art over the scrim, and its
  four states). Verify: `make docs-links` passes.

- [x] 4.2 Run the full gates. Verify: `make format-check`, `make checks`,
  `make test`, `make check-code-file-lines`, and `make docs-links` pass;
  `rg -n -i "jetbrains|ibm plex" crates/mbv-gui docs/architecture` finds
  nothing.

## Workflow follow-up

- The user tests the window live on both test machines: the four detail-pane
  controls on one row at the pane's narrowest, the card's states, and the
  season blocks.
- Sync the deltas into `openspec/specs/` and archive the change only when the
  user approves the merge, as the last commit before it.
