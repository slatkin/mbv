# Design

## Context

See proposal.md — Why. The facts that shape the approach:

- `viewport/window.rs` already builds `RowLayout` once per revision inside `ListRows::new`:
  `tops` holds every row's cumulative top edge plus the list's painted height, so `total()`,
  `top(i)`, and `span(i)` are O(1) and `window()` is O(log n) by partition point. The scroll
  rules in `viewport/scroll.rs` ignore it: they take `rows` + `heights` and re-walk the rows
  (`row_span`, `rows_height`, `top_row_height`) — O(n) per key press, per resize, per reveal.
- `RowLayout` derives `Clone` over a `Vec<f32>`, so every `ListRows::clone()` — one per view
  render, and `use_list_rows` clones one per render — copies the whole edge vector. On a 10k-row
  tree that is a 40 KB copy per scroll tick, paid even after the rows themselves are memoized.
- `library/keys.rs` runs outside the Dioxus tree (the window's single input path), so it cannot
  call hooks. Today it rebuilds the rows itself: `tree::key_rows` is `painted(frame, state)`,
  which clones every visible frame row — cells, strings, facts — and builds the `open` map the
  movement keys then drop. `tree::key_activate` runs the same walk for one bool per Enter press.
- `LibraryTreeView` never memoizes: it runs `painted()` and `ListRows::new` in its body every
  render, and it subscribes to the scroll store (`states.scroll(&id)` in the wiring), so every
  wheel tick re-clones the whole tree. The flat `LibraryListView` already memoizes through
  `use_list_rows` keyed on `(SectionRef, filter)`.
- `painted()`'s tree artifact is two-valued: the rows and the `open` map. `use_list_rows` caches
  rows + layout only, so the tree cannot adopt it as-is.
- `set_scroll_top` and `measure_viewport` (the `Signal`-based pair in `scroll.rs`) have no
  callers — every write goes through `ListStates`. They are dead exports.
- `gui-tree-row-neutral-heights` (proposed, not applied) touches the same files. Nothing here
  reads `RowExtra::tree_facts` or the extra bounds, so the two changes cross only textually.

## Goals / Non-Goals

**Goals:**

- A movement key over a Library list costs one store read and O(log n) geometry — no row walk,
  no clone, no allocation in the common path.
- A resize or reveal with a selection reads spans and totals from the layout in O(1); the only
  remaining O(n) work is key-equality scans (no clones, no arithmetic), accepted below.
- The tree view builds its painted rows once per revision of (frame, filter, open nodes,
  filter-closed set, rename draft) instead of once per render.
- A criterion bench times the per-key cost end-to-end over a ~10k-row open tree; before/after
  medians land in the PR description per `docs/architecture/performance.md`.
- No look or behaviour change: same offsets, same reveal semantics, same painted rows.

**Non-Goals:**

- The Workspace view's per-render row build. Its lists are small (a season's episodes); it only
  adapts to the new signatures.
- Key→index maps or other indexing beyond `tops`. The residual key-equality scans (reveal,
  measure-with-selection, the expandable gate on Right/Left/Enter) are pointer-and-length
  comparisons with no allocation — microseconds at 10k rows — and are not the issue's scans.
- `host`/`shell` render-time scans (`subtree_facts`, `in_view_report`): cheap comparisons over
  only the painted window, already bounded by the viewport.
- The TUI, the core, the bridge frames: untouched.

## Decisions

**D1. `RowLayout` shares its edges.** `tops` becomes `Arc<[f32]>` (built once in `RowLayout::new`).
`RowLayout::clone` — and therefore `ListRows::clone` per render — becomes a pointer copy.
Rejected: `Arc<RowLayout>` inside `ListRows` (one more indirection at every read, and the layout
is already the only non-shared field).

**D2. Scroll geometry reads the layout, not the rows.** `RowLayout` gains
`height_covering(offset) -> f32`: the height of the row whose span holds `offset`, by partition
point over `tops`; `0.0` on an empty layout, the last row's height while the offset lies past
the rows — exactly `top_row_height`'s contract today. Then:

- `scroll_step(layout: &RowLayout, view: ListScroll, mv: ListMove) -> f32` — the rows, heights,
  and both generic parameters leave the signature. Up/Down cost one partition point; Home/End
  and the clamps read `total()`.
- `measure_scroll_top` and `scroll_top_to_show_cursor` keep their `rows` parameter (for the one
  key-position scan) but take `layout` instead of `heights`; every span and total comes from the
  layout. The position scan runs once per call — `measure_scroll_top` scans once and passes the
  index down instead of scanning again inside the reveal step.
- `row_span`, `rows_height`, `clamp_scroll_top`, `set_scroll_top`, and `measure_viewport` are
  deleted with their last callers; `clamp_scroll_top_to` (the total-based clamp) stays.

Rejected: keeping the rows-based signatures and passing precomputed heights (still O(n) memory
traffic per call, and a second structure to keep in step — the same argument neutral-heights'
D1 makes). Rejected: a key→index map in the layout (pays a 10k-entry hash build per revision to
save cheap scans; see Non-Goals).

**D3. The window's list store carries the painted facts the keys measure against.** Each list
slot in `ListStates` gains `painted: Signal<Option<PaintedLayout>>`, created in the root scope
beside the slot's scroll store (the established pattern — the signal outlives the list
component). `PaintedLayout` is type-free:

