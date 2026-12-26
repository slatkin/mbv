# Design

## Context

See [proposal.md](proposal.md) for the reason and the scope.

The approved mockup is the reference for every look choice: https://claude.ai/artifact/6YMkRdpqkZ3EevqF7i8KTL

Today in `crates/mbv-gui`:

- Text and icons in the library use grey tokens. Some greys sit on dark backgrounds and fail the readable contrast ratio.
- Watched items are faded. Watched art has opacity 0.35. Row text uses grey tones.
- Hover is a 14 % veil. The veil is a colour with alpha, painted as a gradient.
- Carousel cards have a gradient scrim under the titles, and a 50 % dark layer on hover.
- An open show header is green.
- Pills have a 1 px divider between segments.

The colour tokens live in three places:

- `crates/mbv-gui/assets/app.css`, the `--ef-*` tokens (Everforest Dark Hard). Rust reads them through `EfToken` (`crates/mbv-gui/src/window/theme.rs`). This change uses only these tokens.
- `crates/mbv-gui/assets/app.css`, the `--canvas-*` tokens. These are a mix of Everforest Dark Medium values. Components should not use them in the changed places.
- `crates/mbv-theme/src/slot.rs`, the theme slots sent as `--mbv-*`.

## Goals / Non-Goals

**Goals:**

- Make library text and icons easy to read on the Everforest Dark Hard background.
- Show played state with fill, a mark, and font weight. Remove the fade.
- Use a solid hover fill in place of the veil.
- Match the mockup for each element listed in *Decisions*.

**Non-Goals:**

- No new colour, token, hex value, opacity, `rgba` value, or gradient in the changed places.
- No change to the Queue numbers and durations, or to the other items in *Out of scope* below.
- No focus ring. The spec asks for none, and the mockup shows none.
- No change to `mbv-client-core`, to the ctrl protocol, or to the Owner.
- No change to keyboard behaviour. The 150 ms row enter and leave animation stays.
- No dependency change.

## Decisions

These decisions are settled. The user set the rule: the mockup decides in every case. No decision is open.

### D1. The mockup decides every look question

Where the plan and the mockup differ, the mockup wins. This rule replaces the plan's recommendations.

### D2. Only Everforest Dark Hard tokens

- Rust uses `ef_var(EfToken::X)`. CSS uses `var(--ef-*)`.
- No new hex value. No opacity. No `rgba`. No gradient.
- No `Grey0`, `Grey1`, or `Grey2` on text or icons.

### D3. Played marks

Both marks sit in an 18 px round box with the fill `BgDim`.

- **Watched.** One SVG with `viewBox="0 0 18 18"` and `fill="none"`. The stroke is `Fg`, set through `currentColor`. A circle at `cx 9`, `cy 9`, `r 8.25`, with `stroke-width 1.5`. A path `M5 9l3 3l5 -6` with `stroke-width 1.6`.
- **Unplayed.** A round `Green` dot, 12 px wide, centred in the box. This leaves a 3 px ring of `BgDim`.
- **In progress.** The existing progress ring keeps its size. It is centred in the 18 px slot.
- The same two marks are used on the cards and in every row that paints a played mark. The row slot grows from 12 px to 18 px.

### D4. Titles

- Watched titles: `Fg`, weight 400.
- Unplayed titles: `Fg`, weight 600.
- All other row text: `Fg`, weight 400.

### D5. Show header in the tree band

- The chevron is `Fg` when open and when closed.
- The label is `Fg`, weight 500, when open and when closed.
- The count is `Fg`, weight 400.
- The chevron is a Lucide glyph at size 16 with `stroke_width 2.4`. The stroke paints 1.6 px and the glyph is 4 by 8 px. It is centred in the existing 12 px chevron box, with overflow visible and `flex: none`. The label does not move.

### D6. Expanded episode row in the tray

- The row fill is `BgDim`.
- The order is: the mark, then the art, then the title, then the date at the right end.
- The mark leads the title.
- The left padding is 40 px and the gap is 12 px.

### D7. Podcast episode rows under a show

- The row keeps its art, its duration line, and its 44 px height. This is a user decision that departs from the mockup.
- The played mark leads the title on an expanded row, as in D6.

### D8. Carousel card

