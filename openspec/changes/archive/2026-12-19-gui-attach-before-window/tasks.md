# Tasks

## 1. The campaign returns an outcome (design D3)

- [x] 1.1 In `crates/mbv-gui/src/attach.rs`, add the domain error type `AttachFailure`. It holds the report text and implements `Display` and `std::error::Error`, with no `thiserror`. Change `AttachCampaign::run` to return `Result<App, AttachFailure>`. Every `park(state)` becomes an `Err` that carries that state's text unchanged. Verify with `make checks PKG=mbv-gui`. The build may fail at the callers until group 2. Record that for the next unit.
- [x] 1.2 Remove `rx`, `sink`, `sent`, `theme_value`, `pinned_fact`, `video_route_fact`, `park`, `show`, `send`, `theme_section`, `note_pin`, `sent_revisions`, `pinned_fact()`, `video_route_fact()`, and `CampaignEnd` from the campaign. `AttachCampaign::new` takes only the steps. Pace the shutting-down wait with `std::thread::sleep(self.poll_interval)` and keep `set_poll_interval_for_test`. Verify that `rg -n 'CampaignEnd|recv_timeout' crates/mbv-gui/src/attach.rs` finds nothing.
- [x] 1.3 Remove `ensure_owner` and make `LibraryOwnerSteps` `pub(crate)` again (design D2). Keep the shared text helpers `start_failed_text` and `probe_failed_text`. Verify that `rg -n 'ensure_owner' crates/mbv-gui` finds nothing outside `main.rs`, which group 2 fixes.
- [x] 1.4 Rewrite `crates/mbv-gui/tests/attach.rs` for the outcome-returning campaign. Keep one rstest table that maps each injected outcome (refusing Owner, exclusive Owner, other attach error, shutting-down then exited, wait past its deadline, start failure, probe failure) to `Ok` or to the `Err` text. Keep the wind-down test (repeated attaches until the Owner exits) and the healthy-Owner-during-the-wait test. Delete the tests that own window behaviour: the sync re-send, the layout report in a dead end, the window close during the wait, the pin fact, and the video-route fact. Also delete the earlier `the_launch_check_passes_only_with_an_owner_to_attach_to` table. Verify that `make test PKG=mbv-gui` passes the `mbv-gui::attach` binary.

## 2. Attach before the window (design D1, D2, D5)

- [x] 2.1 In `crates/mbv-gui/src/core_thread.rs`, give `spawn` a one-shot `mpsc::Sender<Result<(), AttachFailure>>`, or return its receiver from `spawn`. The thread sends `Err` when the runtime directory is missing, when the configuration does not load, or when the campaign fails, and then ends. It sends `Ok(())` once it holds the `App`, then builds `CoreThread` and runs the loop. Remove `resume_after_attach`, `apply_pre_attach_pin`, and `apply_pre_attach_video_route`, and the `attach_and_run` pre-attach plumbing. Verify with `make checks PKG=mbv-gui`.
- [x] 2.2 In `crates/mbv-gui/src/main.rs`, after `core_thread::spawn` and before `TimerClock::new` and `launch`, block on the outcome. On `Err(failure)`, call `refuse_launch` with the failure text. On a closed channel (the core thread panicked), call `refuse_launch` with "the core thread ended before the attach". Do not call `join_core` on either path: it exits 1 on a panicked thread before the report runs (design D1). On `Ok`, log a `gui.startup.attached` startup mark and continue to `launch`. Remove the `ensure_owner` call and its import. Keep the configuration load and its `refuse_launch` before `start_panel_host`. Keep the order `start_panel_host` → `create_event_loop` → `core_thread::spawn`. Verify with `make checks PKG=mbv-gui` and by reading the diff: no `set_var` moved after `core_thread::spawn`.
- [x] 2.3 Update the comments in `main.rs` and `core_thread.rs` that describe the window showing pre-attach states, and the `spawn` rustdoc ("attaches to the Owner, and runs the tick loop for the life of the window"), so that they describe the attach before the window. Verify that `rg -n -i 'pre-attach|attach state' crates/mbv-gui/src/main.rs crates/mbv-gui/src/core_thread.rs` finds only accurate text.

## 3. Remove the window's pre-attach surface (design D4)

- [x] 3.1 Remove `GuiAttachState` (`bridge/frame.rs`), the `attach` field of `GuiSectionBatch` (`bridge/sections.rs`), the `attach` slot and its clear in `sections.rs`, `SentRevisions`, and every use of them in `core_thread.rs` and its tests. Verify with `make checks PKG=mbv-gui`.
- [x] 3.2 Remove the `attach` signal and held revision from `window/sections.rs`. In `window/app.rs`, paint the main content when `connected` holds and nothing before that. Delete `window/components/attach_screen.rs` and its `mod` line. Verify with `make checks PKG=mbv-gui`.
- [x] 3.3 Remove `DialogLook::Screen`, `PopupLook::Screen`, `DialogBody::Waiting`, and the `assets/app.css` rules that only the screen look or the waiting body read. Before each removal, confirm with `rg` that no other user remains. Verify with `make checks PKG=mbv-gui`.
- [x] 3.4 Remove the `attach_failed` case and the `Screen::AttachFailed` fixture from `window/app/tests/paint.rs`, the `Missing`-before-attach rustdoc in `art.rs`, and any test in `crates/mbv-gui/tests/` that asserts an `attach` section. Verify with `make test PKG=mbv-gui`.

## 4. Docs

- [x] 4.1 Rewrite "The launch check and the attach states" in `docs/architecture/gui-client.md` as "The attach before the window". Cover: the core thread attaches before any window, `main` waits for the outcome, a failure is reported and exits 1, why the handshake stays on the core thread (`App` is not `Send`, and a throwaway attach could stop an Owner without stay-alive), and the unchanged spawn order around `set_var`. Remove the text about the `attach` section, the revision hand-over, and the pre-attach screens elsewhere in that file. Update the core-thread line in `crates/mbv-gui/AGENTS.md`. Verify with `make docs-links`.

## 5. Integration

- [x] 5.1 Run `make format`, `make checks`, and `make test`. Verify that all pass.

## Workflow follow-up

- Sync the `gui-client` delta into `openspec/specs/gui-client/spec.md` and archive the change only when the user approves the merge.
