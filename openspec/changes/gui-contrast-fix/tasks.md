# Tasks

## General rules for every task

- Read `AGENTS.md` sections *Code* and *Tests* before you edit.
- Use only the `EfToken` names in Rust and the `--ef-*` names in CSS. Add no new hex value, token, opacity, `rgba`, or gradient.
- Run `make format` after each Rust change. Accept all reflow.
- Update each doc comment in a function you change when it names an old colour, opacity, gradient, or place. Use short, simple sentences.
- Add no test that asserts a colour, a weight, or a font. Where an old test asserts the old look, remove only that assertion.
- Do not commit. Do not push. Do not run the window.
- Do not edit `crates/mbv-gui/assets/app.generated.css` by hand. Run `make gui-css` after each CSS change.
- Line numbers in these tasks are approximate. Find each place by the named symbol or selector.
- If a gate fails because a later task has not run, record the expected error in your task report. The next task removes it.

## 1. Shared marks and watched fade

- [x] 1.1 Set the played tones in `play_mark.rs`.
  - Files: `crates/mbv-gui/src/window/components/play_mark.rs`.
  - Change: `title_tone` and `secondary_tone` return `Fg` in both states. Keep the title weights: 600 unplayed, 400 watched. Delete `trail_tone`: each caller reads `Fg` directly. Change a caller only if it stops compiling, and report it.
  - Confidence: high.
  - Verify: `make checks PKG=mbv-gui`.

- [x] 1.2 Add the watched mark to `play_mark.rs`.
  - Files: `crates/mbv-gui/src/window/components/play_mark.rs`. Follow the inline SVG pattern of `PlayingBars` in `crates/mbv-gui/src/window/icons.rs`.
  - Change: a `WatchedMark` painted in an 18 px round box with fill `ef_var(EfToken::BgDim)`. Inside the box, one SVG with `viewBox="0 0 18 18"` and `fill="none"`, and stroke `currentColor` (`Fg`). A circle at `cx 9`, `cy 9`, `r 8.25`, with `stroke-width 1.5`. A path `M5 9l3 3l5 -6` with `stroke-width 1.6`.
  - Confidence: medium. The ring and tick need a live check by the user. No task asks for it.
  - Verify: `make checks PKG=mbv-gui`.

- [x] 1.3 Add the unplayed mark to `play_mark.rs`.
  - Files: `crates/mbv-gui/src/window/components/play_mark.rs`.
  - Change: an `UnplayedMark` painted in an 18 px round box with fill `BgDim`. A round `Green` dot, 12 px, is centred in the box.
  - Confidence: high.
  - Verify: `make checks PKG=mbv-gui`.

- [x] 1.4 Paint both marks at the 18 px slot.
  - Files: `crates/mbv-gui/src/window/components/play_mark.rs`, and each caller that passes the 12 px slot size (search `PlayMark` and the 12 px slot constant).
  - Change: the `PlayMark` slot is 18 px, not 12 px. The played state paints `WatchedMark`. The unplayed state paints `UnplayedMark`. The in-progress ring keeps its existing size and is centred in the 18 px slot. Remove the old bare check that used `Grey1`.
  - Confidence: medium. A caller may hard-code 12 px. Change only that call site, and report it.
  - Verify: `make test PKG=mbv-gui`.

- [x] 1.5 Remove the watched fade in Rust and set the row text to `Fg`.
  - Files: `play_mark.rs` (delete `PLAYED_THUMB_OPACITY` and `thumb_opacity`); `list/host/thumb.rs` (delete the `opacity` parameter, near line 187); `list/host.rs` (the subtitle and trailing text near lines 240 and 540 become `Fg`; the local `trail_tone` near line 538 returns `Fg`); `list/host/tile.rs` (delete the `opacity` parameter); `list/library/tree/root.rs` (delete the `opacity` parameter; the subtitle and trailing text near line 77 become `Fg`); `list/summary_panel/carousel/card.rs` (delete the opacity use near line 427); `list/library/grid/tests.rs` (near line 325, remove only the `opacity: 0.35` assertion).
  - Change: watched art has no opacity. Remove each `opacity` parameter and its call site.
  - Confidence: high.
  - Verify: `make test PKG=mbv-gui`.

- [x] 1.6 Remove the art fade and grey tones in CSS.
  - Files: `crates/mbv-gui/assets/app.css`.
  - Change: the art well fill (`#232a2e`) becomes `var(--ef-bg-dim)`. The placeholder icon ink (`var(--canvas-muted)`) becomes `var(--ef-fg)`. The row thumb progress track (`--canvas-thumb-track`, `rgba(0, 0, 0, 0.55)`) becomes `var(--ef-bg2)`. Find each rule by the selector or by `rg -n 'canvas-thumb-track|232a2e|canvas-muted'`. If `--canvas-thumb-track` has no use left, delete its declaration.
  - Confidence: medium.
  - Verify: `make gui-css`, then `make checks PKG=mbv-gui`.

