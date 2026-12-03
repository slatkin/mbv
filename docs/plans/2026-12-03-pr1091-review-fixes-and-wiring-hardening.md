# PR 1091 review fixes + wiring hardening — implementation plan

**Goal:** Land the six review findings of PR 1091 (2 blocking, 4 important) on
`feat/add-snapcast-service`, then remove the structural causes that let the same
wiring-bug class through six review rounds: hand-instantiated per-feature state
machines and a list-view wiring that must agree across distant files.

**Why:** every finding this round is a copy-drift bug in glue code, not a Snapcast
API mistake. The durable fix deletes the repeated wiring (one form machine, one
caps/boxes decision point) and adds painted smoke tests so wiring bugs go red in
`make test` instead of in review round N+1.

## Global constraints

- Work in `/home/slatkin/Dev/worktrees/add-snapcast-service` on branch
  `feat/add-snapcast-service`. Never check out another branch.
- Run the make targets, never raw cargo for gates: `make format`,
  `make checks PKG=<pkg>`, `make test PKG=<pkg>` — always in the FOREGROUND and
  wait for the result. Never background a build or test, never sleep, never poll.
- Commit only the paths your task names. Run `git status` first; never
  `git add -A`; never touch a file another worker owns (see per-task file lists).
- Never recover deleted files from qmd indexes, caches, or git history and use
  them as evidence. If a file is absent from the working tree, that is a fact.
- No lint suppression, no `allow`/`expect`, no new `Arc`/`Rc`, no `anyhow`.
- Commit message format: `git commit -m "<msg>"` followed by the Mistral Vibe
  generated-by heredoc trailer. Do not push.

## Phase 1 — PR 1091 findings (parallel, disjoint files)

### Task 1: snapcast list view wiring fixes (mbv-gui) — BLOCKING
Files: `crates/mbv-gui/src/window/components/list/snapcast/view.rs` only.

- [x] Read `view.rs`, `list/viewport/cached.rs`, `list/viewport/shell.rs`, and the
  queue's `list/queue/view.rs:118` as the template.
- [ ] Row menu repaint: change the `row_menu_open.peek()` read to `.cloned()` so
  the component subscribes (review finding 1, view.rs ~line 204).
- [ ] Drag wiring: pass `Some(&sink)` to the rows build instead of `None`
  (finding 2, ~line 157), matching `use_list_rows(..., Some(&sink), ...)`.
- [ ] Row caching: build rows through `use_list_rows` with deps
  `(SectionRef::clone(&frame), selected, marked)` so a scroll tick does not
  rebuild every row (finding 6), like queue/library do.
- [ ] Gate: `make format`, `make checks PKG=mbv-gui`, `make test PKG=mbv-gui`.
- [ ] Commit only `view.rs` (plus its test file only if a test needs updating).

### Task 2: mbv-snapcast worker/handshake bounds (mbv-snapcast)
Files: `crates/mbv-snapcast/src/worker/handshake.rs`,
`crates/mbv-snapcast/src/worker.rs` (+ their test modules only if needed).

- [ ] Set the read timeout on the TCP stream BEFORE `tungstenite::client`, so a
  server that accepts TCP and never answers the upgrade cannot block the worker
  thread forever (finding 4, handshake.rs ~58-74).
- [ ] Drain queued frames once more after the handshake completes (before the
  read loop / after `Ready`), so frames queued during a connect attempt are
  dropped as the doc promises instead of being sent on the fresh connection
  (finding 5, worker.rs ~254-299).
- [ ] Update the `SnapcastSender::shutdown` doc to name the connected-case poll
  latency only (nit).
- [ ] Gate: `make format`, `make checks PKG=mbv-snapcast`, `make test PKG=mbv-snapcast`.
- [ ] Commit only the two source files.

### Task 3: setup-form Test report guard (mbv-client-core)
Files: `crates/mbv-client-core/src/app/dispatch/session/services_forms.rs` and
the failure paths that must clear `generation` (only if you choose that route).

- [ ] Fix finding 3: after a failed Save, later Test completions are dropped
  because `form.generation` stays armed. Preferred fix: `save_attempt_armed()`
  returns `self.busy` in all three impls (busy already covers the in-flight
  Save window, since the completion handler clears busy). If you instead clear
  `generation` in each failure path, touch only the snapcast/emby/ABS failure
  sites named in the review and keep the guard semantics identical for all three.
