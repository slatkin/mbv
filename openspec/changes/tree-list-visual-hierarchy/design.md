# Design: tree-list-visual-hierarchy

## Context

### Survey: what exists today

The survey used `rg` and direct reads. Serena is not available in this session.

**One shared tree component.** All three tree lists paint through one level: `LibraryTreeView` in `crates/mbv-gui/src/window/components/list/library/tree.rs`. It is used by the Library panel (Shows, Music) and by the Playlists screen (with `drag: false`). The window is destination-neutral (crate guide, "Lists are destination-neutral"). It receives a `GuiListFrame` of `GuiListRowFrame`s, each with a `role` (`Collection`, `Root`, `Branch`, `Leaf`, `Heading`, `Spacer`, `Field`) and a `depth`. It never names a series or an album.

**How levels are modelled.** Each destination's projection mints the rows in paint order with role and depth:

| Tree | depth 0 | depth 1 | depth 2 | depth 3 |
|---|---|---|---|---|
| Shows (`gui_core/gui_library/shows_projection/neutral/rows.rs`) | `Collection`: Recent, Upcoming, Favourites, `#`, A–Z | `Root`: series (expandable), Recent/Upcoming/Favourite episode items (not expandable) | `Branch`: season | `Leaf`: episode |
| Music with collections (`gui_core/gui_library/music/neutral/tree.rs`) | `Collection`: one per collection | `Heading` (letter, no press), `Root`: artist | `Branch`: album | `Leaf`: track |
| Music without collections | `Heading`, `Root`: artist | `Branch`: album | `Leaf`: track | — |
| Playlists (`gui_core/gui_playlists/neutral.rs`) | `Root`: playlist | `Leaf`: item, `Field`: rename draft | — | — |

The window's tree walk (`library/tree/paint.rs::painted`) picks the rows under open nodes and the filter. It also assigns `TreeExtra::Item { sibling, well }`: the *Branch swatch* position and the leaf's `WellEdge` in its run.

**Who paints what today.**

- `TreeExtra::paint_row` (`tree.rs`) paints `Branch` through `tree/branch.rs`, and a `Leaf` at depth ≥ 1 through `tree/leaf.rs`. Every other role falls back to the base in `list/host.rs`. `Collection` and `Root` paint through the base's `flat()`, at the 56 px `root` height. `Heading` paints through `heading()`, and `Spacer`/`Field` through their own small painters.
- Heights: `library/heights.rs::library_heights` produces `RowHeights` (`list/viewport/heights.rs`). Collection and Root share `root` (56). Branch is 42 and Leaf is 28 (`tree/geometry.rs`). A leaf adds the well gaps 4 + 6 as `extra_height` (`list/row.rs::WELL_GAP_*`). Letter Heading is 24, Spacer is 20.
- Styling is inline style strings in Rust that read CSS custom properties from `assets/app.css`, through `canvas_var("name")` → `var(--canvas-name)`, or through `--list-*` look tokens set at a level root (`LIST_TOKENS` in `library/view.rs`). Everforest tokens already exist as `--ef-*` (`app.css` lines 244–263), and the Queue column uses them.
- The pinned band (`tree/pinned.rs`) is an overlay painted from the cached rows and layout through `row_body`, so it reuses whatever painter a row has. It does not use `position: sticky`.
- Letter rail: `library/rail.rs`, with entries from `library/rows.rs`. The Shows rail opens a letter row and anchors it at offset 0 (`opens: true`). The Music rail reveals the first artist of a letter below the pinned band height (`opens: false`).

**Gutter bars and separators found** (the full removal list is in D8):

- `window/components/tree_rail.rs`: `TreeRail`, the 3 px span with `RailTone::Open` (`--canvas-tree-rail`, accent) and `RailTone::Group` (`--canvas-tree-rail-muted`).
- `list/host/rails.rs`: `row_rails` / `rail_tone` decide the rail per row, and `SubtreeFacts { tail, shows_children }` decides dividers. It is called from `host.rs::flat` and `host.rs::field`, and from `tree/leaf.rs`. `tree/branch.rs` paints `TreeRail { tone: Group }` itself.
- Row dividers: `host.rs::flat` (`border-bottom` `ROW_DIVIDER_PX` in `--list-row-divider`), `host.rs::tail_border` (used by `branch.rs`), and `row_host_style(fill, divider)` `--row-divider`.
- Well lines: `leaf.rs` inner rule `--canvas-tree-well-rule`, top shade `--canvas-tree-well-shade`, bottom lip `--canvas-border`, and the rounded corners `WELL_RADIUS_PX`.

