# Tasks

Start from `main` after `gui-component-architecture` is archived. Read only the files a task
names, plus design.md's decision that the task cites. The crate sources for the new versions are
in `~/.cargo/registry/src/*/` after task 1.1's build.

## 1. The pin set and the API breaks (design D1, D2, D3, D6)

Tasks 1.1 to 1.4 land as one commit. The build is red between them; the commit is green.

- [x] 1.1 In `crates/mbv-gui/Cargo.toml`, set `dioxus-native` `=0.8.0-alpha.4` with features
  `prelude`, `svg`, `system-fonts`, `woff`, `vello-gpu` (`default-features = false`);
  `blitz-shell`, `blitz-traits`, `blitz-dom` `=0.3.0-beta.6`; `parley` `=0.13.0`; and the
  dev-dependencies `blitz-paint` `=0.3.0-beta.6`, `anyrender` `=0.15.1`, `usvg` `=0.50.0`
  (`kurbo` stays `=0.13.1`). Update the comments that name the old versions or `vello-hybrid`. In
  the root `Cargo.toml`, rename `[profile.dev.package.anyrender_vello_hybrid]` to
  `anyrender_vello_gpu`. Verify: `cargo tree -p mbv-gui -d` shows one version each of
  `blitz-dom`, `parley`, `anyrender`, `usvg`, and `wgpu` in the window build. The build can be red
  at the end of this task. Record the compile errors for 1.2 to 1.4.
- [x] 1.2 Re-sync `crates/mbv-gui/src/window/launch.rs` with alpha.4's `src/lib.rs`
  (`launch_cfg_with_props`) and `src/dioxus_application.rs` (design D2): `dioxus_vdom` imports,
  `vello-gpu` guards, `style_threading: StyleThreading::Parallel`, the event loop as
  `handle_winit_event`'s first argument, no devtools-shortcut code, and no `#[allow(unused_mut)]`
  (the binding is not `mut` without the devtools call). `View::init` does not change. Keep every `This crate:` site
  except `G-Hit`. Update the module doc and the struct doc to name alpha.4. Verify:
  `make checks PKG=mbv-gui` has no error in `launch.rs`.
- [x] 1.3 Remove the `G-Hit` resolve from `launch.rs` (design D3): `hit_tests`,
  `AnimationClock`, `resolve_before_hit_testing`, the shared-document field and the frame change
  fact set only by them, and their call sites and tests. Delete the `G-Hit` row in
  `docs/architecture/gui-client.md`'s gap table. Verify: `rg -n 'G-Hit' crates/mbv-gui docs`
  prints nothing, and `make checks PKG=mbv-gui` has no error in `launch.rs`.
- [x] 1.4 Fix the remaining compile errors from 1.1: the `BlitzPointerId` builders in the
  headless tests (use the struct's mouse constructor, and import Blitz's `PointerKind` under an
  alias), and any `anyrender::recording` change in `window/app/tests/paint.rs` and
  `window/app/tests/art.rs`. Change no production behaviour. Verify: `make checks PKG=mbv-gui`
  and `make test PKG=mbv-gui` pass. If a headless test fails because Blitz #1792 now dispatches
  queued events in `Document::poll`, fix that test's setup, not the production code.
- [x] 1.5 Amend ADR 0039 under `docs/adr/README.md`'s rules (design D7: alpha on beta, the
  `vello-gpu` name). In `.agents/skills/dioxus-native-blitz/SKILL.md`, update the version table,
  the registry paths, and the renderer name. Verify: `rg -n 'alpha\.3|beta\.4|vello-hybrid'
  docs/adr/0039-*.md .agents/skills/dioxus-native-blitz/SKILL.md` prints only the amendment's
  history line.

## 2. Pointer capture (design D4)

- [x] 2.1 In `crates/mbv-gui/src/window/components/gesture.rs` and the QUEUE level's list root
  (`crates/mbv-gui/src/window/components/list/queue.rs`, with LIST BASE's `reorder` capability
  under `components/list/`): a row press arms the gesture and captures nothing. The list root
  keeps its `MountedData` in a signal from its `onmounted`, carries the `onpointermove` and
  `onpointerup`, and on the move that crosses the threshold calls
  `set_pointer_capture(event.pointer_id())` in the handler itself (not in a `spawn`; a spawned
  task awaits the result only to log a failure at `debug`). Keep the last insertion point the
  drag showed, and do not change it while the pointer is outside the list. The list root ignores
  the drop's `click`. The gesture's cancel path (Esc, a new press, `lostpointercapture` before
  the drop) ends the drag with no move and calls `release_pointer_capture` when it holds one.
  Remove the gesture's root `onpointermove`, `onpointerup`, and `onpointerleave` routing and the
  context signal that only that routing uses. Verify: one headless test (in the gesture's
  existing test file) drives a press on a row, a move to an insertion point, a move outside the
  window, and a release there, and asserts the one move act that names the slot and that
  insertion point (spec "A Queue row drag ends outside the window"). A second test presses and
  releases a row's play mark with no move, and asserts the play mark's act (the click still
  reaches the child control).