## 2. Carousel card

- [x] 2.1 Replace the card scrim with a solid band.
  - Files: `crates/mbv-gui/src/window/components/list/summary_panel/carousel/card.rs`.
  - Change: delete `Scrim`, `CARD_SCRIMS`, and `CARD_SCRIM`, and the gradient near line 162. Keep the solid style: fill `BgDim`, padding 7, 10, and 8. The band stays 50 px of the 148 px art. The card height does not change.
  - Confidence: high.
  - Verify: `make checks PKG=mbv-gui`.

- [x] 2.2 Set the card caption tones and weights.
  - Files: `card.rs`.
  - Change: the title and the second line are `Fg` (replace the `Grey2` uses near lines 327 and 514). The date line is `Fg` (near line 296). Title weight: 600 unplayed, 400 watched. The brief's weights apply to the card title too.
  - Confidence: high.
  - Verify: `make checks PKG=mbv-gui`.

- [x] 2.3 Place the card marks.
  - Files: `card.rs`.
  - Change: the card uses `WatchedMark` and `UnplayedMark` from task 1.2 and 1.3, in an 18 px box. The box sits 8 px from the top edge and 8 px from the right edge, so the mark centre is 17 px from each edge. The progress run along the top edge of the band stays.
  - Confidence: medium.
  - Verify: `make checks PKG=mbv-gui`.

## 3. CSS pills, arrows, and hover

- [x] 3.1 Restyle the pill group and its segments.
  - Files: `crates/mbv-gui/assets/app.css`. Find the rules with `[data-control-group="segmented"]` and `[data-control="tab"][data-control-kind="segment"]`.
  - Change: the group uses `background: var(--ef-bg-dim)`, `border: 0` (flat: no border, a user decision that departs from the mockup), and radius 6px. A segment uses ink `var(--ef-fg)` and weight 400. The current segment (`[data-control-current]`) uses fill `var(--ef-green)`, ink `var(--ef-bg-dim)`, weight 600, and radius 6px to match the track. Delete the `segment + segment` `border-left` divider rule. Replace each `--canvas-*` use in these rules with an `--ef-*` token.
  - Confidence: high.
  - Verify: `make gui-css`, then `make checks PKG=mbv-gui`.

- [x] 3.2 Make the pill hover solid.
  - Files: `app.css`.
  - Change: a pill segment's hover fill is `var(--ef-bg2)`, with `background-image: none !important` so the generic gradient veil is off. The current segment keeps `var(--ef-green)` on hover.
  - Confidence: medium. The generic `button:not(:disabled):hover` rule paints the veil. Check the cascade with `make gui-css`. Do not add a test.
  - Verify: `make gui-css`.

- [x] 3.3 Make both carousel arrows full strength.
  - Files: `app.css`. Find the rule `[data-control="icon"][data-control-kind="tabs-chevron"]`.
  - Change: the ink is `var(--ef-fg)`. The hover fill is `var(--ef-bg2)` with `background-image: none !important`. Add `[data-control="icon"][data-control-kind="tabs-chevron"]:disabled` with `opacity: 1` and ink `var(--ef-fg)`, which overrides the generic `[data-control]:disabled` opacity of 0.7. A disabled arrow has no hover fill.
  - Confidence: medium.
  - Verify: `make gui-css`.

- [x] 3.4 Make row hover solid and set the row hover buttons.
  - Files: `app.css`. Find the rules under the comment for the Library rows' hover controls, and the rules for `.row-hover-row:hover .row-hover-face` and `.row-hover-actions`.
  - Change: under `[data-library-list]`, `[data-library-tree]`, and `[data-library-summary]`, a hovered row face and a hovered row action strip take `background-color: var(--ef-bg2) !important` and `background-image: none !important`. The row hover buttons have ink `var(--ef-fg)` and a hover fill `var(--ef-bg3)`, with no veil.
  - Confidence: medium.
  - Verify: `make gui-css`, then `make checks PKG=mbv-gui`.

- [x] 3.5 Remove the card's dark layer and restyle its round buttons.
  - Files: `app.css`. Find `[data-summary-card] .row-hover-actions` and `[data-summary-card] .row-hover-actions [data-control='hover-action']`.
  - Change: the card's hover layer has no background and no gradient. The round Play and Enqueue buttons have fill `var(--ef-bg-dim)` and ink `var(--ef-fg)`. Their hover fill is `var(--ef-bg2)`. The 2 px green ring on hover stays.
  - Confidence: medium.
  - Verify: `make gui-css`.

- [x] 3.6 Make the summary tab hover solid.
  - Files: `app.css`. Find `[data-library-summary] [data-summary-tab]:hover`.
  - Change: the hover fill is `var(--ef-bg2)`. Remove the veil.
  - Confidence: medium.
  - Verify: `make gui-css`.

