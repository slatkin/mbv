# Tasks

Rules for every task. Read `crates/mbv-gui/AGENTS.md` and `design.md` first. The tasks follow
the defaults of `design.md` → Open Questions. Paths are under `crates/mbv-gui/` unless a path
starts at the repository root. `list/` means `src/window/components/list/`.
The tasks target `main` after `gui-component-architecture` merges (design, Basis); group 2
rebases first. Run `make format` after each Rust edit. Run `make checks
PKG=mbv-gui` and `make test PKG=mbv-gui` in the foreground and wait for them; never run them in
the background, never sleep, never poll. Add a test only where the task names its contract
(`design.md` D10); otherwise update only the expectations that a changed look breaks. Use no
lint suppression. Keep every file under 800 lines. Commit each group with a message that names
the group.

## 1. Terms and tokens

- [x] 1.1 In `CONTEXT.md` (repository root), add the terms *Branch swatch (GUI)* and *Leaf well
  (GUI)* with the definitions and *Avoid* lines of design D9, next to the other GUI Library
  terms. Verify: `rg -n "Branch swatch|Leaf well" CONTEXT.md` prints both terms and their
  *Avoid* lines.
- [x] 1.2 In `assets/app.css`, in the `:root` canvas block after `--canvas-tree-subtree`, add the
  new tokens of design D6 with their values and a comment that names `gui-tree-row-roles`
  design D6: `--canvas-tree-rail`, `--canvas-tree-rail-muted`, `--canvas-tree-branch-open`,
  `--canvas-tree-branch-open-picked`, `--canvas-tree-well`, `--canvas-tree-well-rule`,
  `--canvas-tree-well-shade`, `--canvas-tree-facts`, and `--canvas-tree-swatch-1` to `-5`. Do
  not change `--canvas-tree-subtree` or remove a guide token yet. Run `make gui-css`. If it
  reports the Tailwind CLI missing, stop and report that to the parent; install nothing.
  Verify: `rg -o -e "--canvas-tree-(rail|branch|well|facts|swatch)[a-z0-9-]*:" assets/app.generated.css`
  prints 13 definitions (the file is minified on one line), and `git diff --stat` shows only the two CSS files and `CONTEXT.md`.

## 2. Rebase onto the unified component model

The branch `feat/gui-tree-row-roles` holds groups 1 to 4 of the first plan, built on the old
per-destination painters. `gui-component-architecture` deletes those files, so only group 1
carries over.

- [x] 2.1 After `gui-component-architecture` merges, save the old branch as
  `backup/gui-tree-row-roles-old-painters` (`git branch`). Reset `feat/gui-tree-row-roles` to
  `main` and cherry-pick the group-1 commits (`f174e7e2f`, `5bf240564`). Resolve the `CONTEXT.md`
  and `assets/app.css` conflicts by keeping both sides. Do not cherry-pick the group-2 to
  group-4 commits. Verify: `git log --oneline main..HEAD` lists only the group-1 commits, and
  `rg -n "Branch swatch|Leaf well" CONTEXT.md` prints both terms.
- [x] 2.2 Re-run `make gui-css` and check task 1.2's count on the rebased
  `app.generated.css`. Verify: the `rg -o` command of task 1.2 prints 13 definitions.

## 3. Core: the branch facts