- The titles sit on a solid `BgDim` band at the bottom of the art. The band has no gradient.
- The date line sits below the art. It is `Fg`.
- The art is at full colour when the item is watched. The art is not faded.
- The mark sits 17 px from the top edge and 17 px from the right edge. The mark box is 18 px, inset 8 px.
- The card hover has no dark layer. The 2 px `Green` ring on hover stays.
- The card's round Play and Enqueue buttons have a `BgDim` fill and `Fg` ink. Their hover fill is `Bg2`.

### D9. Carousel arrows

- Both arrows are always `Fg` at full strength.
- A disabled arrow is `Fg` at full strength, with no hover fill and no opacity change.
- The hover fill is a solid `Bg2`.

### D10. Hover

- A solid `Bg2` fill replaces the 14 % veil on tree rows, list rows, summary rows, pills, arrows, and summary tabs.
- A selected pill stays `Green`.
- A row's hover buttons have `Fg` ink and a `Bg3` hover fill.
- The shared veil stays on all other controls.

### D11. Focus and pressed

- Focus looks the same as rest.
- Pressed looks the same as hover. The current CSS has no `:active` rule for these parts.

### D12. Pills

- Track: `BgDim` fill, the filter text box's border and 6 px corner (`--field-border`, `--field-radius`), 20 px high and centred in the summary panel's band. In the list header line the toggles, the refresh button, the dropdowns, and the filter field are all 28 px high. The border is low contrast on purpose: it carries no state. This is a user decision that departs from the mockup.
- Selected segment: `Green` fill, clipped by the track's corners, `BgDim` text, weight 600.
- Other segments: `Fg` text, weight 400.
- No divider between segments.

### D13. Watched art

- Watched art is at full colour. There is no opacity.
- The resume track on a row uses `Bg2` in place of `rgba(0, 0, 0, 0.55)`.
- The art well uses `BgDim` in place of `#232a2e`.
- The placeholder icon uses `Fg` in place of `canvas-muted`.

### D14. Summary header

- An inactive label is `Fg`.
- All counts are `Fg`.
- The active label stays `Green`.

### D15. Tests

- No test asserts a colour, a weight, or a font. `AGENTS.md` forbids these tests.
- One existing test asserts the old watched opacity (0.35). Remove only that assertion.

### D16. Plan conflicts, with the resolution

The plan listed eleven conflicts between the spec, the code, and the mockup. This table records the final resolution.

| # | Conflict | Resolution |
|---|---|---|
| 1 | The live spec requires a gradient scrim and a muted watched ink. | Delta spec. Solid band, no muted ink. D8. |
| 2 | Expanded podcast episodes are root rows, painted on `bg0`. | Tray fill (`BgDim`) on a root row under a band that carries a play state. Series and artist rows keep `bg0`. D6. |
| 3 | The mockup puts the marker at the left and omits art and duration. | The mockup decides. The mockup decides the marker's place: it leads an expanded tree row. The rows keep their art and duration (user decision). D6, D7. |
| 4 | An open show header is green. | `Fg` for label, chevron, and count. D5. |
| 5 | A disabled carousel arrow fades to 2.61:1. | `Fg` at full strength. D9. |
| 6 | Hover is a veil painted as a gradient. | Solid `Bg2`. D10. |
| 7 | The card hover puts a 50 % black layer over the caption. | No dark layer. Round buttons get a `BgDim` fill. D8. |
| 8 | A 1.5 px CSS border rounds down to 1 px. | The circle is an SVG stroke. D3. |
| 9 | The chevron contrast is nominal. Edge smoothing lowers it. | The stroke follows the mockup (D5). Measure from hex values, not from screenshots. |
| 10 | Rows that open or close fade for 150 ms. | Keep the animation. No row is faded at rest. |
| 11 | Selected pills have a 1 px divider. | No divider. D12. |

### D17. Answers to the code questions (carried from the plan)

1. **Where are the palette colours?** Three places. See *Context*. Components mostly read tokens. Hard-coded exceptions in scope: the card gradient in `list/summary_panel/carousel/card.rs`. Out of scope: `hero/cast.rs`, `hero/heart.rs`, and `list/workspace/row.rs`.
2. **What makes `#646D67`?** Edge smoothing on a 1 px diagonal chevron in `grey0`. It is not a separate colour.
3. **How are watched items dimmed today?**
   - Art: opacity 0.35 in `play_mark.rs`, applied in `list/host/thumb.rs` and `list/summary_panel/carousel/card.rs`.
   - Row text: `Grey1` title, subtitle, and date.
   - Card text and tick: `Grey2`.
