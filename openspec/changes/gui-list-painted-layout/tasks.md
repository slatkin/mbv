# Tasks

Rules for every task. Read only the files a task names; if you need more, stop and report. Paths are under
`crates/mbv-gui/src/window/` unless stated; `list/` means `components/list/`. Run `make format`
after each Rust edit. Run `make checks PKG=mbv-gui` and `make test PKG=mbv-gui` in the foreground and
wait; never in the background, never sleep, never poll. Use no lint suppression. Keep every file under
800 lines. One lettered part per worker, under 15 minutes. Commit each part with a message that names it.
Units may land non-compiling intermediate states; each unit records what the next unit must expect.

## 1. Baseline measurement (design D7)

- [x] 1.1a Create `crates/mbv-gui/benches/list_window.rs` (criterion, `harness = false`; register the
  `[[bench]]` target in `crates/mbv-gui/Cargo.toml` beside the `sections` bench). Shape: one open
  tree `GuiListFrame` fixture of ~10,000 painted rows in the Music role mix (200 root artists x
  5 branch albums x 10 leaf tracks, every artist open; the rows may carry the unit extra — the
  geometry cost the bench measures never reads tree facts); mount a one-time `VirtualDom` as
  `list/library/keys/tests.rs`'s `routed` does, build `ListStates` + `CoreLink` inside it, prime
  the fixture list's slot there (`states.store(&id)`), then extract the clones; time
  `route_library_list_key` with a bare Down key over the fixture's list, and
  `ListStates::measure` with a selection near the list's end alternating the viewport height by
  ±1 px per iteration so the reveal path runs. Measure against the CURRENT API (no publish calls
  yet — they do not exist). Verify: `cargo bench -p mbv-gui --bench list_window` runs; copy the
  two medians into the commit message body (they go to the PR description later).

## 2. Layout-driven geometry (design D1, D2, D6)

- [x] 2.1a In `list/viewport/window.rs`: make `RowLayout.tops` an `Arc<[f32]>` (built once in
  `RowLayout::new`); add `height_covering(offset) -> f32` — the height of the row whose span holds
  `offset` by partition point, `0.0` on an empty layout, the last row's height past the end (today's
  `top_row_height` contract in `list/viewport/scroll.rs`). Extend the `RowLayout` cases in
  `list/viewport/tests.rs` for `height_covering`. Verify: `make test PKG=mbv-gui`.
- [x] 2.1b In `list/viewport/scroll.rs`: rewrite `scroll_step` to `(layout: &RowLayout, view:
  ListScroll, mv: ListMove)` — no rows, no heights, no generics; rewrite `measure_scroll_top` and
  `scroll_top_to_show_cursor` to take `layout` instead of `heights`, scanning the key position once
  per call and passing the index down internally; delete `top_row_height`, `clamp_scroll_top`,
  `set_scroll_top`, `measure_viewport` and, in `window.rs`, the free functions `rows_height` and
  `row_span`; update the re-exports in `list/viewport.rs`. Adapt `list/viewport/tests.rs`. Record:
  `list_states.rs`, the four views, and `keys.rs` do not compile until 2.1c and group 3 land.
  Verify: `make format` clean; `make checks PKG=mbv-gui` fails only in the recorded callers.
- [x] 2.1c In `list_states.rs`: adapt `measure` and `reveal` to take `layout: &RowLayout` instead of
  `heights`; delete the rows-based `step`. In the four views — `list/library/tree.rs`,
  `list/library/view.rs`, `list/queue/view.rs`, `list/workspace/view.rs` — pass `cached.layout`
  (a clone is a pointer copy after 2.1a) into the measure/reveal callbacks instead of `heights`.
  Do not touch `list/library/keys.rs`: it keeps calling the deleted `step` and does not compile
  until 3.1c replaces both movement arms wholesale — record that expectation in the commit
  message. Verify: `make checks PKG=mbv-gui` fails only inside `list/library/keys.rs`.

## 3. Painted-layout seam and consumers (design D3, D4, D5)

