# Tasks

Rules for every task. Read only the files a task names; if you need more, stop and report. Paths are under
`crates/mbv-gui/src/window/` unless stated; `list/` means `components/list/`. Run `make format`
after each Rust edit. Run `make checks PKG=mbv-gui` and `make test PKG=mbv-gui` in the foreground and
wait; never in the background, never sleep, never poll. Use no lint suppression. Keep every file under
800 lines. One lettered part per worker, under 15 minutes. Commit each part with a message that names it.

## 1. One derive step (finding 3, 5)

- [x] 1.1a In `list/library/tree.rs` and `list/library/tree/paint.rs`, drop the role restatement from
  `TreeExtra::{Branch,Leaf}`: the painter reads `row.role`. Update `list/library/tree/tests.rs`
  expectations only. Verify: `make test PKG=mbv-gui`.
- [x] 1.1b In `list/library/keys.rs`, merge the two `states.step(...)` arms into one call. Verify:
  `make test PKG=mbv-gui`.

## 2. Neutral height (finding 1)

- [x] 2.1a In `list/row.rs`, add `extra_height: f32` (default `0.0`) to `ListRow`; set it in
  `from_frame` and in every `ListRow` constructor (`rg -n "ListRow \{" crates/mbv-gui/src`). In
  `list/library/tree/paint.rs`, set it on a leaf to the well's top plus bottom gap. Verify: compiles.
- [ ] 2.1b In `list/viewport/heights.rs`, make `of(row)` read `row.extra_height`, with no `RowExtra`
  bound. Delete `tree_facts`, `TreeRowFacts` and the `LeafFacts` fixture in `viewport/tests.rs`. Add
  the layout-total contract of design Tests.
- [ ] 2.1c Remove the now-unused `Extra: RowExtra` bounds in `list/viewport/{cached,scroll,window,reorder}.rs`
  and `list_states.rs`. Verify: `rg -n "RowExtra" list/viewport window/list_states.rs` prints nothing.
  `host/branch.rs` and `host/leaf.rs` read `TreeExtra` temporarily through a local helper if they
  still need the facts; group 3 deletes it.

## 3. Tree look leaves the base (finding 2)

- [ ] 3.1a Create `list/library/tree/geometry.rs` (branch 42, leaf 28, swatch size); point
  `list/library/heights.rs` at it. Verify: `rg -n "LEAF_BUTTON_PX|TREE_(BRANCH|LEAF)_ROW_HEIGHT"` prints
  only `geometry.rs` and its uses.
- [ ] 3.1b Move `list/host/branch.rs` to `list/library/tree/branch.rs`, reading `geometry.rs` and
  `TreeExtra`. Move `list/host/leaf.rs` to `list/library/tree/leaf.rs`. Keep `rails.rs` in `host/`.
- [ ] 3.1c Fill `TreeExtra::paint_row` with the branch, leaf and root bodies. In `list/host.rs`
  delete the `depth == 0` and `role == Branch` arms; the `None` arm paints the shared flat body.
  Verify: `rg -n "GuiRowRole::Branch" list/host.rs list/host` prints nothing.

## 4. Docs and look check

- [ ] 4.1 In `docs/invariants/30-*.md`, add one line under "How the code maintains it today": row
  height is a neutral per-row fact; the tree look is painted by the tree level.
- [ ] 4.2 The user looks at Music, Shows All and Playlists, open and closed, filter on, next to Movies
  (design D6). Report done only after that.
