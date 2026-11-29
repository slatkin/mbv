# Design

## Context

See `proposal.md` for the why, and `specs/gui-client/spec.md` for the behaviour. The look source
is the brief `~/mbv-tree-rows-brief.pdf` and its one mockup image (an 840 × 2200 screenshot at
about 2 image px per CSS px).

**Basis.** This design targets `main` after `gui-component-architecture` merges (its design D1 to
D4, D10, D11). That change replaced the per-destination tree painters with one TREE level over
LIST BASE. Every path below is under `crates/mbv-gui/src/window/components/list/` unless it says
otherwise. The first version of this design (2026-11-27) targeted the old `list_row/` parts and
`window/library/list.rs` row builders; those files no longer exist.

### How the trees paint now

- The core mints neutral rows (`GuiListRowFrame`: `key`, `role` = `Root | Branch | Leaf | Heading |
  Spacer | Field`, `depth`, `cells`, `play`, `art`, `expandable`, `hover_actions`) in
  `gui_core/gui_library/music/neutral.rs`, `shows_projection/neutral.rs`, and the Playlists
  projection.
- `library/tree.rs` (TREE) picks the painted rows: `painted()` walks the frame under the open set,
  the filter, and the rename draft, and builds `ListRow<GuiRowKey, TreeExtra>`.
- `viewport/` cuts the virtual window. It takes every row's height from `RowHeights`, one
  number per role (`library/heights.rs`: root 56, branch 30, leaf 28 in a tree).
- `host.rs` (`RowHost`) paints each row by role: `flat()` for depth 0, `nested()` for a branch
  or a leaf. `host/guides.rs` paints the indent guides and derives `SubtreeFacts` (`tail`,
  `shows_children`) from the rows' depths. `components/tree_guide.rs` is the guide part.
- Fills are tokens: `--list-row-fill` (root), `--list-row-fill-nested` (= `--canvas-tree-subtree`),
  `--list-row-fill-selected`, `--list-row-divider`.

### Inventory: every list in the GUI, and which ones are trees

| List | Level and source | Depth | Level → role | Notes |
| --- | --- | --- | --- | --- |
| Music (Library, Music destination) | TREE over LIBRARY LIST; frame from `music/neutral.rs` | 3 | artist → root, album → branch, track → leaf | Virtual. Letter headings sit between artists. |
| Shows, All view (TV) | TREE; frame from `shows_projection/neutral.rs` | 3 | series → root, season → branch, episode → leaf | A series or a season can be non-expandable (`expandable: false`). Episodes carry a play state. A season carries no year. |
| Playlists screen | TREE inside the Playlists screen composite | 2 | playlist → root, item → leaf | Virtual since the refactor. The core holds one open playlist at a time. The rename `Field` row sits inside the open playlist's group. An item carries a title only. |

Lists that do not expand, and so stay out of scope (brief §3, "a list that cannot expand at all"):

- Shows New and Upcoming views, Home, plain Emby libraries (Movies, mixed, folders, boxsets),
  Favourites, Audiobooks, Podcasts, Feeds (YouTube included): FLAT lists. A collection row plays
  by the folder-play rule and never expands.
- The Hero tracklist and Workspace tables (WORKSPACE), the Queue (QUEUE; its fold is not a tree),
  Settings.

No tree is deeper than 3 levels. The depth-4+ rule of brief §3 has no list to apply to, so this
design does not build for it.

### Where the brief and the code disagree

1. **The tree lists.** The brief lists Music, Movies, TV, YouTube, Podcasts, Audiobooks, and Feeds.
   Only Music, Shows All, and Playlists expand in the GUI.
2. **One host, not three painters.** The rows already share one painter. The brief's role names
   are already the row roles (`Root`, `Branch`, `Leaf`). This change reshapes `flat()` and
   `nested()` in the host and the guide part by role; it does not unify bespoke painters.
