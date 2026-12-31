# Tasks

Read `proposal.md`, `design.md`, and the delta specs before a task. Design sections are cited as D1 to
D10. Core paths are under `crates/mbv-client-core/src/app/`. Run `make format` for each Rust change.
Add only the tests that a task names (`docs/invariants/14-test-ownership.md`).

Groups 2 to 6 move one Service at a time, core and GUI together. `SetupForm`, `services_forms.rs`, and
the old reads stay for the Services that have not moved, until group 7. Until then
`make checks PKG=mbv-client-core` can report dead code in the new module or in the old one. Record it
and go on.

## 1. The lifecycle module

- [x] 1.1 In `state/service_setup.rs`, add `Worker<T>`, `WorkerAnswer<T>`, and `take_answer`, and replace the seven receiver structs in `dispatch/session/service_startup/` with `Worker<T>` in the code and the tests (D8). Verify: `make test PKG=mbv-client-core` passes, and the tests change only in the type name.
- [x] 1.2 Use `take_answer` in the startup drains of `client_drains.rs` (Emby, Subsonic, OPDS), `drain_emby_account_name`, and the startup, catalog, and mark drains of `dispatch/run_loop/drains.rs`. Keep the order, the names, and the rule that a stale catalog or mark answer reports no work (D8). Verify: `make test PKG=mbv-client-core` passes.
- [x] 1.3 Add `SetupService` with `name()`, `SetupAttempt` with `running()` and `saving()`, `SetupStatus`, `SetupFacts`, `SetupSlot`, `RunningAttempt`, and `SetupCompletion<C, E>` (D1, D5), and export the first three through `state::shell_reads`. `SetupCompletion` is `pub`, because `pub` test seams name it. The old `SetupService` in `services_forms.rs` gives way to the new one. Verify: `cargo check` through `make checks PKG=mbv-client-core` reports no error other than dead code.
- [x] 1.4 Add the `AttemptGate` trait on `SetupGate<T>` in `state/service_runtime.rs` and create `dispatch/session/setup_lifecycle.rs` with `App::setup_gate` and the functions of D2, following D3 and D4 for the stale, stopped, and failed paths. Give the slots of all five Services their payload types in `ServiceSetup`. Task 2.1 writes the first test over this code. Verify: the crate compiles; dead code is expected until 2.1.

## 2. Subsonic

- [x] 2.1 Move Subsonic's core half: one check function for Save and Test, `submit_subsonic_setup` and `test_subsonic_setup` with `[String; 4]` (D6), the worker signatures and request (D5), `apply_subsonic_setup_completion` over `settle_setup`, the durable-save failure over `fail_setup`, and `setup_saved` in the commit, replacement, and removal. Delete `open_subsonic_setup*`, `ensure_subsonic_setup_form`, `fill_subsonic_setup_form`, `handle_subsonic_setup_worker_disconnect`, and the four Subsonic setup fields. Update `app_stub/test_reads/subsonic.rs` and the Subsonic tests: in `a_password_that_ends_in_a_space_is_sent_the_same_by_save_and_test`, drain between the Save and the Test. Verify: the `subsonic_setup` and `subsonic_startup` tests pass.
- [x] 2.2 Add `app/tests/setup_lifecycle.rs`, driven by Subsonic's seams, with three tests for the spec `service-management` *A setup attempt always ends*: (a) a Save whose Service is disabled before the answer ends its attempt, and the Service stays Disabled; (b) a Test after a successful Save reaches its worker; (c) a stopped worker frees the form, keeps the Service at Ready, and shows a warning toast, with one `#[case]` for a Save and one for a Test. Verify: the three tests pass.
- [x] 2.3 Move the Subsonic arms of `mbv-gui` `gui_core/gui_settings/services.rs` and `gui_settings_subsonic_setup` in `projection.rs` to the new functions and `setup_status` (D10). Verify: the `gui_settings_subsonic` tests pass.

## 3. OPDS

- [x] 3.1 Move OPDS as 2.1 and 2.3 did for Subsonic, with `[String; 3]`, core and GUI. Delete `open_opds_setup*`, `fill_opds_setup_form`, `handle_opds_setup_worker_disconnect`, `report_opds_setup_failure` (D7), and the four OPDS setup fields. Verify: `opds_setup` and `opds_startup` tests pass after 3.2.
- [x] 3.2 In `app/tests/opds_setup.rs`, change `a_rejected_first_setup_reports_needs_authentication` to assert Not configured, and name it for that (spec `service-management` *A failed Save restores the Service state*). Delete `an_unreachable_server_reports_unavailable`, because its outcome is now the same. Extend `a_rejected_credential_keeps_the_previous_setup` to assert that the KOSync answer stays (D4). Verify: the `opds_setup` tests pass.

## 4. Audiobookshelf

