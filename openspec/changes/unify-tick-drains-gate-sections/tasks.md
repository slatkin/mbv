# Tasks

Read `design.md` before the first task. Decision numbers (D1 to D8) point there. Groups 1, 3, and 4 leave the workspace buildable after each task. In group 2, `mbv-gui` does not build until task 2.4 is done.

## 1. Core tick steps and report

- [ ] 1.1 Add `crates/mbv-client-core/src/app/client_tick.rs` with `DrainSource` and `DrainReport` (D3). Keep the fields private and give read methods for the landed sources, the lifecycle events, `emby_started`, and `restart_requested`. Export both types from `app.rs` and `lib.rs`. Verify: `make checks PKG=mbv-client-core` compiles the types.
- [ ] 1.2 Add `App::drain_owner_phase`, `App::drain_worker_phase`, and `App::finish_tick` to `client_tick.rs` (D2). Copy the sequence and its reasons from `ClientCore::tick`. Loop the home link, library, and socket drains as `core_thread/tick_host.rs` does. Read one Owner event only. Call `drain_startup_workers` and `drain_audiobookshelf_events` and do not edit their bodies. Verify: compare the two sequences line by line, then `make test PKG=mbv-client-core`.

## 2. GUI tick without the trait

- [ ] 2.1 In `crates/mbv-gui/src/sections/marks.rs`, replace `DrainHook` and `marks_for_hook` with `marks_for_source` and the two constants for the GUI's own drains (D4). Leave Snapcast and Reader out of the rows until task 4.2. Delete `client_event_marks` and its export in `sections.rs`. Verify: the `match` has one arm entry for each `DrainSource` and no wildcard.
- [ ] 2.2 Add `GuiCore::drain_worker_phase`, which splits `app` and `gui` and passes `gui` as the stores. Rename `core_thread/tick_host.rs` to `core_thread/tick.rs`. Replace the trait impl with inherent methods: one tick function in the order of D2, and the input phase. Call it from `CoreThread::step`. Verify: the function shows the eight steps of D2 in order.
- [ ] 2.3 Move `TickOutcome` into `mbv-gui`'s `core_thread` with its three used fields. Make `CoreThread::app_mut` an inherent `#[doc(hidden)] pub` method. Point `install_waker` at `App::client_waker`. Change `core_thread/observations.rs` to mark through `DrainSource`. Verify: `rg "ClientTickHost|ClientCore\b|DrainHook" crates/mbv-gui/src` finds only comments that task 2.5 fixes.
- [ ] 2.4 Delete `ClientTickHost`, `ClientCore`, `TickOutcome`, and `WorkspaceRelayout` from the core and its exports. Rename `client_core.rs` and `client_core/tests.rs` to `client_waker.rs` and `client_waker/tests.rs`. Remove the `ClientTickHost` import from the `mbv-gui` tests and `benches/sections.rs`. In `tests/startup.rs`, read `.events` of the `App` drain. Verify: `make checks` and `make test` pass.
- [ ] 2.5 Fix the comments that name the deleted items: `state/app_struct/waker.rs`, `client_drains.rs`, `dispatch/library/event.rs`, `dispatch/opds/progress.rs`, and in `mbv-gui` `gui_core.rs`, `gui_library/client_events.rs`, `gui_library/feeds.rs`. Remove claims about a TUI Client from the comments you edit. Verify: `rg "ClientTickHost|ClientCore\b|DrainHook|marks_for_hook|tick_host" crates` finds nothing.
- [ ] 2.6 Update the docs for the new tick: ADR 0042 and ADR 0043 (the `ClientTickHost` and `drain_client_events` text), ADR 0038 (the drain-hook text), `docs/architecture/gui-client.md` (the core thread, the sidebar requests, and the steps to add a surface), `docs/recipes.md`, and `crates/mbv-gui/AGENTS.md`. Follow `docs/adr/README.md` for the ADRs. Verify: `rg "ClientTickHost|ClientCore::tick" docs crates/mbv-gui/AGENTS.md` finds nothing outside `docs/plans/` and Invariant 32, which task 4.5 rewrites, and `make docs-links` passes.

## 3. One Snapcast copy

- [ ] 3.1 Add `crates/mbv-snapcast/src/display.rs` with `client_label`, `group_label`, `stream_controls`, and `stream_text` (D6), and export them. Move the case tables of `snapcast_view/tests.rs` to `crates/mbv-snapcast/tests/display.rs`. Give the group cases Snapclient values. Verify: `make test PKG=mbv-snapcast`.
- [ ] 3.2 Add `App::snapcast_server` to `state/client_reads.rs`. Move `snapcast_state` and `snapcast_this_machine_id` there, and return `&str` from the second. Import `client_label` from `mbv-snapcast` in `dispatch/session/snapcast_events.rs`. Verify: `make checks PKG=mbv-client-core`.
- [ ] 3.3 Add the path dependency `mbv-snapcast` to `crates/mbv-gui/Cargo.toml`. Build the frame in `gui_snapcast/neutral.rs` from `ServiceState` and `Option<&SnapServer>`. Change the fixtures in `gui_core/tests/gui_snapcast.rs` to `SnapServer` values and keep each assertion. Verify: `make test PKG=mbv-gui`.
- [ ] 3.4 Delete `app/snapcast_view.rs`, its tests, and its exports. Do not touch the `SnapcastView` component in `window/components/list/snapcast/view.rs`. Update *The Snapcast section* in `docs/architecture/gui-client.md`. Verify: `make checks`, and `rg "SnapGroupView|SnapClientView|SnapStreamView|snapcast_view" crates docs` finds nothing.

## 4. Gate Snapcast and Reader

- [ ] 4.1 Add `App::land_snapcast_event_for_test` in a new `app_stub/test_reads/snapcast.rs`, behind the `test` feature (D8). Verify: `make checks PKG=mbv-client-core`.
- [ ] 4.2 Add Snapcast and Reader to `GATED_SECTIONS`, `adopt_marked_gated` (after Library), and `audit_clean_gated`. Remove their compared adopts from `collect`. Request the stream art from the held slot value after the gated adopts. Complete the Library and Snapcast rows of `marks_for_source`. Mark Reader and Library for `CoreInput::Reader` (D5). Verify: `make test PKG=mbv-gui` passes with the audit on.
- [ ] 4.3 In `tests/core_thread/sections.rs`, add Playlists, Snapcast, and Reader to `carried_gated`. Add two cases to the drain table: a Snapserver Ready event with the Snapcast Settings page open sends Settings and Snapcast, and an opened book sends Reader. Verify: remove each new mark in turn and see its case fail, then restore it.
- [ ] 4.4 In the same file, add the two regression tests of D8: a reader progress report sends the Library section, and a find that a library event lands closes the open Snapcast screen in the same step. Name this change in a comment on each. Verify: the first fails without the Library mark, and the second fails when Snapcast adopts before Library.
- [ ] 4.5 Rewrite Invariant 32 for the new shape: the report, the table, the gated list, the adopt order and its reason, and the stream-art request. Remove the failures that the compiler now prevents and the names of drains that do not exist. Correct the text that says the sampler marks Settings. Update the gated list in `docs/architecture/gui-client.md`. Verify: `make docs-links`, and each symbol the invariant names exists in `crates`.

## 5. Integration

- [ ] 5.1 Run `make format`, `make checks`, `make test`, `make docs-links`, and `make check-code-file-lines`. Compile the bench with `cargo bench -p mbv-gui --bench sections --no-run`. Verify: each command passes and the worktree holds no uncommitted change.