4. **What do expanded episode rows look like today?** Rows on `bg0` with a 72 by 40 px art and a duration line. The mockup removes both (D7). The tray in D6 replaces the `bg0` fill.
5. **Which views share the components?** See *Affected views* below.
6. **Hover, focus, and pressed?** See D10 and D11.

## Affected views

| Shared part | Views | Effect |
|---|---|---|
| Tree band (`list/library/tree/band.rs`) | Shows, Music, Movies Grouped, home videos, pinned headers | Headers, chevrons, and counts in `Fg`. An open band is no longer green. |
| Tree root (`list/library/tree/root.rs`) | Series, artists, playlists, grouped movies and videos | Subtitle and trailing text in `Fg`. Grouped movies and videos also get the tray. |
| Tree branch and leaf (`tree/branch.rs`, `tree/leaf.rs`) | Seasons, episodes, albums, tracks, playlist items | Facts, track numbers, and durations in `Fg`. An open season title moves from `#e9e1cc` to `Fg`, weight 500 kept. |
| Flat row and tile (`list/host.rs`, `list/host/tile.rs`) | Home, plain Emby, Audiobooks, Feeds, Books, Search, the panel's List mode | Watched art at full colour, marks as in D3, text in `Fg`. |
| `RowPlay` and `PlayMark` (`play_mark.rs`) | Also the Queue and the Hero's episode table | Watched Queue titles in `Fg` at 400. Queue numbers and durations stay as they are (see *Out of scope*). |
| Pills (`BarSegment`) | Every Library list header: view switch, List layout switch (icons), sort | Solid green selection, no divider, the filter text box's border. The icons use the same `Fg` ink. |
| Arrow look (`tabs-chevron`) | Carousel arrows. Also the top bar tab overflow arrows, which the `gui-library-tab-bar` change removes. The carousel keeps this look. | `Fg`, solid hover, always at full strength. |
| Card and summary header | Shows, Movies, home videos, plain Emby | Same as podcasts. Inactive tabs (Upcoming, Favourites) in `Fg`. |

## Blitz support

The renderer is Blitz, at the fork rev `20fc1bc` (`Cargo.toml`), with `stylo-0.24.0`. This table records what the code reads from the pinned sources. The window is not run for this table.

| Feature | Supported | Evidence |
|---|---|---|
| `var()` tokens, attribute selectors | Yes | In use across `app.css` |
| `:hover`, `:focus`, `:active` | Yes | `blitz-dom/src/stylo/dom.rs:280-296` |
| `:focus-visible` | No. Always false. | Same file, `:294`. This change does not use it. |
| `background-color` with `!important` over an inline style | Yes | Stylo cascade. `app.css` already does this for `background-image`. |
| `background-image: none` | Yes | Standard Stylo value. No live rule tests it today. |
| Rounded corners with clipped overflow | Yes | `blitz-paint/src/render.rs:361`, `render/border.rs` |
| 1.5 px CSS border | Rounded down to 1 px | `stylo-0.24.0/values/specified/border.rs:235`. This change uses an SVG stroke instead. |
| Inline SVG with `currentColor` | Yes | `blitz-dom/src/node/serialize.rs:19`. Every icon uses it. |
| `var()` in an SVG attribute | Do not use | The SVG goes to `usvg` as text. The mark's fill sits on its CSS box. |
| Weights 400, 500, 600 | Yes | Bundled as Lexend Deca faces in `app.css` |

## Contrast

The ratios use the WCAG 2 formula on the hex values of the tokens. They are calculated for this change. The acceptance checks below use them.

| Pair | Rest | Hover (`Bg2`) |
|---|---|---|
| Header, chevron, counts: `Fg` on `Bg1` | 7.11 | 6.20 |
| "Recent": `Green` on `Bg1` | 6.01 | 5.24 |
| Pill, not selected: `Fg` on `BgDim` | 9.39 | 6.20 |
| Pill, selected: `BgDim` on `Green` | 7.93 | 7.93 |
| Arrow, card date: `Fg` on `Bg0` | 8.15 | 6.20 (arrow) |
| Card caption, tick, episode text: `Fg` on `BgDim` | 9.39 | 9.39 card, 6.20 row |
| Unplayed dot: `Green` on `BgDim` | 7.93 | 5.24 (row) |
| Row hover button: `Fg` on `Bg2` | 6.20 | 5.30 (`Bg3`) |
| Pill border: the filter text box's border, low contrast by user decision. It carries no state. | n/a | n/a |

