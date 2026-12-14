# Tasks

Read `design.md` before each task. Decision numbers (D1–D11) refer to it. Run `make format` after each Rust change. A unit does not need to build or pass gates unless its task says so. A task that leaves the crate red says so, and the next task expects that.

Each task has a **Look** line. It is not a gate. It records what the user checks in the live window after implementation (TV = a Shows library, Music = a Music library). No task waits for it.

## 1. Flattening in the projection (D9)

- [x] 1.1 In `crates/mbv-gui/src/gui_core/gui_library/shows_projection/neutral/rows.rs::push_series`, mint a series with exactly one season as the series row and then that season's episode `Leaf` rows at depth 2, with no season row. The series `trailing` is `N episodes` when the season's `episode_count` is known, else `1 season`. The series is not expandable when its one season has landed with no episode. Extend `shows_projection/neutral/tests.rs`: one `#[case]` table over one-season (episodes at depth 2, `8 episodes`), one-season unknown count (`1 season`), and two-season (season rows unchanged). Verify with `make test PKG=mbv-gui`.
  - **Look:** TV: a single-season show reads `N episodes` and opens straight to its episodes. Andor-style multi-season shows still show their season rows.
- [x] 1.2 In `shows_projection/neutral/rows.rs::tree_rows`, push one `Spacer` row (key `shows-spacer:letters`, depth 0) after the Favourites section's rows, and only when at least one letter section follows. Add the case to the same tests file. Verify with `make test PKG=mbv-gui`.
  - **Look:** TV: a gap shows between FAVOURITES and `#`, and no gap when the library has no series.
- [x] 1.3 In `crates/mbv-gui/src/gui_core/gui_library/shows_open_loads.rs::pump_shows_open_loads`, treat each reported open series whose cached detail holds exactly one season as if its `(series_id, season_id)` were reported. In `shows_projection/resolve.rs::open_rows_in_view`, add that season for a painted open series that has one season. Add one test in the existing Shows open-loads tests: a report naming only a one-season series starts that season's episode load after the detail lands. Verify with `make test PKG=mbv-gui`.
  - **Look:** TV: opening a never-opened single-season show fills in its episodes without a second click.
- [x] 1.4 In `crates/mbv-gui/src/gui_core/gui_library/music/neutral/tree.rs::artist_tree_rows`, mint an artist with exactly one album as the artist row with `subtitle` = album name and `trailing` = `N tracks` when `track_count` is known, else `1 album`. Then mint that album's track rows at `depth + 1`, with no album row. Extend `music/neutral/tests.rs` with one `#[case]` table (one album with a known count, one album with an unknown count, two albums unchanged). Verify with `make test PKG=mbv-gui`.
  - **Look:** Music: a single-album artist shows the album title under the name and `N tracks`, and opens straight to the tracks.
- [x] 1.5 In `music/resolve.rs`, make `toggle` send `OpenAlbum` for an opened artist row whose collection lists exactly one album with no loaded tracklist. Make `open_rows_in_view` map such an open artist row to that album id. Add one test per mapping in the Music resolve tests. Verify with `make test PKG=mbv-gui`.
  - **Look:** Music: opening a single-album artist whose tracks never loaded shows them when they arrive, and Refresh reloads them.
- [ ] 1.6 Update `openspec/changes/tree-list-visual-hierarchy/` only if the code shows a fact the design got wrong, and record that fact in design.md. Then commit group 1.

## 2. Heights and tokens (D2, D3)

- [x] 2.1 Add `collection: f32` to `RowHeights` (`crates/mbv-gui/src/window/components/list/viewport/heights.rs`): `uniform` sets it, and `height()` maps `Collection` to it. Set it equal to `root` in every struct literal (`list/library/heights.rs`, `list/workspace/heights.rs`, `list/snapcast/heights.rs`, `window/list_states/tests.rs`). Verify with `make checks PKG=mbv-gui`.
  - **Look:** none (no visible change yet).
- [x] 2.2 In `list/library/heights.rs::library_heights`, give the `Tree` shape `root: 44`, `collection: 32`, `branch: 30`, `leaf: 30`, `spacer: 12`, as named constants in `list/library/tree/geometry.rs` (`TREE_ROOT_ROW_HEIGHT`, `TREE_BAND_ROW_HEIGHT`, `TREE_BRANCH_ROW_HEIGHT`, `TREE_LEAF_ROW_HEIGHT`, `TREE_SPACER_HEIGHT`). The `Flat` shape keeps its values. Set `WELL_GAP_TOP_PX = 4` and `WELL_GAP_BOTTOM_PX = 8` in `list/row.rs`. Update the literal heights in `library/tree/tests/motion.rs`, `library/rows/tests.rs`, and any other test that fails on the new values. Verify with `make test PKG=mbv-gui`.
  - **Look:** TV and Music: rows are shorter, and the painters are not changed yet. Scrolling, the letter rail, and the pinned band still land on the right rows.
- [x] 2.3 In `crates/mbv-gui/assets/app.css`: update the `--ef-*` block comment to say that the tree lists read these tokens too. Set the global `--list-row-fill-nested` to `var(--ef-bg-dim)`. Remove `--canvas-tree-subtree`, `--canvas-tree-well`, `--canvas-tree-well-rule`, `--canvas-tree-well-shade`, and `--canvas-tree-facts`. Keep `--canvas-tree-rail` until task 4.1 and `--canvas-tree-rail-muted` always (Snapcast). Replace each Rust reader of a removed token (`branch.rs` facts tone → `--ef-grey0`; `leaf.rs` `tree-well`, `tree-well-rule`, `tree-well-shade`) with the D3 token, or delete it where D8 deletes that code. Add `TREE_TOKENS` (D3) in `list/library/view.rs` and apply it in `LibraryTreeView`'s root style after `LIST_TOKENS`. Verify with `make checks PKG=mbv-gui`.
  - **Look:** TV and Music: the selected row fill is `bg2`, and nested rows sit on the darker `bg_dim` fill.