## 4. Tree band, tray, and podcast rows

- [x] 4.1 Set the show header colours and label weight.
  - Files: `crates/mbv-gui/src/window/components/list/library/tree/band.rs`.
  - Change: the label and the chevron are `Fg` when open and when closed (near lines 145 to 147). The count is `Fg` at weight 400 (near line 175). `LABEL_WEIGHT` changes from 400 to 500. The label measures its width from this constant, so the count moves a few pixels right.
  - Confidence: high.
  - Verify: `make checks PKG=mbv-gui`.

- [x] 4.2 Draw the show header chevron at the mockup size.
  - Files: `band.rs`. Also `crates/mbv-gui/src/window/icons.rs` only if the Lucide helper needs a stroke-width parameter.
  - Change: the chevron is a Lucide glyph at size 16 with `stroke_width 2.4`. The stroke paints 1.6 px and the glyph is 4 by 8 px. It is centred in the existing 12 px chevron box, with overflow visible and `flex: none`. The label does not move.
  - Confidence: medium.
  - Verify: `make checks PKG=mbv-gui`.

- [x] 4.3 Add the tray to expanded episode rows and set the root row text.
  - Files: `crates/mbv-gui/src/window/components/list/library/tree/root.rs`.
  - Change: call `row_fill(state, nested)` with `nested` true when the row's inset is `WellInset::Banded` and `row.play.is_some()`. The nested fill is `var(--ef-bg-dim)`. Series and artist rows (no play state) keep `bg0`. The subtitle and trailing text are `Fg`.
  - Confidence: high.
  - Verify: `make test PKG=mbv-gui`.

- [x] 4.4 Order the expanded episode row.
  - Files: `root.rs`.
  - Change: the row order is the played mark, then the title, then the date at the right end. The mark leads the title. The left padding is 40 px and the gap is 12 px, so the title starts at 70 px.
  - Confidence: medium.
  - Verify: `make test PKG=mbv-gui`.

- [x] 4.5 Strip art, duration, and subtitle from podcast episode rows under a show.
  - Files: find the podcast episode row code with `rg -l podcasts_projection crates/mbv-gui/src` and by searching the row's art and duration. Then edit only the files that set those parts for these rows.
  - Change: a podcast episode row under a show has no art, no duration line, and no subtitle line. Its height is 34 px. Leave the other rows at their height. Keep the played mark and the trailing publish date.
  - Confidence: low. The location is not confirmed. Read the painter before you edit it. Report the file you change.
  - Verify: `make test PKG=mbv-gui`.

- [x] 4.6 Set the branch and leaf text.
  - Files: `crates/mbv-gui/src/window/components/list/library/tree/branch.rs` (near lines 128 and 144); `tree/leaf.rs` (near line 178).
  - Change: the open season title is `Fg` at weight 500. Facts, track numbers, and durations are `Fg`.
  - Confidence: high.
  - Verify: `make checks PKG=mbv-gui`.

## 5. Summary header

- [x] 5.1 Set the summary header tones.
  - Files: `crates/mbv-gui/src/window/components/list/summary_panel/header.rs` (near lines 178 and 188).
  - Change: an inactive label is `Fg`. All counts are `Fg`. The active label stays `Green`.
  - Confidence: high.
  - Verify: `make checks PKG=mbv-gui`.

## 6. Docs

- [x] 6.1 Update the GUI client architecture page.
  - Files: `docs/architecture/gui-client.md`. Find each part by its text: the watched look, the carousel card, the row meta line, the open show title, and the Library hover.
  - Change: describe the new look only. Remove the watched fade, the gradient, the muted ink, and the veil from these parts. Keep sentences short.
  - Confidence: high.
  - Verify: `make docs-links`.

## 7. Final gate

- [x] 7.1 Format the Rust code.
  - Files: all changed Rust files.
  - Change: run `make format`. Accept all reflow.
  - Confidence: high.
  - Verify: `make format-check`.

- [x] 7.2 Regenerate the stylesheet.
  - Files: `crates/mbv-gui/assets/app.css` and the generated file.
  - Change: run `make gui-css`. Do not edit the generated file by hand.
  - Confidence: high.
  - Verify: `make gui-css`, then `git status --short crates/mbv-gui/assets`.

- [x] 7.3 Pass the lint gate.
  - Verify: `make checks PKG=mbv-gui`. The clippy gate treats warnings as errors. Fix the cause. Do not add a suppression.
  - Confidence: high.

- [x] 7.4 Pass the test gate.
  - Verify: `make test PKG=mbv-gui`.
  - Confidence: high.

- [x] 7.5 Pass the docs and file-length gates.
  - Verify: `make docs-links` and `make check-code-file-lines`. Split any file over 800 lines along a responsibility seam.
  - Confidence: high.