## Acceptance checks

These checks run after the implementation. They are not tasks.

| Check | Test |
|---|---|
| 1. No greys | `rg 'Grey[012]\|canvas-muted\|canvas-ordinal'` on the files that the tasks change. Each hit that remains must be a border or an item in *Out of scope*. |
| 2. Ratios | Resolve each token to its hex value in the final `app.css`. Calculate again with the table above. Record the result. No script and no colour test are committed. |
| 3. Hover, focus, and pressed | The same calculation. Focus equals rest. Pressed equals hover. |
| 4. No fade | `rg 'opacity\|rgba\|gradient'` on the same files. Only the 150 ms row animation remains. |
| 5. Watched and unplayed in greyscale | Live screenshot by the user. Expected: a ring with a tick against a solid dot, and weight 400 against weight 600. |
| 6. Selected pill in greyscale | Live screenshot by the user. Expected: a light pill on a dark track. |
| 7. Layout | Live before and after screenshots at one window size, by the user. The podcast library at rest, one show open, and one card hovered. Expected: only the caption band differs, plus the few pixels from the show header label weight. |

Live tests belong to the user, as `AGENTS.md` states. Take the before screenshots before the first task.

## Out of scope

These items keep their grey tones. The list is a report, not a change.

| Area | File and line |
|---|---|
| Queue numbers and durations | `list/queue/row.rs` (near lines 102 and 112) |
| Fact columns; Large layout description | `list/host/cells.rs` (near lines 66 and 214) |
| Repeated times and dates at opacity 0.65 | `typed_text.rs` (near line 82); `app.css` (near line 211) |
| Hero episode table: numbers, synopsis, section headers | `list/workspace/row.rs`, `episode_row.rs`, `section_header.rs` |
| Hero: cast role, fact labels, actions, meta, section title, art, heart, overview | `hero/cast.rs`, `fact_rows.rs`, `actions.rs`, `meta.rs`, `section.rs`, `art.rs`, `heart.rs`, `overview.rs` |
| List notices, section headings, drag preview | `list/notice.rs`, `library_list_notice.rs`, `list/library/view.rs`, `list_drag/preview.rs`, and `app.css` (near line 270) |
| Snapcast | `list/snapcast/paint.rs`, `list/snapcast/header.rs`, `snapcast/state_view.rs` |
| Bars, Queue header and footer, folded queue, rails | `bar/paint.rs`, `folded_queue.rs`, `queue_footer.rs`, `hero_footer.rs`, `panel/rail.rs`, `panel/strip.rs` |
| Player | `queue_playback_panel/art_stage.rs`, `window/theme.rs` |
| Books, Playlists, Search, Settings | `library/opds_band.rs`, `playlists.rs`, `library_search_control.rs`, `settings_sidebar.rs`, `settings_status_bar.rs` |
| Menu range | `popup/menu/range.rs` |
| Shared control tokens not in D9 or D10, fields, menus, reader | Other rules in `app.css` |

The Dark Medium values in `--canvas-*` also stay in use outside this scope. One example is the list column `#2D353B`.

## Merge risk with `gui-library-tab-bar`

The branch `feat/gui-library-navigation-sidebar` was cancelled. It will not merge, so it adds no risk.

The change `gui-library-tab-bar` is not yet merged. It edits `crates/mbv-gui/assets/app.css`, which this change also edits. It also edits `bar/tabs.rs` and `control/tab.rs`, which this change does not edit. That change removes the top bar's tab overflow arrows, which use the `tabs-chevron` look. It keeps that look for the carousel arrows.

Risks that remain:

- Both changes edit the stylesheet. Check for conflicts when the second change lands.
- The stylesheet rules for `tabs-chevron` may change on the other change. The carousel arrows use the same look. Check that D9 still holds after the rebase.
- The generated stylesheet must be rebuilt with `make gui-css` after the rebase. Do not merge the generated file by hand.

## Dependencies

No dependency is added or upgraded. No crate version, renderer, or backend changes.