3. **"Recessed" root rows.** A root row is a solid `--canvas-library-column` fill (#272e33) on the
   list column's `--canvas-library-panel` (#2d353b), with a solid 1 px `--canvas-border` line
   under it. No shadow paints anywhere in the trees. So "the same technique" is a darker solid
   fill plus solid 1 px lines — the brief's own fallback (D3).
4. **The mockup hex values are not in the code.** The mockup uses a neutral palette (#262d2e,
   #1e2425 …). D6 maps each value by its role and its step from its neighbours.
5. **The swatch colours are in use.** The five swatch hexes equal five live canvas tokens
   (destructive, source/date, owner/role, secondary, partial/count). They are not "colours the
   app does not use elsewhere".
6. **Names.** `CONTEXT.md` reserves "Tray" for the desktop status icon and lists "chip" as an
   *Avoid* word for *Fact pill*.
7. **Guides and chevrons.** The spec requires indent guides; the mockup has none. The
   `gui-tree-double-click` decision removed every open-or-closed glyph from tree rows; the mockup
   adds one. The hover Expand control uses `ChevronDown` to mean "press to open"; the mockup uses
   a down chevron to mean "is open".
8. **Open and picked overlap.** A double-click's first click presses the row, and a press picks
   it (the Hero shows it). So the album the user just opened is nearly always the picked one.
9. **Transparency in states.** The pointer look on every control is a translucent veil
   (`--canvas-hover-veil`, 14 % `color-mix`), and a parent row's year paints at
   `--canvas-type-repeat-opacity` (0.65).
10. **Leaf title tone.** A leaf with no play state paints its title in `--canvas-muted`
    (`cells::title` level tone); the mockup's leaf title sits close to the branch title.
11. **Missing facts.** A Shows season carries no year and no total time. A Playlists item carries
    no number and no runtime. A Music album carries `total` (count and time) in the core
    (`GuiMusicTrackTotal`), but the neutral album row does not carry it: the Hero's pills do.
12. **Keyboard focus.** GUI lists have no cursor and no row focus. "Focus" in the brief's API is
    the hover state.
13. **Heights.** The leaf row is 28 px. The branch row is 30 px today; the brief asks 42.
14. **Heights are per role.** `RowHeights` gives one height per role. The leaf well's top and
    bottom gaps differ by the leaf's place in its run, so the row's height needs one more fact
    (D3).
15. **Facts the window owns.** The open set and the `/` filter are window state. A branch row's
    sibling position and a leaf's place in its well follow the painted rows, so the core cannot
    mint them (D4).

### Constraints that shape the approach

- The viewport paints one row at a time through the virtual window, and a painter does not see
  its neighbours. A group fill, a rail, and a well cannot be one container box: each row paints
  its own segment, and segments of adjacent rows meet. The guides already work this way.
- The viewport derives every row's top from its height. Any gap above or below the well must be
  part of a row's height, or the scroll, the reveal, and the rail jump go wrong.
- A base takes data and never an `Element` (`gui-component-architecture` D2). The role painters
  are private functions of the host, fed by `ListRow`, `RowState`, and tree facts.
- `Truncate` (`truncate.rs`) cuts one text in one style. It cannot cut a line of typed segments.
- Files stay under 800 lines. `list/host.rs` is 559 lines and `list/library/tree.rs` is 724: the
  new painters go in their own files (`host/branch.rs`, `host/leaf.rs`, `host/rails.rs`).

## Goals / Non-Goals

**Goals:**

- One painter per role (root, branch, leaf) in the one row host, and one rail part, so a look
  fix lands in all three trees.
- The look survives the virtual list: whole under any scroll, stable swatch colours.
- Every surface and every state paints a solid canvas token.
- A live review of Music first, then the other two trees, after the one code pass.

**Non-Goals:**

- Any behaviour change (press, double-click, Enter, hover controls, Expand all, Collapse all,
  filter, refresh, pointer target, letter rail, sort, fetch, open state).
- Artwork for branch rows; the Hero, Workspace tables, Queue, player panel; the TUI.
- A depth-4 tree; making a flat list expand.

## Decisions

### D1. Role painters in the host, one rail part

| Role | Painter | File |
| --- | --- | --- |
| Root | `flat()` (unchanged name), plus the open rail | `host.rs` |
| Branch | `branch()` (new; replaces the branch half of `nested()`) | `host/branch.rs` |
| Leaf | `leaf()` (new; replaces the leaf half of `nested()`) | `host/leaf.rs` |
| Rails and segments | `TreeRail`, `rails` (replace `TreeGuide` and `guides.rs`) | `components/tree_rail.rs`, `host/rails.rs` |

The role is `ListRow::role`, so no `role` prop exists. Depth is fixed by the role, so no `depth`
prop exists. Focus is CSS hover. A flat list's `Leaf` at depth 0 keeps `flat()`. The painters
take `&ListRow`, `RowState`, the tree facts of D4, and the row's `RowHandlers` and hover
actions, as `nested()` takes today. They take no `Element` prop.

```rust
// tree_rail.rs
pub enum RailTone { Open, Group }                  // the bright root rail, the muted group rail
#[component] pub fn TreeRail(props: TreeRailProps) -> Element   // one absolute 3 px span
pub fn swatch_var(sibling: usize) -> String        // D4

// list/row.rs: the level's tree facts, read by the host and the viewport
pub enum TreeRowFacts {
    Branch { sibling: usize },
    Leaf { well: WellEdge },
}
pub enum WellEdge { Only, First, Middle, Last }    // D3
// RowExtra gains one defaulted method, `fn tree_facts(&self) -> Option<TreeRowFacts>`.
```

`SubtreeFacts` (`tail`, `shows_children`) stays in the shell. `row_guides` becomes `row_rails`.
`SELECTED_RADIUS_PX` becomes 0 at every level.

*Alternative rejected:* props structs `BranchRowProps` and `LeafRowProps` as the first version
had. The host is the one component; a second public part per role would reopen the
consumer-composition door that invariant 38 closes.

*Alternative rejected:* painting the branch and leaf rows through `RowPainter::paint_row` in
`tree.rs`. That seam is for a level whose rows keep their own cells (the Queue, the Workspace
table). A tree's rows share the host's hover host, handlers, play marks, and fills, and only
their shape differs.

### D2. Per-row segments paint the group

Each row of a group paints its own segment, as the guides did:

- **Root (open, shows children):** a `TreeRail { tone: Open }` span at x 0, full row height.
- **Branch:** the group fill (`--list-row-fill-nested`, retuned) as its row fill, and a
  `TreeRail { tone: Group }` span at x 0.
- **Leaf:** an outer strip in the group fill with a `TreeRail { tone: Group }` span; the well
  segment sits inside the strip (D3).
- **Rename field (Playlists `Field` row):** the group fill and a `Group` rail, as a leaf strip
  has. It paints outside the well.

The group's last row paints the root's 1 px `--list-row-divider` at its bottom, through the
existing `SubtreeFacts::tail`. Segments meet because every row's height is a whole number of
pixels and rows have no margins.

*Why:* the viewport paints only the rows in view, so a container would need the group's height
and the scroll window. Per-row segments need only the row's own facts.

### D3. The leaf well: segments, edges, and solid depth cues

`WellEdge::of(index, len)` names a leaf's place in its run: `Only`, `First`, `Middle`, `Last`.
A run is the painted `Leaf` rows of depth 1 or more that follow each other under one parent; a
`Field` row, a branch row, or a root row ends a run. `painted()` in `tree.rs` sets the edge on
each painted leaf in one pass after the walk (D4).

The well's gaps are part of the row's height: 4 px above a `First` or `Only` leaf and 6 px below
a `Last` or `Only` leaf. One helper, `RowHeights::of(row)`, returns the role's height plus the
gaps that the row's `tree_facts()` carries. The viewport reads a row's height through it in
every place it reads `heights.height(row.role)` today (`viewport/window.rs`, `scroll.rs`,
`reorder.rs`), so the tops, the list's height, the scroll, the reveal, and the reorder boxes all
hold the gaps. A level with no tree facts (the Queue, the Workspace table, a flat list) gets the
role's height, as now.

A leaf row paints this DOM (two boxes more than `nested()` paints today):

```text
div  strip     group fill, `relative`, the row's full height, padding: gap-top, WELL_RIGHT_GAP,
               gap-bottom, WELL_X; the tail divider when `tail`
  span         TreeRail { Group }
  div  segment well fill; First/Only: top radii, 1 px top shade; Last/Only: bottom radii, 1 px
               bottom lip; First/Last/Only: `overflow: hidden` (clips the fill to the corners)
    div  host  `row-hover-host`, `--row-fill`: the well fill, or the selection fill
      button   28 px; Middle/Last: 1 px top separator (`border-box`, inside the 28 px)
      RowHoverActions
```

The inner shadow of the brief is not built as `box-shadow` (Risk R1). The depth cue is the root
rows' own technique: solid fills and solid 1 px lines — a darker line on the well's top edge
(`--canvas-tree-well-shade`) and the root divider's lighter line on its bottom edge
(`--canvas-border`).

In the depth-2 tree (Playlists) the same `leaf()` paints; the well sits under the open root.

### D4. Branch swatch and well edge come from the tree build

`painted()` in `tree.rs` knows the painted rows, the filter, and the open set, and the core does
not (Context 15). It counts the painted `Branch` rows under each root from 0 and stores the
count as `sibling`, and it sets each leaf's `WellEdge`. Both ride in `TreeExtra` (new variants
`Branch { sibling }` and `Leaf { well }`), and `TreeExtra::tree_facts()` returns them to the
host and the viewport. The count is over the painted siblings, so a filter can re-colour rows
(brief §5 accepts this) and two adjacent rows never share a colour. The rows are cached
(`use_list_rows`) and the viewport reads them as they are, so a scroll never changes the count.

`swatch_var(sibling)` names one of five tokens, `--canvas-tree-swatch-1` … `-5`. Default rule
(Open Question 1): `1 + sibling % 5` for the first pass, then the cycle restarts at blue —
indices 5, 6, 7, 8 → swatches 2, 3, 4, 5, then 2 again — so orange is never followed by red.

The swatch is a 28 × 28 px span with a 4 px radius and the token as its fill. It carries the
`data-tree-swatch` hook with the swatch number. It loads nothing.

### D5. The branch row's content

Height 42 px (`TREE_BRANCH_ROW_HEIGHT` in `library/heights.rs`). Left to right: the rail, the swatch at
`SWATCH_X`, a text column (title over facts), the state mark.

- Title: sans 14 px (`TREE_ROW_FONT_PX`), `Truncate`; tone and weight in D7.
- Facts: one mono 11 px line in one tone, `Truncate`, no repeat opacity. The core mints the
  parts: `cells.subtitle` holds the year (a Music album) and is empty on a Shows season;
  `cells.facts` holds the count and total time once they are known (`13 tracks`, `44:25` for an
  album from `GuiMusicTrackTotal`; `N episodes` for a season whose episodes have landed). The
  host paints the subtitle always, and appends the facts only while the row is open, joined with
  ` · ` into one string. An empty line paints no box and the title centres. The album's year
  leaves `cells.trailing`; the state mark takes the trailing end.
- State mark (Open Question 4 default): Lucide `ChevronRight` (closed) or `ChevronDown` (open),
  14 px, `pointer-events-none`, carrying the `row-hover-trail` class so it hides with the trail
  while the hover controls show. A branch with `expandable: false` paints no mark.

### D6. Theme tokens

All tokens live in the GUI-local `:root` canvas block of `crates/mbv-gui/assets/app.css`, next to
the tree tokens of `gui-tree-indent-guides`, each with a comment naming this change. Rust names
them through `canvas_var` only; the swatch names are a `const` array in `tree_rail.rs`.
`make gui-css` regenerates `app.generated.css`. Group 1 of the tasks added them already.
`gui-component-architecture` D10 says a level sets only a list token's value at its root: the
host's role painters read the `--canvas-tree-*` tokens below for the shapes the list tokens do
not name (rail, well, swatch, open branch), and the group fill reaches the host through the
existing `--list-row-fill-nested`.

New values are derived from the code's own fills with the mockup's step ratios, so the steps the
mockup shows survive on the code's palette:

| Brief element | Mockup | Token | Value | Status |
| --- | --- | --- | --- | --- |
| Panel background | #262d2e | `--canvas-library-panel` | #2d353b | existing, unchanged |
| Root row background | #1e2425 | `--canvas-library-column` (`--list-row-fill`) | #272e33 | existing, unchanged |
| Root row divider (the recess line) | — | `--canvas-border` (`--list-row-divider`) | #3d484d | existing, unchanged |
| Expanded-root rail, 3 px | #9dc37b | `--canvas-tree-rail` | `var(--canvas-accent)` (#a7c080, Everforest green) | new name, alias |
| Branch group background | #212829 | `--canvas-tree-subtree` (`--list-row-fill-nested`) | #293136 (was #313940): 5/8 of the way from panel to root, the mockup's step | existing concept, new value |
| Branch group rail, 3 px | #596e4e | `--canvas-tree-rail-muted` | #627157: 45 % accent over the group, the mockup's ratio | new literal |
| Open branch background | #2d3731 | `--canvas-tree-branch-open` | #363f3d: 10 % accent over the group, the mockup's ratio | new literal |
| Open and picked branch | — | `--canvas-tree-branch-open-picked` | #404c4a: 10 % accent over `--canvas-library-raise` | new literal (Open Question 6) |
| Picked row, any role | — | `--canvas-library-raise` (`--list-row-fill-selected`) | #343f44 | existing, unchanged |
| Leaf well background, 6 px radius | #141819 | `--canvas-tree-well` | `var(--canvas-dim)` (#1e2326, Everforest bg_dim: the root fill minus the mockup's step) | new name, alias |
| Leaf row separator, 1 px | #1a1e1f | `--canvas-tree-well-rule` | #24292c: the well plus the mockup's step | new literal |
| Well top edge (shadow fallback) | — | `--canvas-tree-well-shade` | #15191b (the darkest palette value, equal to `--ef-player` but independent) | new literal |
| Well bottom edge (shadow fallback) | — | `--canvas-border` | #3d484d | existing (the root rows' line) |
| Branch title | #c6cecc | `--canvas-text` | #d3c6aa | existing |
| Open branch title, weight 500 | #eef2ee | `--canvas-heading` | #e9e1cc | existing |
| Branch facts line, mono 11 px | #7fb39a | `--canvas-tree-facts` | `var(--canvas-type-date)` (#7fbbb3) | new name, alias (Open Question 8) |
| Branch state mark, closed | — | `--canvas-muted` | #9da9a0 | existing |
| Branch state mark, open | — | `--canvas-tree-rail` | as above | new (above) |
| Leaf index | #66716f | `--canvas-ordinal` | #7f897d | existing, unchanged |
| Leaf title (no play state) | #bcc4c2 | `--canvas-text` | #d3c6aa (was `--canvas-muted`) | existing (Open Question 9) |
| Leaf duration | #8c9894 | `--canvas-muted` | #9da9a0 | existing, unchanged |
| Swatch 1 red | #e67e80 | `--canvas-tree-swatch-1` | #e67e80 | new literal |
| Swatch 2 blue | #7fbbb3 | `--canvas-tree-swatch-2` | #7fbbb3 | new literal |
| Swatch 3 yellow | #dbbc7f | `--canvas-tree-swatch-3` | #dbbc7f | new literal |
| Swatch 4 purple | #d699b6 | `--canvas-tree-swatch-4` | #d699b6 | new literal |
| Swatch 5 orange | #e69875 | `--canvas-tree-swatch-5` | #e69875 | new literal |

The swatch tokens and the rail and well-edge tokens are literals, not aliases of the
destructive, date, role, secondary, partial, or player tokens: they are separate concepts that
must move alone (invariant 7). The rail and the well alias the Everforest palette tier
(`--canvas-accent`, `--canvas-dim`), as `--canvas-tree-guide-nested` aliased `--canvas-insertion`.

Retired at the end (D8): `--canvas-tree-guide`, `--canvas-tree-guide-nested`.

Every value is opaque. No token uses `rgba`, `color-mix`, or `opacity`.

### D7. States per role

Fill precedence on a row: selection, then open, then the role's rest fill. Every fill is solid.

| State | Root | Branch | Leaf |
| --- | --- | --- | --- |
| Rest | `--list-row-fill` + divider (as today) | group fill, title `--canvas-text` 400 | well fill, title `--canvas-text`, mono 13 px 500 |
| Open | open rail on the left edge; no divider while it shows child rows | `--canvas-tree-branch-open`, title `--canvas-heading` 500, down mark in rail tone | — |
| Picked (the Hero's item; "selected") | `--list-row-fill-selected` (as today) | closed: `--list-row-fill-selected`; open: `--canvas-tree-branch-open-picked` | `--list-row-fill-selected`, square, clipped by the well corners |
| Hover / "keyboard focus" (the pointer target) | the shared veil and the hover controls (as today) | as root; the state mark hides with the trail | as root; the duration and play mark hide |
| Played / unplayed | no tree root carries a play state | no branch carries one | Shows episodes keep `PlayCluster` and the `RowPlay` tones; tracks and playlist items carry none |
| Now playing | no tree row shows it today; this change adds none (Queue scope) | — | — |

The selection radius of a nested row becomes 0 (D1): a leaf's selection fills the well width and
the well's corners clip it; a branch's fills its row.

### D8. Migration: one pass in the host, then a live review per tree

1. Terms and tokens (done on the branch; re-verify after the rebase).
2. Rebase onto `main` after `gui-component-architecture` merges. Keep the group-1 commits; drop
   the rest and rebuild them (the branch's `tree_rail.rs`, `branch.rs`, and `leaf.rs` are a
   reference for the constants and the DOM, not a base).
3. Core: the branch rows mint `subtitle` and `facts` (D5).
4. TREE and the viewport: `TreeRowFacts`, `WellEdge`, the sibling count, `RowHeights::of`, the
   42 px branch row.
5. Host: `branch()`, `leaf()`, `rails`, the open root rail, the radius, the tokens. All three
   trees change in this step, because they share the host.
6. Delete `tree_guide.rs`, `host/guides.rs`, the guide constants, and the two guide tokens;
   update the docs.
7. The user reviews Music, then Shows, then Playlists, live (Verification). A finding changes a
   token or a constant, not a tree.

There is no mixed look between steps: the host paints the old guides until step 5 and the new
look after it. The rebuilt code cannot ship half a tree.

### D9. Names

`CONTEXT.md` gains two GUI terms, each with an *Avoid* line (group 1 added them). The *Tree
list* entry gains one sentence that names the rail, the group, the swatch, and the well:

- *Branch swatch (GUI)*: the flat colour square on a branch row that tells it apart from its
  siblings. It carries no meaning and no artwork. *Avoid*: chip, colour chip, tag.
- *Leaf well (GUI)*: the recessed block that holds the leaf rows of one open parent in a GUI
  tree. *Avoid*: tray (the *Tray* is the desktop status icon), card.

Code and hooks use `swatch` and `well` (`data-tree-swatch`, `data-tree-well`, `data-tree-rail`).

### D10. Tests: the contracts and their owners

A look is verified by looking (invariant 30 rule 4). The user keeps tests to functionality: keys,
identity, acts, and state. No test names a label, a hook, a cell layout, or a glyph. Tests own
mappings only:

- TREE build (`library/tree/tests.rs`): the sibling position counts the painted branch rows of
  one root from 0 and restarts under the next root; a filter that drops a branch re-counts its
  siblings; `WellEdge::of` and the run rule (a `Field`, branch, or root row ends a run).
- Heights (`viewport/heights.rs` tests or `viewport/tests.rs`): a row's height adds the well's
  gaps, and the row tops of a run add up (one `#[case]` table for one, two, and three leaves).
  Update only the expectations that the 42 px branch row breaks.
- `swatch_var` (in `tree_rail.rs`'s own tests): the wrap rule, one case table.
- The stylesheet defines every tree token the Rust names (the pattern of
  `every_ef_token_names_a_stylesheet_property`).
- Projection (`gui_core/tests/`): an album row's `subtitle` is its year and its `facts` hold the
  count and total only once loaded; a season row's `facts` hold the episode count only once
  landed.
- Existing behaviour tests (`list/host/tests.rs`, `library/tree/tests.rs`, the `gui_core`
  suites) keep their assertions. Only expectations that named a guide, an inset, a height, or
  the album's trailing year change.

`gui-component-architecture` D13 defers its own tests to its section 13; those tests are in
place by the time this change rebases. No screenshot test, no browser, no live mpv or server.

## Risks / Trade-offs

- **R1. Inset `box-shadow` (Blitz).** `blitz-paint 0.3.0-beta.4` paints inset shadows
  (`render/box_shadow.rs::draw_inset_box_shadow`) but uses the average of the four corner radii
  ("TODO draw shadows with matching individual radii"), so a well segment with only its top
  corners rounded gets a wrong shape. A soft shadow also needs an alpha colour, which the
  no-transparency rule forbids, and a per-row shadow would draw a line at every row seam. →
  Solid 1 px top and bottom lines (D3). No `box-shadow` in this change. (Re-check against the
  `upgrade-dioxus-alpha4` change's Blitz version before it lands.)
- **R2. Rounded clipping (Blitz).** `overflow: hidden` clips to the padding-box path, and that
  path follows each corner's own radius (`render.rs` clip layer, `kurbo_css/css_box.rs::shape`).
  So the first and last segments clip the selection fill and the hover cover to the well's
  corners. → If a clip misbehaves live, give the host and the hover cover the same corner radii
  instead of clipping, and drop `overflow: hidden`.
- **R3. Corner arcs with mixed border widths (Blitz).** blitz-paint splits a rounded corner's
  arc by border width; a 1 px top line next to 0 px sides can draw a tapered corner, and a
  zero-width rounded border once made NaN paths (the `border-color: transparent` rule in
  `app.css` covers that). → If the corner looks wrong, paint the shade and the lip as 1 px
  absolute spans inside the segment instead of borders.
- **R4. Seams between segments.** At a fractional scale factor, two abutting row segments can show
  a hairline. The guides had the same exposure and showed none. → Keep every height a whole
  pixel. Fallback: a 1 px overlap from each strip into the next row.
- **R5. A barely visible group.** The group fill sits 2–5 levels per channel from the panel and
  the root fill, as in the mockup. On some displays it may not read. → The user judges it in the
  live review; the token is one value to retune.
- **R6. Typed facts cannot truncate.** `Truncate` cuts one text in one style. A facts line in
  typed colours (Open Question 8, "no") would clip with no ellipsis at narrow widths. → The
  default is one tone with `Truncate`.
- **R7. The hover veil is translucent.** It composites a 14 % veil over the row fill. It is an
  overlay, not a surface, and it is app-wide (GUI design D16), so this change keeps it (Open
  Question 7). Replacing it only in trees would give trees a second pointer look.
- **R8. Performance.** All three trees paint only rows in view. A long season costs the same as
  today per frame plus two boxes per leaf row and one swatch per branch row. No shadow, no
  opacity layer, no filter. Clip layers: at most two per well (its first and last rows). Each
  branch row measures two `Truncate` boxes instead of one. `painted()` adds one pass over the
  painted rows; it runs once per revision of the frame and the filter, not per scroll tick.
- **R9. Geometry change.** Branch rows grow from 30 to 42 px and wells add 4 + 6 px. A saved
  scroll offset lands on a different row once after the update; the reveal of the picked row and
  the rail jump read the new heights through `RowHeights::of`, so they stay correct.
- **R10. A new viewport seam.** `RowHeights::of(row)` reaches the Queue and Workspace paths too.
  → It returns the role's height when a row carries no tree facts, so those paths do not move.
- **R11. The rebase.** The branch's groups 2 to 4 touch files that `gui-component-architecture`
  deletes, so a plain rebase conflicts in every file. → Drop those commits and rebuild on the
  new level (D8); keep only the group-1 commits.

## Verification

Gates for every step: `make format`, `make checks PKG=mbv-gui`, `make test PKG=mbv-gui`, and
`make check-code-file-lines` before a push.

Behaviour (automated, existing tests that must pass with only look expectations updated):
press picks, double-click toggles, a leaf double-click plays, the hover control set per kind,
Expand all and Collapse all, the filter's auto-open and the closed override, the refresh of open
rows in view, the pointer marker on every non-heading row, the letter rail jump, and the reveal
of the picked row.

Look (the user, live, after `make run`), per tree:

- **Music:** compare an open artist with an open album against the mockup; check each swatch
  differs from its neighbour and keeps its colour while scrolling; scroll so only the middle of
  a long album is in view and see the group, the rail, and the well whole; narrow and widen the
  list column and see titles cut with an ellipsis and the well keep its right gap; hover each
  role; pick an open album and a closed one; filter so a track match opens its album; check the
  next artist after a group looks ordinary.
- **Shows:** the same, plus an open season whose episodes are still loading, a non-expandable
  series and season, played and unplayed episode marks inside the well, and the New and
  Upcoming views unchanged.
- **Playlists:** an open playlist's well directly under it with no swatches; rename a playlist
  while it is open; an empty open playlist; a long playlist for scroll speed.
- **Flat lists:** a glance at Home, a Movies library, Audiobooks, Podcasts, Feeds (one YouTube
  feed), and the Shows New view: no change.

## Migration Plan

D8 steps 3 to 6 are one commit or a small group of commits on the change's branch, after the
rebase. After step 6 the user runs `make run` and reviews the three trees; findings change tokens
or constants first. Rollback is a revert of the change's commits; no data, setting, or protocol
changes, so nothing needs a migration.

## Open Questions

The tasks follow each default. A different answer changes the named tasks before work starts.
The component refactor changes none of the questions.

1. **Swatch wrap (brief §9).** Restart the cycle at blue after the fifth sibling, so orange is
   never next to red? Default: yes (D4).
2. **Depth-2 leaf colour (brief §9).** Give depth-2 leaves (Playlists items) no per-row colour?
   Default: yes, none.
3. **Open-branch counts (brief §9).** Show the count and total only where the frame carries the
   facts — a Music album's count and total time, a Shows season's episode count with no total
   (the core carries no season total; adding one is core projection work)? Default: yes (D5).
4. **State mark.** Paint the right/down chevron on branch rows, reversing the
   `gui-tree-double-click` decision of "no open-or-closed glyph", as a mark that hides under the
   hover controls? Default: yes.
5. **Guides.** Remove the indent guides, with their three spec requirements, now that rails and
   wells show the groups? Default: yes.
6. **Open and picked.** Give an open branch that is also the Hero's item its own solid fill
   (`--canvas-tree-branch-open-picked`), so both facts show? Default: yes (D7).
7. **Hover veil.** Keep the app-wide translucent hover veil on tree rows? Default: yes (R7).
8. **Facts tone.** Paint the whole facts line in one tone, so it can end in an ellipsis, rather
   than in the typed colours (year blue, count orange, time green)? Default: yes (R6).
9. **Leaf title tone.** Paint a leaf title with no play state in `--canvas-text` (brighter than
   today's `--canvas-muted`), as the mockup and the unplayed Shows episode do? Default: yes.
10. **Names.** Use *Branch swatch* and *Leaf well* in `CONTEXT.md` and the code? Default: yes (D9).
11. **Well's left edge.** Align the well's left edge with the swatch's left edge, as the brief's
    text says? (The mockup's pixels put it a little to the right of the swatch.) Default: yes.
12. **List gutter.** Keep the 8 px left gutter of the Music and Shows lists, so the rails sit
    8 px in from the panel edge rather than flush as in the mockup? Default: yes.
13. **Scope.** Leave the TUI trees and the flat GUI lists (Movies, YouTube, Podcasts,
    Audiobooks, Feeds, Home) as they are? Default: yes.