- [x] 2.2 In the player panel's scrubber (under `components/panel/`), capture the pointer on the
  bar's press, in the handler, through the bar's `onmounted` handle, with the same gesture and
  cancel path as 2.1. Keep
  `admit_scrub`'s rule: a drag seeks only while the pointer position is inside the bar's box.
  Verify: the scrubber's existing drag-off-the-bar test still passes, with its pointer events now
  sent to the bar and not to the root.
- [x] 2.3 In PANEL BASE's divider (under `components/panel/`), capture each divider's pointer on
  its own press, in the handler, through the divider's `onmounted` handle. Its own moves
  report the width through the existing drag callback, and its release ends the drag and saves
  the width. Remove the `DividerDrag` root store and the root's divider calls in `pointerup`,
  `pointermove`, and `pointercancel`. Keep every other root handler. Verify: one headless test
  drags a divider with a move outside the window and a release there, and asserts the saved
  width is the clamped width (spec "A divider drag leaves the window").
- [x] 2.4 Update `docs/architecture/gui-client.md` (the drag section: capture, no root routing)
  and the skill's root-context list (no `DividerDrag`). Verify: `rg -n 'DividerDrag|pointer
  capture' crates/mbv-gui docs .agents/skills/dioxus-native-blitz` shows no `DividerDrag`, and the
  drag section names capture.

## 3. `onresize` (design D5)

- [ ] 3.1 In `window/layout.rs`, replace `track_container_size` and `track_width` with
  `onresize` handlers on the boxes they measure. Use `get_border_box_size`, write the same signals
  and the same `LayoutReport` field, and keep the 0.5 px dedupe. Update their callers. Verify:
  `make test PKG=mbv-gui` passes, and one headless test sends a resize of the panel container
  across a panel-state threshold and asserts the panel state the window picks (spec "A divider
  drag re-lays out the panel").
- [ ] 3.2 Replace `Truncate`'s measure in `window/truncate.rs` with an `onresize` handler that
  reads `get_border_box_size().width` (the box measured today). Keep the 0.5 px dedupe. Verify: `make test PKG=mbv-gui`
  passes. Add no test: the cut's contract is covered by the existing `truncate` unit tests on the
  width function.
- [ ] 3.3 Move LIST BASE's measured viewport height and the player stage's `--player-scale`
  height to `onresize` (both border-box heights, the box measured today). Verify: `make test
  PKG=mbv-gui` passes.
- [ ] 3.4 Move the cursor reveal (`cursor_reveal.rs`, or its LIST BASE home) off the epoch: LIST
  BASE observes `onresize` on its viewport and on its scroll content, and the reveal re-runs on
  either event and on a cursor move (design D5). Then remove the `LayoutEpoch` context, its bump,
  and the frame change fact that only the bump reads. Keep the net-load frames in `launch.rs`
  (`loads`, `load_framed`, `loads_landed`, `present_load_frame`), without the epoch bump. Verify:
  `rg -n LayoutEpoch crates/mbv-gui/src` prints nothing, and `make checks PKG=mbv-gui` and
  `make test PKG=mbv-gui` pass. Add no test: the reveal asserts a position, which the test rules
  leave to the live check.
- [ ] 3.5 In `docs/architecture/gui-client.md`'s gap table, remove "No `ResizeObserver`" and make
  the container-query sentence name beta.6. In the skill's gap table, do the same and fix the
  root-context list (no `LayoutEpoch`). Verify: `rg -n -i 'ResizeObserver' docs
  .agents/skills/dioxus-native-blitz` shows no gap row.

## 4. Integration

- [ ] 4.1 Run `make format`, `make checks`, `make test`, and `make check-code-file-lines`.
  Verify: each passes.

## Workflow follow-up

- The user runs the live check (drags outside the window, divider and panel responsiveness, the
  look).
- Sync the delta into `openspec/specs/gui-client/spec.md` and archive when the user approves the
  PR for merge.
