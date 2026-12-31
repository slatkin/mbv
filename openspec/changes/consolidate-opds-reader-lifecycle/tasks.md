# Tasks

Read `design.md` in full before you start. `mbv-gui` does not build between tasks 1.2 and 2.2. From task 3.1 to task 5.3, `make checks PKG=mbv-gui` reports the new module as dead code; this is expected, and no task may suppress it.

If `colocate-service-runtimes` has landed, `OpdsLibraryState` is in `state/services/opds/library.rs` and `App` reaches it as `opds.library`. Make the same edits there.

## 1. The core holds one reading (design D4, D5)

- [ ] 1.1 In `crates/mbv-client-core/src/app/state/opds_library.rs`, add `OpdsReadingId` with its `for_test` seam and `OpdsReading`. Replace `reader`, `reader_position`, `reader_moved`, `reader_serial`, and `reconciling` with `reading: Option<OpdsReading>`, and update `clear`. Export both types beside `OpdsReaderBook` in `app.rs` and `lib.rs`. Verify that the file has no removed field name; the crate builds again after 1.2.
- [ ] 1.2 In `dispatch/opds/{reader,progress,catalog,worker}.rs`, make the id from the Read's request serial, replace the three accessors with `App::opds_reading()`, and give `record_opds_reader_position` and `close_opds_reader_book` the reading id. Retire `settling` when a different position is reported. Remove `OpdsReconciled` and the unused fields of `OpdsReconcileAsk`. Update the comments that name removed fields. Verify with `make checks PKG=mbv-client-core`.
- [ ] 1.3 Update `app/tests/opds_reading.rs` and `app/tests/opds_reading/progress.rs` for the new accessors. Add one test for each of these contracts: *a position reported for a replaced reading does not change the open book's record*, and *a Close for a replaced reading leaves the open book open*. Keep `a_record_that_answers_after_the_reading_moved_settles_nothing`. Verify with `make test PKG=mbv-client-core`.

## 2. The bridge carries the reading (design D5)

- [ ] 2.1 In `crates/mbv-gui`, change `GuiReaderFrame::read` to `reading: OpdsReadingId` in `bridge/frame/reader.rs`. Add `reading` to `GuiReaderCommand::ReportProgress` and `Close`, and use `App::opds_reading()` in `gui_core/gui_reader.rs`. The crate builds again after 2.2.
- [ ] 2.2 Add `reading: OpdsReadingId` to `ReaderMount`. In `window/app/reader_wiring.rs`, send it with each report and with Close, and compare it in `use_reader_mount` where the code compares the serial. Change no other behaviour here, because group 5 replaces that function. Update the affected tests. Verify with `make test PKG=mbv-gui`.

## 3. The pure state machine (design D2, D3)

- [ ] 3.1 Add `window/app/reader_lifecycle.rs` with the types, `step`, and `view` of design D2 and D3. It must import nothing from `dioxus_native`. Give each transition rule a comment that says why it exists. Verify that `make test PKG=mbv-gui` builds and passes.
- [ ] 3.2 Add `reader_lifecycle/tests.rs` with an `rstest` case table for the `Sections` rules 1 to 9: start state, facts, expected mount step, and expected view. Include these cases: a new format of the open book gives `Open`; a dismissed reading gives `Keep` and stays hidden; a settled position gives `Seek` when not moved and `Keep` when moved, and shows no parked reader; a new reading under an open screen stays hidden and shows when the screen closes; a new reading and a new screen in one batch end parked. Cite PR #1166 on the cases that replace its regression tests. Verify with `make test PKG=mbv-gui`.
- [ ] 3.3 Add a second case table for the presses. Include these cases: another destination and back resumes with Focus mode off; the book's own destination parks and a later return does not resume; a press away and back before any batch resumes; a new reading under an open screen, then a press on its own destination, then a batch without the screen, shows the reader; an unrelated batch with the old destination after a press changes nothing; `Close` gives `Drop`. Add one test that `home` follows the `TabIdentity` and not a tab position. Verify with `make test PKG=mbv-gui`.

## 4. Focus mode has one owner (design D9)