- [x] 2.4 Commit group 2.

## 3. Painters (D1, D4–D7)

- [x] 3.1 Extend `TreeExtra::Item` in `list/library/tree.rs` with `inset: WellInset { Banded, Top }` and `under_branch: bool`. In `list/library/tree/paint.rs`, set `well` on every `Branch` row and every `Leaf` at depth ≥ 1. A run ends at any non-well row, not on a depth change. Set `inset` from the last painted `Root` (`Banded` when its depth ≥ 1). Set `under_branch` when the nearest painted row at `depth - 1` is a `Branch`. Update `tree/tests.rs` well-run assertions, and add one test: an open season's episodes share the season's well run (`first … last` spans season and episodes). Verify with `make test PKG=mbv-gui`.
  - **Look:** none (facts only).
- [x] 3.2 Add `tree/band.rs` (D4) and route `GuiRowRole::Collection` to it in `TreeExtra::paint_row`. Add one painted-structure test in `tree/tests/collection.rs`: an open band paints the down chevron before the upper-cased label, the count follows the label, and the band paints no rail and no divider. Verify with `make test PKG=mbv-gui`, then `make gui-css` if a new class was added.
  - **Look:** TV: RECENT / UPCOMING / FAVOURITES / # / A… are raised mono bands, with the chevron on the left and the count right after the label. The open one is green. Music: collection rows look the same. Letter headings inside a collection are unchanged.
- [x] 3.3 Add `tree_row_thumb` (58 × 32) to `list/host/thumb.rs`, make `toggle_hover_end` in `list/host.rs` `pub(super)`, add `tree/root.rs` (D6), and route `GuiRowRole::Root` to it. Add one painted-structure test in `tree/tests.rs`: a banded root paints 30 px left padding, a depth-0 root 14 px, and neither paints a divider. Verify with `make test PKG=mbv-gui`.
  - **Look:** TV: shows sit indented under their band, with no line between them, the meta in grey at the right, and the selected show in `bg2`. Recent items keep their played or resume marks. Music: artists are indented the same way. Playlists screen: playlist rows have no lines.
- [x] 3.4 Rewrite `tree/branch.rs` (D7): the strip and well segment, the 14 px swatch, title and facts on one line, no state chevron, no rail, no tail divider. `SWATCH_PX` becomes 14 in `tree/geometry.rs`. Update the branch assertions in `tree/tests.rs`. Verify with `make test PKG=mbv-gui`.
  - **Look:** TV: a multi-season show's seasons are 30 px rows in the dark well, with coloured swatches and `12 episodes` at the right. Music: a multi-album artist's albums are shown the same way.
- [x] 3.5 Rewrite `tree/leaf.rs` (D7): the strip and segment with no radius, shade, lip, or rule; a tree-local mono index; the 24 px indent when `under_branch`. Update the leaf and well assertions in `tree/tests.rs`. Add one test: a leaf under a branch is indented, and a leaf directly under a root is not. Verify with `make test PKG=mbv-gui`.
  - **Look:** TV: the episodes of a single-season show sit in the well with index and duration. The episodes of an open season are indented under the season title, in the same well. Music: tracks look the same. Playlists: items sit in the well.
- [x] 3.6 Commit group 3.

## 4. Removals (D8)

- [x] 4.1 Delete `crates/mbv-gui/src/window/components/tree_rail.rs` and its `pub mod tree_rail;` line in `window/components.rs`. Delete `row_rails` and `rail_tone` and their tests in `list/host/tests.rs`. Remove the `{rail}` part from `host.rs::flat` and `host.rs::field`. Remove `--canvas-tree-rail` from `app.css`. Verify with `make checks PKG=mbv-gui`.
  - **Look:** TV and Music: no vertical bar shows on an open band, an open show or artist, or a season, album, or episode row, also in the pinned band.
- [x] 4.2 Delete `SubtreeFacts`, `subtree_facts`, `tail_border`, and `list/host/rails.rs`. Remove the `subtree` prop or field from `RowHost`, `row_body`, `LevelRow`, `list/viewport/shell.rs` (both call sites), and `list/library/tree/pinned.rs`. `flat()` always paints its divider. Remove orphaned imports and tests. Verify with `make checks PKG=mbv-gui` and `make test PKG=mbv-gui`.
  - **Look:** flat Library lists (for example Movies) still have their row dividers. The trees have none.
- [x] 4.3 Commit group 4.

## 5. Docs (D11)

- [ ] 5.1 Update `CONTEXT.md`: widen *Leaf well (GUI)* to hold branch and leaf rows under an open top-level row. Replace the rail sentence in *Tree list* with the surface rule, and add the one-child rule. Update `crates/mbv-gui/AGENTS.md` and `docs/architecture/gui-client.md` wherever they describe the tree rail or the well's lines. Run `make docs-links`. Verify that it passes.
  - **Look:** none.
- [ ] 5.2 Commit group 5.

## 6. Integration

- [ ] 6.1 Run `make format-check`, `make checks`, and `make test`. Each passes, and the `make test` run stays inside the nextest `global-timeout`.
  - **Look:** TV end to end: open A, open a single-season show (episodes directly), open a two-season show (the first closes, the seasons show in the well), open a season (episodes indented in the same well), scroll so the band and show pin, press a rail letter. Music end to end: open a collection, a single-album artist, then a multi-album artist and one album. Playlists: open a playlist and rename it (the draft row still shows).

## Workflow follow-up

- Sync the `gui-tree-navigation` delta and archive only when the user approves the PR for merge (AGENTS.md workflow rule 5).