- [x] 4.1 Remove the old Test (D9): `audiobookshelf_test_rx`, its half of `drain_audiobookshelf_worker_events`, `test_audiobookshelf_connection`, `AudiobookshelfCompletionKind` with the toast it selected, and the five `ServiceActionIntent` variants with their labels, their arms in `route_service_action`, and their arms in the bridge's `GuiServiceActionIntent`. In `services_settings_lifecycle.rs`, make `a_save_over_a_different_server_replaces_the_setup` build its attempt with no `RepairEmby` action. Verify: `make checks` finds no use of a removed name.
- [x] 4.2 Move Audiobookshelf as 2.1 and 2.3 did, with `[String; 2]`, core and GUI. Delete `open_audiobookshelf_setup*`, `fill_audiobookshelf_setup_form`, `set_audiobookshelf_setup_form_fields`, `handle_audiobookshelf_setup_worker_disconnect`, the four setup and Test fields, and the unused seams `seed_audiobookshelf_setup_worker_gone_for_test` and `audiobookshelf_setup_receiver_present_for_test`. Move the three Audiobookshelf tests of `services_settings_lifecycle.rs` to `submit_audiobookshelf_setup(fields)`. Verify: those tests and `audiobookshelf_runtime` pass.

## 5. Emby

- [x] 5.1 Move Emby's core half as 2.1 did, with `[String; 4]`: `EmbySetupCandidate` carries the levels from the submit to the commit and to `replace_emby_setup` (D5), and an empty password still picks the saved-credential worker for both actions. Keep `apply_emby_setup_completion_without_network`. Delete `open_emby_setup`, `fill_emby_setup_form`, `set_emby_setup_form_fields`, `handle_emby_setup_worker_disconnect`, and the four Emby setup fields. `retry_emby` keeps its two state changes and opens nothing. Move `emby_committed_fields` beside `emby_setup_committed`, its last reader. Verify: `make checks PKG=mbv-client-core` reports no error other than dead code.
- [x] 5.2 Move the Emby tests: `services_settings_lifecycle.rs`, `service_enable.rs`, and the seams in `app_stub/test_reads/emby_service.rs`. The refusal and attempt assertions read `setup_status`. In `unavailable_emby_without_secret_offers_setup_instead_of_placeholder_auth`, drop the form assertion and rename the test for the state it asserts. Verify: those tests pass.
- [x] 5.3 Move the Emby arms of the GUI (D10). Replace `stub_app_with_running_emby_setup_form` with a stub that starts a Test through `test_emby_setup` with a held sender, so the attempt still runs, and keep the GUI test that no frame carries the password. In `tests/core_thread/settings/commands.rs`, assert the Saving attempt from `setup_status` in place of `setup_server_url_for_test`, `setup_busy_for_test`, and `setup_generation_started_for_test`, and delete those three seams. Verify: the GUI `settings` tests pass.

## 6. Snapcast

- [ ] 6.1 Move Snapcast's core half as 2.1 did, with `[String; 11]`: both actions take every field, so Test reads its certificate fields from its own argument (D6). `restore_snapcast_setup_attempt` gives way to `fail_setup`, which re-adopts the worker (D4). Delete `open_snapcast_setup*`, `snapcast_form`, `fill_snapcast_setup_form`, `close_snapcast_setup_form_when_ready` and its call in `snapcast_events.rs`, `handle_snapcast_setup_worker_disconnect`, and the four Snapcast setup fields. The confirmed removal does not touch the attempt. Verify: `make checks PKG=mbv-client-core` reports no error other than dead code.
- [ ] 6.2 Move the tests in `snapcast_setup.rs`, `snapcast_setup/snapclient.rs`, and `preferences.rs`. Delete `the_submitted_form_closes_once_the_service_reports_ready` (D1) and the two Snapcast keystroke tests, because the Emby pair owns that contract in the shared code. `a_failed_resubmit_rolls_back_to_the_state_at_the_submit` asserts only the state after the drain. Keep `failed_save_does_not_swallow_later_test_reports` and drop its form assertions. Verify: the `snapcast_setup` tests pass.
- [ ] 6.3 Move the Snapcast arms of the GUI, and remove the five unread fields from `GuiSettingsSnapcastSetupProjection`, the bridge's `GuiSettingsSnapcastSetup`, and the test fixtures that name them (D10). Verify: the GUI `settings` tests pass.

## 7. Remove the old form

- [ ] 7.1 Delete `services_forms.rs`, `SetupFormDraft`, `SnapcastSetupDraft`, the five `*_setup_draft`, five `*_setup_saved_count`, five `*_setup_form_present`, five `clear_*_setup_refusal`, and `ensure_services_setup_forms` in the core and in `mbv-gui` `gui_core/gui_settings.rs`. Verify: `rg "SetupForm\b|SetupFormDraft|setup_form_present|ensure_services_setup_forms" crates` finds nothing.
- [ ] 7.2 Delete `GuiSetupService` and `GuiSetupAttempt` from `gui_core` and use the core's `SetupService` and `SetupAttempt` at their uses. The bridge keeps its own `GuiSetupService` and converts to the core type (D10). Verify: `make checks PKG=mbv-gui` passes.

## 8. Integration check

- [ ] 8.1 Run `make format-check`, `make checks`, `make test`, and `make docs-links`, and fix every failure. Verify: all four pass.

## Workflow follow-up

- Run `make check-code-file-lines` just before a push.
- Sync the delta specs and archive the change only when the user approves the merge, as the last commit before it.