- [ ] 4.1 In `window/components/reader/keys.rs`, remove `ReaderKeys::focus` and `toggle_focus`, and add `ReaderRequest::ToggleFocus` for `f`. In `components/reader.rs`, answer that request and the toolbar toggle with `on_focus(!focus_mode)`, paint from the `focus_mode` prop, and remove the `followed` effect. In `reader_wiring.rs` and `render.rs`, pass the slot's focus to `ReaderHost`. The program code builds here; the tests build again after 4.2.
- [ ] 4.2 Update the tests that read `ReaderKeys::focus`: `f_toggles_focus_mode` and the test that calls `toggle_focus` in `gui_core/input/tests/reader_keys.rs`, `the_toolbars_press_moves_the_state_the_keys_move` and `a_size_press_reports_the_reader_settings_once` in `components/reader/tests/keys.rs`, and `the_focus_control_flips_the_readers_focus_mode` in `components/reader/tests/pages.rs`. Delete one if it repeats the contract of another. Verify with `make test PKG=mbv-gui`.

## 5. The thin adapter (design D7, D8, D10)

- [ ] 5.1 In `reader_wiring.rs`, build `use_reader_window` and `ReaderWindow` over the three signals, with `sections_changed`, `press`, `show_library`, `resume`, `set_focus`, `close`, and `report`, and carry out the mount steps of design D7. Add `seek` to `ReaderMount`. Do not remove the old functions yet. Verify with `make test PKG=mbv-gui`.
- [ ] 5.2 In `render.rs`, key `ReaderHost` by reading and seek, and move `slot_screen`, `reader_columns`, and `ReaderColumn` to `ReaderView`. In `reader_wiring.rs`, make the progress sink report through `ReaderWindow::report` and take the position that `keys` holds at mount. In `components/reader.rs` and `keys.rs`, remove the reseed effect, `seeded`, and `ReaderKeys::reseed`. The crate builds again after 5.3.
- [ ] 5.3 In `app.rs`, make the handle before `use_window_drain`, give it to `Drain`, and call `press` from `on_destination_opened`. In `drain.rs`, call `sections_changed` directly after `apply_batch`. In `key_router.rs`, gate `route_reader_key` on `ReaderView::Showing` and remove `reader_step`. Delete `use_reader_navigation`, `use_reader_mount`, `use_reader_reset`, `destination_pressed_for_reader`, `provide_reader_window`, `ReaderSlot`, and `ReaderTabState`. Keep `app.rs` under 800 lines (it has 797 now). The program code builds here; the tests build again after 5.5.
- [ ] 5.4 Rework `reader_wiring/tests.rs`. Remove the three tests whose contracts moved to group 3: `a_read_of_the_held_book_shows_the_reader_again`, `a_settled_position_never_lifts_the_reader_over_a_screen`, and `destination_presses_park_resume_and_tab_between_reader_and_library`. Keep the sink tests. Add headless tests for these contracts: *a settled position reaches the state the reader paints, showing or parked, and keeps the text size*; *a Read of another format mounts the new document*; *a position that waited before a Seek is not reported*. These tests run after 5.5 makes the test target build again.
- [ ] 5.5 Rework `app/tests/reader.rs` to use `ReaderView`: keep the layout case table, the slot paint test, and `the_readers_controls_write_the_windows_reader_slot`, and delete the reset host with its three tests and `a_reader_that_closes_or_yields_holds_no_focus`. In `gui_core/input/tests/reader_keys.rs`, replace the three slot-gate tests with one test each for a reader that shows and a reader that does not. Verify with `make test PKG=mbv-gui` and `make checks PKG=mbv-gui`.

## 6. Docs

- [ ] 6.1 Update `docs/invariants/48-a-settled-position-never-moves-a-reading.md`: the scope, the two rules in terms of the reading identity and the lifecycle, how the code upholds them, and the names of the tests that own them. Verify with `make docs-links`.
- [ ] 6.2 In `CONTEXT.md`, add the term *Parked book* as a `###` heading after *Ebook Reader*, with an *Avoid* line, and link it from *Ebook Reader*. In `docs/architecture/gui-client.md`, add a short section on the reader: what the core owns, what `ReaderLifecycle` owns, and where the machine steps. Name the reader's step in *The key routing order*. Verify with `make docs-links`.

## 7. Integration checks

- [ ] 7.1 Run `make format`. Then verify that `rg 'reader_serial|reader_moved|reader_position|ReaderSlot|ReaderTabState|use_reader_reset|use_reader_navigation|use_reader_mount|destination_pressed_for_reader' crates docs CONTEXT.md` finds only `record_opds_reader_position`.
- [ ] 7.2 Run `make checks`, `make test`, `make ast`, `make format-check`, `make docs-links`, and `make check-code-file-lines`. Fix every failure.