```rust
pub struct PaintedLayout {
    /// The painted rows' layout, as the view built it.
    pub layout: RowLayout,
    /// The tree's painted open facts, `None` on a flat list.
    pub open: Option<Arc<HashMap<GuiRowKey, bool>>>,
}
```

`ListStates` gains `publish_painted(id, painted)`,
`painted_open(id, key) -> Option<bool>`, and `step_painted(id, mv)` — the only two reads,
because the key router consumes and never inspects. The publish write is
unconditional per render — it replaces two `Arc` copies in a signal nothing subscribes to
(readers `peek`), so it is inert and cheaper than the O(n) `PartialEq` a compare-and-write
guard would pay. `reset()` drops the slots as today; the next render republishes, so the cache
self-heals. The store — not a hook — is the seam because the key router runs outside the Dioxus
tree and cannot call `use_list_rows` (the issue's own direction names this sharing; the store
is the only window-side owner both sides already hold). Rejected: a rows-only light walk in the
key path (still O(n) string work per key press, and a second copy of the walk logic). Rejected:
a separate context store (a new threaded dependency through every key-routing layer for no
ownership gain — the slot already keys exactly this lifetime).

The cache is the painted truth, not the frame truth: between a toggle write and the re-render
the key measures against the rows the user still sees, which is the correct coordinate space.
A list that never painted holds no entry; `step_painted` is then a no-op (nothing is visible to
scroll) and `painted_open` answers `None` (no flip to record — the `Activate` act still goes to
the core as today).

**D4. The tree view memoizes its two-valued artifact.** A tree-level hook (mirroring
`use_list_rows`' shape, living in `library/tree/`) caches `(rows, open)` keyed on
`(SectionRef<GuiListFrame>, filter, open nodes, filter-closed set, rename draft)` — everything
`painted()` and `rename_cells` read, and nothing else. The rename callbacks stay correct because
the draft text is a dep: typing rebuilds. `hover`, `selected`, and the dropdown facts are
deliberately not deps — they change the fill source, not the rows. The build produces the
`ListRows` (rows + layout) and the `Arc<HashMap>` open facts in one walk; `TreeSource` reads
the shared map instead of owning a copy. The flat view keeps `use_list_rows` and publishes with
`open: None`. Rejected: folding the open fact into the rows or the base row model (bends the
base to the tree — invariant 30 — and the rename `Field` row's fact is its parent's, not its
own). Rejected: dropping the map for a parallel `Vec<bool>` (`row_state` and `key_activate`
look up by key, not index).

**D5. The key router consumes, never builds.** In `library/keys.rs` the movement arm becomes
one unconditional `states.step_painted(id, mv)` for tree and flat alike — the two-arm split
dies (the same end `gui-tree-row-neutral-heights`' D5 arrives at; whichever change lands second
deletes the other arm's remains). `tree::key_rows` is deleted with its test — the contract it
pinned ("a leaf run's well gaps are part of the step") survives structurally: the published
layout is built from the very rows the view paints, and the gap-in-height contract is owned by
the `RowLayout` viewport tests. `tree::key_activate` reads `states.painted_open(id, key)` for
the flip instead of walking `painted()`; the frame's expandable scan stays (cheap comparisons,
no clones — see Non-Goals).

**D6. Measure and reveal pass the layout through.** `ListStates::measure` and
`ListStates::reveal` take `layout` instead of `heights`. The four views pass the layout they
already hold (`cached.layout`, a pointer copy after D1) in their captured callbacks. Queue and
Workspace views adapt signatures only.

**D7. One bench, measured both sides of the change.** A new bench target
(`crates/mbv-gui/benches/list_window.rs`, `harness = false`, criterion — already a workspace
dependency at 0.8) times over a fixture of one open tree frame with ~10,000 painted rows
(artists, albums, tracks in the Music tree's role mix):

- the end-to-end per-key cost: `route_library_list_key` with a Down key, over stores
  pre-built inside a one-time mounted `VirtualDom` (the keys tests' pattern) and extracted for
  the criterion loop — the publish happens once in setup, outside the timed iteration;
- the resize path: `ListStates::measure` with a selection near the list's end.

`docs/architecture/performance.md` gains the hot-path line. The before/after evidence: the
bench is written once against the new API; for the baseline run the implementer copies it into
a scratch worktree of `main` with the publish lines removed (nothing else it names is new) and
records both medians in the PR description — benches are manual runs and baselines live in the
PR, per `performance.md`. Rejected: a permanent bench of the old path (the old path is dead
code after the change; dead code is deleted, not benched).

No new or upgraded dependencies.

## Risks / Trade-offs

- The cache is one render behind the frame. A key landing between a state write and the
  re-render measures against the rows still on screen — correct coordinates — but a key landing
  before the first ever render finds no entry and steps nothing. Human input cannot arrive
  before the first paint; tests must publish through the same seam the views use, which keeps
  them honest. → Mitigation: the no-op is total (no panic, no wrong offset), and the publish
  seam is the one public setup path in tests and bench alike.
- A publish write during render is a signal write during render. It is inert because nothing
  subscribes, and the codebase already writes memo caches during render in `use_list_rows`.
  → Mitigation: readers use `peek` exclusively; the tasks pin that no reader subscribes.
- If a view forgets to publish, its keys silently stop scrolling while the list still paints.
  → Mitigation: both Library views publish in the same unit that introduces the seam, and the
  unit's check routes a movement key end-to-end.
- Memory: one extra edge vector (shared) and one open map per painted list, beside the rows the
  view already holds. Bounded by the revision count, which is one — the slot holds the latest
  publish only.