- [ ] 3.1a In `list_states.rs`: add `PaintedLayout { layout: RowLayout, open: Option<Arc<HashMap<
  GuiRowKey, bool>>> }`; add the per-slot `painted: Signal<Option<PaintedLayout>>` created in the
  root scope beside the slot's scroll store; add `publish_painted` (unconditional write — document
  why no compare: readers only `peek`, and a `PartialEq` compare costs O(n)),
  `painted_open(id, key) -> Option<bool>`, and `step_painted(id, mv)` — reads the published layout,
  no-op while none, else `scroll_step` + write the scroll store. Add one test pair: `step_painted`
  with nothing published leaves the scroll untouched, and with a published layout steps by the
  covering row's height. Record: `keys.rs` still does not compile (the deleted `step`), so the
  suite cannot run — the test pair first runs green in 3.1c. Verify: `make checks PKG=mbv-gui`
  fails only inside `list/library/keys.rs`.
- [ ] 3.1b In `list/library/tree.rs` and `list/library/tree/paint.rs`: add the tree-level memoizing
  hook mirroring `use_list_rows` (`list/viewport/cached.rs` is the shape) keyed on
  `(SectionRef<GuiListFrame>, filter, open nodes, filter-closed set, rename draft)` — never `hover`
  or `selected`; the build runs `painted`, derives the expandable and top-level key vecs, builds the
  intent sink over them, applies `rename_cells`, and returns one artifact carrying the `ListRows`,
  the open facts as one `Arc<HashMap>`, and the sink — so a scroll-tick render rebuilds none of
  them (this also retires the per-render `Callback::new` allocation the sink carries today);
  `TreeSource` reads the shared map. Replace the per-render build in `LibraryTreeView` with the
  hook, and publish per render:
  `states.publish_painted(&id, PaintedLayout { layout: cached.layout.clone(), open: Some(..) })`.
  In `list/library/view.rs` publish with `open: None`. Record: `keys.rs` still does not compile.
  Verify: `make checks PKG=mbv-gui` fails only inside `list/library/keys.rs`; tree.rs stays under
  800 lines (the hook moves to a `tree/` sibling file if not).
- [ ] 3.1c In `list/library/keys.rs`: replace the two movement arms with one unconditional
  `states.step_painted(id, mv)` for tree and flat alike; in `list/library/tree.rs` make
  `key_activate` read `states.painted_open(id, key)` for the flip instead of walking `painted()`
  (the frame's expandable scan stays), and delete `key_rows` with its test
  `the_key_path_keeps_a_leaf_runs_well_gaps` (the contract survives in the `RowLayout` viewport
  tests — the published layout is built from the rows the view paints). Verify: `make checks
  PKG=mbv-gui` and `make test PKG=mbv-gui` pass; `rg -n "key_rows|rows_height|row_span|clamp_scroll_top\b|measure_viewport|\bset_scroll_top\b" crates/mbv-gui/src` prints nothing.

## 4. After-measurement and documentation (design D7)

- [ ] 4.1a Update `benches/list_window.rs` to the new API: the harness publishes the fixture's
  `PaintedLayout` once in setup (build the layout with `RowLayout::new` over the fixture rows),
  and the `measure` bench passes the layout. Run `cargo bench -p mbv-gui --bench list_window`;
  copy both medians beside the 1.1a baseline numbers in the commit message body. Verify: the
  bench runs and the commit message carries before/after pairs for the key step and the measure.
- [ ] 4.1b In `docs/architecture/performance.md`: replace the "LibraryList row derivation … No Rust
  bench replaces it yet" line with the new hot path — the GUI list key step and measure over the
  ~10k-row open tree fixture, bench `benches/list_window.rs`, run with `cargo bench -p mbv-gui
  --bench list_window`. Verify: `rg -n "list_window" docs/architecture/performance.md` prints the
  line.

## Workflow follow-up

- Copy the before/after bench medians from the commit messages into the PR description.
- The user live-checks scrolling on a large Music tree (no behaviour change expected, speed is the evidence).