- [ ] Add/extend a unit test in the crate's existing tests that proves a Test
  completion lands after a failed Save (name the contract: "a failed Save does
  not swallow later Test reports").
- [ ] Gate: `make format`, `make checks PKG=mbv-client-core`, `make test PKG=mbv-client-core`.
- [ ] Commit only the named files.

## Phase 2 — structural fixes (after Phase 1 lands; sequential where files overlap)

### Task 4: one generic setup-form machine (mbv-client-core)
Files: `crates/mbv-client-core/src/app/dispatch/session/services_forms.rs`,
`services_settings.rs`, `services_forms`-adjacent completion handlers, and the
GUI form consumers in `crates/mbv-gui` that read the three form structs.

- [ ] Collapse `EmbySetupForm` / `AudiobookshelfSetupForm` / `SnapcastSetupForm`
  into one `SetupForm<const N: usize>` parameterized on the service, with a
  single `SetupTestReport` impl — the triplicated `save_attempt_armed` is where
  finding 3 lived.
- [ ] Behavior-preserving: existing tests must pass unchanged in intent.
- [ ] Gate: `make format`, `make checks`, `make test` (full workspace).

### Task 5: colocate list caps with the row build (mbv-gui)
Files: `crates/mbv-gui/src/window/components/list/viewport/{cached,shell}.rs`,
`list/snapcast/{source,view}.rs`, and the other `SnapcastSource`-like sources.

- [ ] Make the Reorder capability impossible to declare without drag boxes:
  derive the caps from whether the built rows carry boxes (one decision point),
  or make the sink a required parameter of the row build. Queue/library views
  must keep compiling unchanged.
- [ ] Gate: `make format`, `make checks PKG=mbv-gui`, `make test PKG=mbv-gui`.

### Task 6: painted smoke tests for the snapcast screen (mbv-gui)
Files: `crates/mbv-gui/src/window/app/tests/paint.rs` (or the existing snapcast
test modules) plus semantic press/drag helpers.

- [ ] Add semantic (non-coordinate) press/drag helpers if missing.
- [ ] Test: pressing Enter on a snapcast row paints the row menu; Esc closes it.
- [ ] Test: a painted drag on a snapclient row fires the reorder intent.
- [ ] Gate: `make format`, `make checks PKG=mbv-gui`, `make test PKG=mbv-gui`.

## Phase 3 — process (no code)

- Land features as vertical slices (protocol crate, then core, then screen) as
  separate PRs; the openspec change already sequences it that way.
- Review checklist rule: grep render bodies for `.peek()`; control structs
  expose subscribing read methods and `peek` lives in event handlers only.

## Completion record (2026-12-03)

- Phase 1: Task 1 `0fcaedaf0`, Task 2 `99cb95196`, Task 3 `431d88bd5`.
- Task 4 `a5b31ac27` — one `SetupForm<const N: usize>` machine; Emby/ABS/Snapcast
  are type aliases over it, one `SetupTestReport` impl.
- Task 5 `2659d1a54` — `ListCap::Reorder` removed; the drag arms only where the
  row build takes its sink (`cached.boxes()`), so the caps/boxes disagreement is
  unwritable. Residual failure mode: forgetting the sink means no drag at all —
  silent absence, caught by Task 6's painted drag test for the snapcast screen.
- Merge of origin/main (global header restructure): `9154257b9` — main's
  `top_bar`/`Option<HeaderScreen>` kept, the snapcast shortcut re-threaded.
- Task 6 `dd4be3b06` — painted smoke tests in `list/snapcast/tests/wiring.rs`:
  Enter paints the row menu, Esc closes it, a painted drag fires MoveClients.
  Negative-checked against the reintroduced review bugs. The drag test exposed
  a production bug beyond the review findings: the snapcast section armed the
  drag but had no pointer driver at all — fixed in `view.rs` by mirroring the
  Queue's driver. The duplication that fix left is closed: the base owns the one
  driver (`list/viewport/drag.rs`, `use_list_drag`), and both roots hand it to
  their pointer events.

## Simplification pass (code-simplifier, after the plan's tasks)

Behaviour-preserving cleanups of the code this plan wrote:

- The drag driver is one base value instead of two hand-copied handler blocks
  (`list/viewport/drag.rs`); the two roots keep only their own element facts,
  and the Queue's and the Snapcast section's copies are gone. `DragPoint::from_event`
  replaces the two private pointer-point helpers. The Snapcast painted drag test
  passes unchanged, which is the wiring check the copy existed for.
- `SetupTestReport` is gone: Task 4 left a trait with one impl behind, so the
  helper takes the machine itself and reads the busy flag the guard always used.
- The Audiobookshelf and Snapcast seeds have one construction site each:
  `ensure_services_setup_forms` calls the `open_*_setup_from` helpers instead of
  rebuilding the fields, so a seed edit lands once. Per-alias form constructors
  are impossible while `AudiobookshelfSetupForm` and `SnapcastSetupForm` are
  aliases over one `SetupForm<2>` (two `new` impls collide), which is why Emby,
  the `SetupForm<3>`, keeps its own.