- [x] 3.1 In `src/gui_core/gui_library/music/neutral.rs` (`album_row`), put the album's year in
  `cells.subtitle` and its track count and total time (from `GuiMusicTrackTotal`, formatted as
  the Hero's `track_total_pills` do: `13 tracks`, `44:25`) in `cells.facts` once the album's
  total is known, and empty before. Remove the year from `cells.trailing`. Update the module
  doc table. Verify: `make checks PKG=mbv-gui` passes.
- [x] 3.2 In `src/gui_core/gui_library/shows_projection/neutral.rs` (`season_row`), put
  `N episodes` in `cells.facts` once the season's episodes have landed, and keep `subtitle`
  empty. Verify: `make checks PKG=mbv-gui` passes.
- [x] 3.3 In `src/gui_core/tests/gui_library/` (the projection suite), add the two contracts of
  design D10: an album row's subtitle is its year and its facts appear only after its total is
  known; a season row's facts appear only after its episodes land. Update any expectation that
  named the album's trailing year. Verify: `make test PKG=mbv-gui` passes.

## 4. TREE and the viewport: tree facts and heights

- [x] 4.1 In `list/row.rs`, add `pub enum WellEdge { Only, First, Middle, Last }` with
  `WellEdge::of(index, len)`, the constants `WELL_GAP_TOP_PX = 4.0` and `WELL_GAP_BOTTOM_PX =
  6.0`, `pub enum TreeRowFacts { Branch { sibling: usize }, Leaf { well: WellEdge } }`, and a
  defaulted method `fn tree_facts(&self) -> Option<TreeRowFacts>` on `RowExtra` that returns
  `None`. Doc-comment each with design D3 or D4. Verify: `make checks PKG=mbv-gui` passes.
- [x] 4.2 In `list/viewport/heights.rs`, add `RowHeights::of(self, row)` that returns the role's
  height plus the well gaps the row's `tree_facts()` carries (design D3). Replace
  `heights.height(row.role)` with it in `viewport/window.rs`, `viewport/scroll.rs`,
  `viewport/reorder.rs`, and `viewport/shell.rs`. Verify: `rg -n "heights.height\(row.role\)"
  src/window/components/list` prints nothing, and `make test PKG=mbv-gui` passes (the Queue and
  Workspace heights do not move).
- [x] 4.3 In `list/library/tree.rs`, add `TreeExtra::Branch { sibling }` and `TreeExtra::Leaf {
  well }` and implement `tree_facts()` for `TreeExtra`. In `painted()`, count the painted
  `Branch` rows under each root from 0, and after the walk set each painted `Leaf` row's
  `WellEdge` over its run (design D3: a `Field`, branch, or root row ends a run). In
  `list/library/heights.rs`, set the tree's branch height to 42 px (`TREE_BRANCH_ROW_HEIGHT`).
  If `tree.rs` passes 800 lines, move the build into `list/library/tree/paint.rs`. Verify:
  `make checks PKG=mbv-gui` passes.
- [x] 4.4 In `list/library/tree/tests.rs`, add the two contracts of design D10: the sibling
  position counts the painted branches of one root from 0, restarts under the next root, and
  re-counts under a filter; and a leaf run's edges and the row tops of a run follow the well
  gaps (one `#[case]` table for one, two, and three leaves). Update the existing height
  expectations that the 42 px branch row breaks. Verify: `make test PKG=mbv-gui` passes.

## 5. The role painters and rails

- [x] 5.1 Add `src/window/components/tree_rail.rs` (register it in `src/window/components.rs`):
  `RailTone { Open, Group }` and `#[component] TreeRail` (one `pointer-events-none absolute`
  span at x 0, full height, 3 px wide, `data-tree-rail` = `open` or `group`, fill
  `--canvas-tree-rail` or `--canvas-tree-rail-muted`); the five swatch token names as a
  `const` array and `swatch_var(sibling)` with design D4's wrap rule. Add its own tests: a
  `#[case]` table for `swatch_var` at siblings 0, 4, 5, and 9; and one assertion that every
  token name the module holds is a property in `assets/app.css` (the pattern of
  `every_ef_token_names_a_stylesheet_property`). Use the backup branch's `tree_rail.rs` for the
  constants. Verify: `make test PKG=mbv-gui` passes.
- [x] 5.2 Replace `list/host/guides.rs` with `list/host/rails.rs`: keep `SubtreeFacts` and
  `subtree_facts` (move them as they are), replace `row_guides` with `row_rails` (an open root
  that shows children paints the open rail; a branch, a leaf strip, and a `Field` row under an
  open parent paint the group rail), and drop `inset` and the guide constants. Update the
  module doc. Verify: `make checks PKG=mbv-gui` passes.
- [x] 5.3 Add `list/host/branch.rs` with `branch()` per design D1, D5, and D7: the hover host
  with `--row-fill`, the group rail, the swatch from `swatch_var`, the title and facts
  `Truncate` boxes (facts only while the row is open, joined with ` · `), the state mark
  (`ChevronRight` or `ChevronDown`, `row-hover-trail`, none when `expandable` is false),
  the open and picked fills, `aria-expanded`, the tail divider, and the hover actions. Name its
  layout constants (`SWATCH_X`, `SWATCH_PX`, `SWATCH_RADIUS_PX`, the 12 px text gap) with doc
  comments. Use the backup branch's `list_row/branch.rs` for the DOM. Verify: `make checks
  PKG=mbv-gui` passes.
- [x] 5.4 Add `list/host/leaf.rs` with `leaf()` per design D1, D3, and D7: the strip, the group
  rail, the well segment with its edge radii, top shade, bottom lip, and `overflow: hidden` on
  edge segments, the host, the 28 px button with the separator off the first row, the number
  cell, the title in `--canvas-text` (or the `RowPlay` tone), the duration or `PlayCluster`,
  the `data-tree-well` hook, and the tail divider on the strip. Name `WELL_X`,
  `WELL_RIGHT_GAP_PX`, and `WELL_RADIUS_PX` with doc comments. Use the backup branch's
  `list_row/leaf.rs` for the DOM. Verify: `make checks PKG=mbv-gui` passes.
- [x] 5.5 In `list/host.rs`, replace `nested()` with calls to `branch()` and `leaf()` for a row
  of depth 1 or more (a flat list's `Leaf` at depth 0 keeps `flat()`), paint the open rail in
  `flat()` through `row_rails`, set `SELECTED_RADIUS_PX` to 0, and remove the unused cell
  helpers (`parent_title`, `parent_trail`, and anything else only `nested()` used) from
  `list/host/cells.rs`. Keep `host.rs` under 800 lines. Verify: `make test PKG=mbv-gui` passes
  with only look expectations updated.

## 6. Retire the guides

- [x] 6.1 Delete `src/window/components/tree_guide.rs`, its module line, and every constant only
  it used. Verify: `rg -n "TreeGuide|tree_guide|row_guides|parent_guide_start" src` prints
  nothing, and `make test PKG=mbv-gui` passes.
- [x] 6.2 In `assets/app.css`, remove `--canvas-tree-guide` and `--canvas-tree-guide-nested`,
  set `--canvas-tree-subtree` to `#293136` with a comment naming design D6, and run `make
  gui-css`. Verify: `rg -n "canvas-tree-guide" assets src` prints nothing.

## 7. Docs

- [ ] 7.1 In `docs/architecture/gui-client.md`, replace the tree-row and guide text with the
  rails, the group, the branch row and its swatch, the leaf well, and the host painters that
  paint them, for the Music, Shows, and Playlists trees. Add a row to the "Blitz gaps" table: an
  inset `box-shadow` averages the corner radii and needs an alpha colour for a soft edge;
  handling: solid 1 px edge lines (design R1). Verify: `rg -n "Leaf well|averages"
  docs/architecture/gui-client.md` prints the new text, and `rg -n "indent guide" docs` prints
  nothing.
- [ ] 7.2 In `docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md`, replace
  `TreeGuide` in the shared-part list with `TreeRail`, and in
  `docs/invariants/30-shared-ui-is-never-bent-to-fit-a-consumer.md` replace any `TreeRow` or
  `TreeGuide` with the host painters. In `CONTEXT.md`, add one sentence to *Tree list* that names
  the rail, the group, the *Branch swatch*, and the *Leaf well*. Verify: `rg -n
  "TreeGuide|TreeRow\b" docs CONTEXT.md` prints nothing.

## 8. Integration gates

- [ ] 8.1 Run `make format-check`, `make checks`, `make test`, and `make check-code-file-lines`
  for the workspace. Fix each failure at its cause. Verify: all four exit 0.

## Workflow follow-up

- After group 6, the user reviews Music, then Shows, then Playlists live (`make run`) against
  the mockup (design, Verification); findings change tokens or constants first.
- Sync the delta into `openspec/specs/gui-client/spec.md` and archive the change only when the
  user approves the PR for merge, as the last commit before the merge.
