# Proposal

## Why

Issue #1080 (found in the `/simplify` review of PR #1078, `gui-tree-row-roles`) names two
efficiency faults in the GUI list window. First, `viewport/window.rs`'s `row_span` and
`rows_height` re-sum `heights.of(row)` over every row above the index — O(n) per call — although
`RowLayout.tops` already holds the same answers in O(1); the scroll rules in `viewport/scroll.rs`
pay one such scan per key press and per resize on a large Music tree (~10k open rows). Second,
each Up, Down or Page key press over a Library list runs the tree's whole paint walk again —
`painted(frame, state)` clones every visible frame row with its cells and builds the `open`
map the movement-key caller then drops — only to measure row heights.

The same walk also re-runs on every scroll tick of the tree view: `LibraryTreeView` rebuilds
`painted(frame, &state)` per render (unlike the flat `LibraryListView`, which caches through
`use_list_rows`), and a wheel scroll re-renders the view per tick, so one key press currently
pays the full clone walk twice. The fix is cheaper now, while the row-build facts are still
fresh from PR #1078.

## What Changes

- The viewport's scroll geometry reads the cached `RowLayout` instead of re-walking rows:
  `scroll_step` measures against the layout alone (no rows, no heights, no generics), and the
  measure/reveal rules read spans and totals from the layout in O(1) instead of `row_span` and
  `rows_height` scans. `RowLayout` tops become cheap to clone (shared, not copied per render).
- The tree view builds its painted rows once per revision — frame, filter, open nodes, and
  rename draft — the way the flat view already does, instead of once per render.
- Each Library list view publishes the type-free painted facts the key router needs — the
  `RowLayout` and the tree's painted open facts — into the window's list state store, beside
  the per-list scroll store. The movement keys and Enter measure against what the user sees
  painted, in O(log n) or O(1), and build nothing. The tree/flat split in `keys.rs` becomes one
  call. Enter's flip stops re-walking the frame for the painted open fact.
- The dead pre-`ListStates` scroll exports (`set_scroll_top`, `measure_viewport`) and the
  scan-built free functions (`rows_height`, `row_span`, `clamp_scroll_top`) go away with their
  callers.
- A criterion bench times the per-key cost end-to-end over a ~10k-row open tree fixture.
  Baseline medians before and after land in the PR description, per
  `docs/architecture/performance.md`.
- **No look or behaviour change.** Scroll offsets, reveal semantics, and the painted rows are
  exactly as on `main` — only their cost changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. This is a pure performance refactor, so `.openspec.yaml` sets `skip_specs: true`.

## Impact

- `crates/mbv-gui/src/window/components/list/viewport/` (`window.rs`, `scroll.rs`,
  `cached.rs`, `shell.rs`), `window/list_states.rs`,
  `window/components/list/library/` (`tree.rs`, `tree/paint.rs`, `keys.rs`, `view.rs`),
  and small signature adaptations in `window/components/list/queue/view.rs` and
  `window/components/list/workspace/view.rs`.
- One new bench: `crates/mbv-gui/benches/` gains the key-step fixture;
  `docs/architecture/performance.md` gains its hot-path line.
- `docs/invariants/` gains nothing new; no invariant changes. The workspace view's per-render
  row build is the same class of waste but its lists are small (a season's episodes); it keeps
  its shape and only adapts to the new signatures — noted here as a deliberate exclusion.
- The proposed (not yet applied) change `gui-tree-row-neutral-heights` touches the same files.
  The two designs do not interlock — that one moves tree facts out of the base, this one moves
  geometry onto the cached layout — so they land in either order and the second rebases. This
  change neither depends on nor blocks it.
- No change to the core, the bridge frames, the CSS tokens, or any other crate.