**How each library feeds the tree**: each library goes through its own neutral projection and its `resolve` (`shows_projection/resolve.rs`, `music/resolve.rs`, `gui_playlists`), which map `GuiListAct`s back to commands by row key. Child loads: Shows uses an in-view report (`OpenRowsInView` → `ShowsOpenInView` → `shows_open_loads.rs::pump_shows_open_loads`), and Music uses `Toggle` → `OpenAlbum` (`music/resolve.rs::toggle`) plus `MusicOpenInView` for refresh.

### Blitz CSS check

Every CSS feature this design uses is already in use in `mbv-gui` under Blitz today: `display: flex`, `align-items`, `gap`, fixed `height`, `padding`, `box-sizing: border-box`, solid `background`, `border-radius`, `font-family: var(--font-mono)`, `letter-spacing` in em (`bar/paint.rs`), `text-transform: uppercase`, and custom properties with `var()`. The design uses no `margin` inside a virtualised row (gaps are row padding counted in the row's height), no `position: sticky`, no `:has()`, no `text-overflow` (cuts go through `Truncate`), and no alpha colour. `position: sticky` is not a risk for this change: the crate guide records that Blitz parses it but never offsets it, and the pinned band is already an overlay (`tree/pinned.rs`). This change keeps that.

No new or upgraded dependency.

## Goals / Non-Goals

**Goals:** depth reads from surface and indent only, in Shows, Music, and Playlists. No tree rail or separator remains. A one-child parent opens directly to its grandchildren. All existing behaviour stays: accordion, pinned band, rail rules, swatches, the well, filter, motion, drag, keys.

**Non-Goals:** the Hero, flat Library lists, Queue, Workspace, Snapcast, the hover veil, Music letter headings, letter rail behaviour, any setting.

## Decisions

### D1. Surfaces map to roles, not depths

The level is the row's role, because depth means different things per tree (the table above):

| Surface | Roles | Painter |
|---|---|---|
| Level 0 band | `Collection` | new `tree/band.rs` |
| Level 1 flat row | `Root` | new `tree/root.rs` |
| Level 2+ well | `Branch`, and `Leaf` at depth ≥ 1 | `tree/branch.rs`, `tree/leaf.rs` (rewritten) |
| unchanged | `Heading`, `Spacer`, `Field` | base (`host.rs`) |

`TreeExtra::paint_row` adds the `Root` and `Collection` arms. A `Leaf` at depth 0 does not occur in any tree, and keeps the base fallback.

**Indent rule.** A `Root` at depth ≥ 1 sits under a band. It takes the level-1 indent of 30 px left padding (the band's 14 px text inset + 16 px). A `Root` at depth 0 (Playlists, Music without collections) has no band to indent from, and keeps the 14 px inset. The well's left inset equals the left padding of its root row (30 or 14), so the well always starts where the level-1 content starts. The walk records this as a fact on `TreeExtra::Item` (D5).

### D2. Geometry (logical px, from the approved mockup)

| Row | Height | Horizontal |
|---|---|---|
| Band (`Collection`) | 32 = 2 px gap in `--ef-bg0` above a 30 px band | band padding 0 14; chevron 12 px glyph, gap 10, label, gap 10, count |
| Root (tree) | 44 | padding 0 14 0 30 (or 0 14 at depth 0); gap 12; thumb 58 × 32, radius 3; title 14 px; meta mono 11 px at the right end |
| Branch (in well) | 30 | padding 0 14; swatch 14 × 14, radius 3; gap 10; title 13 px; facts mono 11 px at the right end |
| Leaf (in well) | 30 | padding 0 14, plus 24 (swatch 14 + gap 10) when the leaf's parent is a `Branch`; index mono 11 px, 18 px wide, left-aligned; gap 10; title 13 px; duration mono 11 px at the right end |
| Well padding | first well row +4 above; last well row +4 below plus 4 px of `--ef-bg0` below the well | — |
| Spacer (tree) | 12 | — |
| Letter heading, Field | unchanged (24, 46) | unchanged |

The well gaps stay `extra_height` through `WellEdge`, with `WELL_GAP_TOP_PX = 4` and `WELL_GAP_BOTTOM_PX = 8`. The bottom 8 is 4 of well padding (`--ef-bg-dim`) plus 4 of `--ef-bg0` under the well. `WellEdge` is used only by the tree (checked), so changing the constants moves nothing else.

`RowHeights` gets a `collection` field, so the band height does not tie to the `root` height. `RowHeights::uniform` sets it, `height()` maps `Collection` to it, and every struct literal (`library/heights.rs`, `workspace/heights.rs`, `snapcast/heights.rs`, `list_states/tests.rs`) sets it to the value its `root` has. In `library_heights`, a `Tree` shape gets `root: 44`, `collection: 32`, `branch: 30`, `leaf: 30`, `spacer: 12`. A `Flat` shape keeps today's values.

### D3. Tokens (no raw hex in Rust)

The `--ef-*` tokens in `app.css` already hold the exact values. The comment above them says the Library column is out of scope. That comment changes to say that the tree lists also read them.

| Use | Token |
|---|---|
| Band fill | `--ef-bg1` (#2e383c) |
| Band label at rest | `--ef-grey1` (#859289) |
| Band label and chevron, open | `--ef-green` (#a7c080) |
| Band count, chevron at rest, root meta, well facts, index, duration | `--ef-grey0` (#7a8478) |
| Level-1 rest fill, band gap, gap under the well | `--ef-bg0` (#272e33) = `--list-row-fill` |
| Selected row fill (every tree row) | `--ef-bg2` (#374145) |
| Well fill | `--ef-bg-dim` (#1e2326) |
| Titles | `--canvas-text` (= `--ef-fg`, #d3c6aa); open branch title keeps `--canvas-heading` at weight 500 |
| Swatches | `--canvas-tree-swatch-1…5` (unchanged, cycled by `window/swatch.rs`) |

These are set as one `TREE_TOKENS` string at the `LibraryTreeView` root, next to `LIST_TOKENS`: `--list-row-fill: var(--ef-bg0); --list-row-fill-nested: var(--ef-bg-dim); --list-row-fill-selected: var(--ef-bg2);`. The painters then keep using `row_fill(state, nested)`. The root passes `nested = false`, and the branch and leaf pass `nested = true`. A selected well row is filled with `bg2` inside the well. No token is transparent. The shared hover veil (`--canvas-hover-veil`, a background image over the solid fill) is the existing pointer look of every list. It stays as it is.

**Removed tokens** (`app.css`):

- `--canvas-tree-rail`: its only users are `tree_rail.rs` and the branch state mark.
- `--canvas-tree-well-rule` and `--canvas-tree-well-shade`.
- `--canvas-tree-facts`.
- `--canvas-tree-well`: the leaf reads `--list-row-fill-nested` instead.
- `--canvas-tree-subtree`: its only use is the global default of `--list-row-fill-nested`, which becomes `var(--ef-bg-dim)`. The tree root sets the same value. Snapcast overrides `--list-row-fill-nested` at its own root, so it is not affected.

`--canvas-tree-rail-muted` stays, because `snapcast/card.rs` uses it.

### D4. Band painter (`tree/band.rs`)

It replaces `flat()` for `Collection`. Structure: `row-hover-host row-hover-row` host → `button` (the same `row_markers`, press, double-click, context handlers as today) with `padding-top: 2px` filled `--ef-bg0`, holding the 30 px band box:

- The chevron is first: Lucide `ChevronRight` while closed and `ChevronDown` while open (`window/icons`), 12 px, at the label tone.
- The label is the row title upper-cased in Rust (as `bar/tabs.rs` does) in a `Truncate` with `TextStyle::mono(12.0, 400.0).tracking(0.14)` and `letter-spacing: 0.14em`, so a long Music collection name ends in "…".
- The count is the row's `trailing` text, directly after the label, mono 11 px, `--ef-grey0`, letter-spacing 0, `flex-none`. The Recent count keeps its `· 2 new` text, which comes from the projection.
- The hover controls stay: the band's only control is its Expand/collapse toggle (spec "A collection row SHALL show no hover control other than Expand/collapse"). Because the count no longer sits at the right end, the band passes no `--row-hover-end`.
- No divider. `row_host_style(fill, 0.0)`. The fill is `--ef-bg1`. A selected band does not occur (a press picks nothing).

The behaviour of a collection row does not change.

### D5. Walk facts (`tree/paint.rs`)

`TreeExtra::Item` changes from `{ sibling, well }` to `{ sibling, well, inset, under_branch }`:

- `well: Option<WellEdge>` is now set on every well row: `Branch` rows and `Leaf` rows at depth ≥ 1. A run is the consecutive painted well rows between two non-well rows (`Root`, `Collection`, `Heading`, `Spacer`, `Field`). Today a run is "leaves at one depth". Now one well holds the seasons and the episodes of an open season, so `close_run` runs on any non-well row and no longer on a depth change. `extra_height = top_gap + bottom_gap`, as today.
- `inset: WellInset { Banded, Top }`: on a `Root` it is the root's own indent, and on a well row it is its root's. The walk keeps the last painted root's inset.
- `under_branch: bool`: on a `Leaf`, true when the nearest painted row at `depth - 1` is a `Branch`. The walk keeps the last painted role per depth, next to `chain`.

The swatch `sibling` count is unchanged.

### D6. Root painter (`tree/root.rs`)

It copies the parts of `host.rs::flat` a tree root uses: `row_thumb`, `flat_title_block` (title over subtitle), the play cluster (`cluster`, `plain_trail`, `trail_class`), `row_markers`, and the hover actions. It drops the Fact columns and the Large description (a tree offers no List layout). Differences from `flat`:

- left padding from `inset` (30 or 14), right padding 14, gap 12;
- the thumb is 58 × 32. `host/thumb.rs` gets one `tree_row_thumb(art, progress, opacity)` that uses the same internals as `row_thumb` at that box size;
- the trailing meta tone is `--ef-grey0` when the row carries no play state. A play state keeps `trail_tone`;
- no divider (`row_host_style(fill, 0.0)`), no rail;
- the row keeps `toggle_hover_end`'s rule (a row whose only control is its toggle keeps its count in view). `toggle_hover_end` becomes `pub(super)` in `host.rs` so the tree can call it.

### D7. Well painters

**`tree/branch.rs`.** It is one 30 px line inside the well. The strip is `height: 100%; box-sizing: border-box; padding: {top}px 0 {bottom}px {inset}px; background: var(--ef-bg0)` (inset = 30 or 14). Inside it, a `--ef-bg-dim` segment holds the button. The segment has padding 0 14, gap 10, the 14 px swatch with radius 3, the `Truncate` title at 13 px (open: `--canvas-heading` at weight 500, closed: `--canvas-text` at 400), and `facts_line(cells, open)` at the right end in mono 11 px `--ef-grey0`. The facts line still comes from `facts_line`, so `1998 · 12 tracks` and `12 episodes` read as before, on one line. The state chevron (`state_mark`) and `TreeRail` are removed. The mockup's chip rows show no chevron, and the open state shows through the title tone and weight, as today. The hover Expand/collapse control stays. `SWATCH_X`, `SWATCH_TEXT_GAP_PX`, and `FACTS_FONT_PX`'s facts-under-title layout are removed, and `SWATCH_PX` becomes 14.

The bottom 4 px of the last well row is `--ef-bg0`. The strip paints that part by giving the segment a height of `30 + 4 (+4 on Last/Only)` and leaving the strip's last 4 px as `--ef-bg0`. The same rule applies to the leaf.

**`tree/leaf.rs`.** The same strip and segment. The segment has no radius, no shade, no lip, and no inner rule. Inside the button: padding-left `14 + (under_branch ? 24 : 0)`, padding-right 14, gap 10, the index (`cells.number`) in mono 11 px `--ef-grey0`, 18 px wide, left-aligned, a tree-local copy rather than the shared `number_cell` (which the Workspace also uses). Then the title at 13 px (`leaf_title`, unchanged play look), then the trail with the duration in mono 11 px, `--ef-grey0` at rest and `trail_tone` with a play state. A playlist item carries no number and no trailing text, so it paints the title alone. The clip (`overflow-hidden`) is no longer needed and is removed.

### D8. Removals

| What | Where | Action |
|---|---|---|
| `TreeRail`, `RailTone`, `RAIL_WIDTH_PX`, and its token test | `crates/mbv-gui/src/window/components/tree_rail.rs` | delete the file and its `mod` line in `window/components.rs` |
| `row_rails`, `rail_tone`, the rail half of the module doc | `crates/mbv-gui/src/window/components/list/host/rails.rs` | delete them |
| `SubtreeFacts`, `subtree_facts` | `list/host/rails.rs`, called in `list/viewport/shell.rs:482,590`, `list/library/tree/pinned.rs`, `list/host.rs` (`RowHost` prop, `row_body`, `field`, `flat`), `list/row.rs` (`LevelRow::subtree`) | delete them. After this change their only remaining reader would be `flat()`'s open-parent divider rule, which no row hits once the tree paints its own `Root` and `Collection`. `flat()` then always paints its divider, `field()` paints no rail, and `rails.rs` is deleted |
| `rail_tone` tests | `list/host/tests.rs` | delete them |
| Open-root rail on a tree root | `host.rs::flat` (`{rail}`) | goes with the line above |
| Group rail on a branch | `tree/branch.rs` (`TreeRail { tone: RailTone::Group }`) | delete |
| Group rail on a leaf | `tree/leaf.rs` (`row_rails(...)`) | delete |
| Tail divider on a branch | `tree/branch.rs` (`tail_border`, `ROW_DIVIDER_PX`) | delete. `host.rs::tail_border` is deleted because it has no other caller |
| Row divider between tree roots and on bands | `host.rs::flat` `border-bottom` | no longer reached by tree rows (D4, D6). Flat lists keep it |
| Well inner rule, top shade, bottom lip, radii | `tree/leaf.rs` (`well_shade`, `well_lip`, `well_radii`, `WELL_RULE_PX`, `WELL_RADIUS_PX`, `WELL_RIGHT_GAP_PX`, `separator`) | delete |
| Branch state chevron | `tree/branch.rs::state_mark`, `MARK_PX` | delete |
| Tokens | `assets/app.css` lines 193–206 | D3 |

`data-tree-well` stays on the well segment (`only/first/middle/last`) as the painted-structure hook for tests. `data-tree-rail` is not painted anywhere after this change.

### D9. Flattening happens in the projection, not at render time

**Choice: the core's neutral projection** (`shows_projection/neutral/rows.rs`, `music/neutral/tree.rs`) does not mint the season or album row of a one-child parent. It mints the grandchildren one depth under the parent instead.

**Why not render time:**

1. The window is destination-neutral by rule (crate guide, "No window file names a destination"). A render-time flatten would need the window to know that a `Branch` with one sibling is skippable, and to rewrite the series meta to an episode count it does not have.
2. Every other consumer reads the frame's rows: parent index, keys, accordion, pinned band, filter, motion, rail, and the in-view reports. If the projection skips the row, they all see one consistent tree with no special case. A render-time skip would have to be mirrored in each of them.
3. The count text (`8 episodes`, `12 tracks`) and the artist's album subtitle are projection data.

**Shows**: in `push_series`, `if let [season] = series.seasons.as_slice()`, push the series row, then the season's episodes as `Leaf` rows at depth 2. Keys are unchanged (`episode_row_id(branch, id)` carries no season). The series row's `trailing` is `child_count_segment(n, "episode")` when `season.episode_count` is `Some(n)`, else the season count (`1 season`). `expandable` is false when the one season has landed with no episode. While the series detail has not landed, `seasons` is empty and the row is the unflattened series row with the listing's `season_count`, as today. It flattens when the detail lands.

**Music**: in `artist_tree_rows`, `if let [album] = artist.albums.as_slice()`, push the artist row with `subtitle: Some(album.name)` and `trailing` = `child_count_segment(n, "track")` when `album.track_count` is `Some(n)`, else `1 album`. Then push the album's tracks at `depth + 1`. Keys are unchanged (`track_row_id`).

**Behaviour of the skipped node:**

- **Selection, Hero.** A press on the series or artist row picks it, as today (series Hero, artist page). A press on an episode picks nothing (`row_pick` → `None`, unchanged). A press on a track picks its album (`MusicListRow::Track { album }` is resolved from the projection, not from a painted album row), as today. Nothing pressed can name the skipped season or album row, so no Hero path changes. The Hero is not touched.
- **Keyboard.** Movement, Left/Right, and Enter use the painted rows and the parent index derived from depth (`tree/rows.rs::parent_index`). An episode at depth 2 has the series as its parent, so Left goes to the series. No key code changes.
- **Accordion.** `write_toggle` closes siblings of the opened key. The series' siblings are the other series of its section, as today. A saved open key of a season that is now skipped matches no row and is ignored. This is the existing rule for a stale key.
- **Play, shuffle, enqueue.** The hover controls and menu on the series or artist row act on the series or the artist's albums, which is the same content as the one season or album. Episode and track rows keep their own `Play`/`Enqueue`.
- **Loads.**
  - Shows: opening a single-season series must also load that season's episodes. `pump_shows_open_loads` (`shows_open_loads.rs`) treats each reported open series whose cached detail holds exactly one season as if that `(series_id, season_id)` were reported. The check runs after the detail lands, because the pump runs again on each landing (`SeriesContentChanged`), so no window report is needed. The same single-season rule is added to `resolve.rs::open_rows_in_view`, so a refresh reloads that season.
  - Music: `music/resolve.rs::toggle` today acts only on an album row. It also acts on an artist row whose collection lists exactly one album with `tracks.is_none()`, and sends `OpenAlbum` for that album. `open_rows_in_view` maps such an open artist row to that album id, so a refresh reloads its tracks.
- **Pinned band.** The open path is band → series/artist. An episode is no header. A multi-season series still pins its open season (spec "A Shows season pins under its series" is unchanged).
- **Filter.** A matching episode keeps its series open (`subtree_kept`), as a matching episode keeps its season open today.

**Ambiguous cases:**

- A Music artist listed with one album in one collection and more in another is flattened per collection (the rows are per collection).
- An artist with `ArtistKey::Fallback` and one album flattens the same way. Its row has no Play control today, and that does not change.
- A Shows series under Favourites flattens the same way as under its letter (one `push_series`).
- A season named `Specials` alone counts as one season, so the series flattens.
- Audiobookshelf podcasts and books use flat lists, not the tree, so nothing to flatten (checked: `audiobooks_projection/neutral.rs` mints no `Branch`). Playlists have one level, so nothing to flatten.

### D10. The Favourites/`#` gap

`tree_rows` pushes one `Spacer` row (key `shows-spacer:letters`, depth 0) after the Favourites section and its children, and before the first letter section row. It is pushed only when a letter section follows. The walk already holds a pending spacer until the next painted row (`paint.rs`), and `Spacer` takes no press, no key, and no open fact. Its height is the tree's 12 px spacer (D2). Group boundaries get no other rule: the next band marks them.

### D11. Glossary

`CONTEXT.md`:

- *Leaf well (GUI)*: widen it to "the recessed block under an open top-level row that holds its branch rows and its leaf rows". Keep `_Avoid_: tray`.
- *Tree list*: replace "the group carries a rail at its left edge" with the surface rule (raised band, flat row, *Leaf well*), and add the one-child rule.
- *Branch swatch (GUI)*: unchanged text (it already avoids "chip").

## Facts the code corrected

Recorded after implementation (task 1.6). Each item is what the code does, where it differs from the decisions above.

**D9, Shows.** The flattened series row takes its open control from its one season: `shows_projection/neutral/rows.rs::push_series` passes `opens_to_episodes(season)` as the row's `expandable`. A series whose one season landed with no episode therefore paints no open control. It is never open, so no in-view report names it, and no load path runs for it again. Shows Refresh therefore reloads that series' detail and that season itself, in `gui_library/refresh.rs::refetch_flattened_empty_seasons`, beside the report the other open rows still use.

**D9, Music.** The flattened artist row is expandable in every state: `music/neutral/tree.rs::artist_row` sets `expandable: true` for the one-album case as well. An open one-album artist row is therefore always reportable, and Refresh reloads its album through the in-view report alone (`music/resolve.rs::open_rows_in_view`). Music needs no direct reload path, unlike Shows.

**D2, D7 geometry.** The well segment is `TREE_BRANCH_ROW_HEIGHT` or `TREE_LEAF_ROW_HEIGHT` (30) plus 4 px on a run's last row only (`WellEdge::Last` and `Only`), which is the well fill under the row's line. The strip's bottom padding is `WELL_GAP_BOTTOM_PX - 4`. The gap above a run's first row is the strip's own `--ef-bg0` top padding. `tree/branch.rs` and `tree/leaf.rs` both do this.

**D7, branch facts line.** The facts line cuts with an ellipsis and takes at most 50% of the row: it is a `Truncate` with `flex-shrink: 1; min-width: 0; max-width: 50%` (`tree/branch.rs::FACTS_FLEX_CSS`). The title keeps the other half.

**D4, band fill.** The band's fill sits on the row button, not on the box under it. The 2 px gap above the band is the button's `border-top` in `--ef-bg0`, so the shared hover veil shows over the whole band (`tree/band.rs`).

## Risks / Trade-offs

- **Row heights move scroll positions.** Every row offset is derived from `RowHeights` + `extra_height` (`viewport` layout, `settle_anchor`, `pinned_band_height`, `reveal`, the virtual window), so a constant change moves them together. The Shows rail anchors a band at offset 0, so its targets do not depend on height. The Music rail reveals below `pinned_band_height`, which is computed from the same layout. A saved scroll offset from an older build can land on a different row one time after the update. That is acceptable. Tests with literal heights (`tree/tests/motion.rs`, `library/rows/tests.rs`, `list_states/tests.rs`) need new values.
- **Band height vs root height.** Today `Collection` reads `root`. The new `collection` field must be added to every `RowHeights` literal, or the band takes 0 height. The compiler enforces it for struct literals.
- **The spacer row is new in a tree.** No tree minted a `Spacer` before. Keyboard movement (`role_takes_press`), `parent_index`, the accordion sibling walk, and `pinned_chain` must ignore it. They all key on press-taking or open rows, but one test in `tree/tests` covers the Favourites → `#` move.
- **Pinned well rows.** A pinned branch row that is `First` in its well paints its 4 px top padding in the band. That matches how it looks in the list, which the spec requires ("as the list shows it").
- **Animations.** The enter/leave keyframes animate the `li` height from the layout, so the new heights animate without a CSS change.
- **Single-season series before the detail lands.** The row first shows `1 season` (listing count) and flattens when the detail lands. If the user opens it before then, the open fact stays on the series key, and the episodes appear when both loads land. There is one extra round trip (detail, then season). That is the same as opening the season row by hand today.
- **The hover veil** uses an alpha colour. It is out of scope by the constraint "keep existing behaviour". If it must also be solid, that is a separate change for every list.
- **Removing `SubtreeFacts`** touches the shared list host. It is a mechanical deletion, but it spans `host.rs`, `row.rs`, `shell.rs`, `pinned.rs`, and tests. It is its own task so a failure is easy to find.

## Migration Plan

No data migration. Saved open keys of a skipped season or album are ignored, by the existing stale-key rule.

## Open Questions

None. The user decided the Music band scope, the nested-episode indent, and the well term while the proposal was written.
