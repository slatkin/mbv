# Tasks

## 1. Pinned state and pure rules

- [x] 1.1 Read the landed `QUEUE` dropdown row work (`HeaderPress::Queue` in `crates/mbv-gui/src/window/app/views.rs`, the Queue row in `crates/mbv-gui/src/window/components/library_top_bar.rs`). If it has not landed on `main`, stop and report that; do not write it again. Verify: `git log` on `main` shows the commit that adds `HeaderPress::Queue`.
- [x] 1.2 Add `pick: MiniView` to `PinState::Pinned` (design D1) and update every constructor and match: the pin commit and the pinned start set `pick: Queue`; every other writer keeps the pick. Verify: `make checks PKG=mbv-gui` passes.
- [x] 1.3 Change `pinned_columns` to take the view and the pick and return the D2 table; the Queue view paints a covering screen only under the Library pick. Extend the existing `pinned_columns` test in `crates/mbv-gui/src/window/pin/tests` with one `#[case]` per row of the D2 table (contract: spec "The Mini browse shows a list in the Queue's place"). Verify: `make test PKG=mbv-gui`.
- [x] 1.4 Replace `pinned_destination_view` with `pinned_header_press` (design D3). Replace its existing tests with one `#[case]` table over the D3 arms that have different outcomes (contract: spec "The header browses in place in the Queue view" and "The active tab closes the Full view"). Verify: `make test PKG=mbv-gui`.
- [x] 1.5 Change `pinned_play_view` to return the Queue view with the Queue pick from the Full view or the Library pick (design D5); keep `pinned_focus_loss_view` and `pinned_collapse_view` keeping the pick (design D6). Update their existing tests to assert the pick too, with one added case for a play from the Library pick (contract: spec "A play shows the Queue", "The Queue view keeps its pick"). Verify: `make test PKG=mbv-gui`.

## 2. Window wiring

- [x] 2.1 In `destination_pressed` (`crates/mbv-gui/src/window/app/views.rs`), call `pinned_header_press` in the pinned branch in place of `pinned_destination_view` and the pinned `HeaderPress::Queue` arm (design D3). Verify: `make checks PKG=mbv-gui`.
- [ ] 2.2 In `crates/mbv-gui/src/window/app.rs`, compute the pinned columns from the view and the pick (design D2), and change the Find in Library reveal effect to set the Library pick for a pinned Queue view instead of the Full view (design D7). Move the reveal effect and the new D4 effect into a child module of `window/app` (for example `window/app/pinned_pick.rs`) so `app.rs` stays under 800 lines. Verify: `make checks PKG=mbv-gui` and `wc -l crates/mbv-gui/src/window/app.rs` below 800.
- [ ] 2.3 Add the D4 effect: when the Playlists or Snapcast screen opens while the pinned window shows the Queue view, set the Library pick. Verify: `make checks PKG=mbv-gui`.
- [ ] 2.4 Add the D4 close effect in the same child module: while the pinned window shows the Queue view with the Queue pick and the Playlists or Snapcast screen is open, send that screen's close command. This one effect covers the Queue row, a play, and every close of the Full view, so `destination_pressed` and the drain send no close of their own (design D4, D5). Verify: `make checks PKG=mbv-gui`.

## 3. Inner-edge snap

- [ ] 3.1 Add `SNAP_PULL_PX` (48 px) and the pure `pinned_drag_snap` rule (design D8) in `crates/mbv-gui/src/window/pin/edge_handle.rs` or `pin/state.rs`. Add one `#[case]` table with the outcomes that differ: Queue view inside the clamp, Queue view past the pull, Full view inside the clamp, Full view past the pull (contract: spec "The inner edge resizes the pinned window"). Verify: `make test PKG=mbv-gui`.
- [ ] 3.2 Wire the rule into the edge handle's drag: on a snap, set `PinState` to the new view with the pick unchanged, keep the width saved before the snap, and mark the drag spent so later moves of that press change nothing (design D8). Verify: `make checks PKG=mbv-gui`.

## 4. Mini browse paints no summary panel

- [ ] 4.1 Compute `mini_browse` in the window root (pinned, Queue view, Library pick, no covering screen) and pass it to the Library panel; while it holds, `crates/mbv-gui/src/window/components/library.rs` does not mount `LibrarySummaryPanel` (design D9). Fix the stale "Narrow and Mini" Hero overlay text in that file's module comment only if this edit touches that comment. Verify: `make checks PKG=mbv-gui`.
- [ ] 4.2 Pass `mini_browse` into the Library key map (`crates/mbv-gui/src/window/components/list/library/keys.rs`) so `painted_caps` does not match the summary panel's list id while it holds (design D9). Add one test in the key map's existing tests: with `mini_browse`, a key whose pointer marks the summary panel's list id returns `None` (contract: spec `gui-library-summary-panel` "The Mini browse paints no summary panel"). Verify: `make test PKG=mbv-gui`.

## 5. Docs and gates

- [ ] 5.1 Update `CONTEXT.md`: add the `### Mini browse` term, and change the `Queue view` and `Full view` terms (design D10). Verify: `make docs-links` passes.
- [ ] 5.2 Update `docs/architecture/gui-client.md` "The pinned window" (state shape, column table, transition table), `docs/invariants/45-find-in-library-resolves-through-painted-frames.md`, and the pinned-window lines in `crates/mbv-gui/AGENTS.md` (design D10). Verify: `make docs-links` passes.
- [ ] 5.3 Run `make format`, `make checks`, and `make test` for the workspace. Verify: all three pass.

## Workflow follow-up

- Sync the delta specs and archive the change only when the user approves the PR for merge.
