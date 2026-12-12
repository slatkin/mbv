# Tasks

Read `design.md` first (D1-D6). Run `make format` after each Rust change. Run
`make checks PKG=<package>` and `make test PKG=<package>` for the packages a
group touches. A task that leaves a later task's call sites uncompiled records
that in its own line.

## 1. `MarkRange` in `mbv-surfaces` (D1, D3)

- [x] 1.1 Add `crates/mbv-surfaces/src/list/mark_range.rs` with `MarkRange<T: Clone + Eq + Hash>` (fields `MarkSelectionState<T>`, `frozen`, `anchor`) and the rules `select`, `toggle`, `extend_to(key, order, fallback)`, `set`, `retain(order, reanchor)`, `clear`, and read accessors. Declare it in `list.rs` and re-export it beside `MarkSelectionState`. Use a `HashSet` built once per call so no rule loops `contains` over the order. Verify: `make checks PKG=mbv-surfaces` passes.
- [x] 1.2 Add `crates/mbv-surfaces/tests/list/mark_range.rs` (register it in the `list` test module). One test per rule from D1: plain press, toggle (including the absent-key no-op and the empty-result anchor clear), extend with the frozen set, extend with a vanished anchor (resets marks, frozen, and anchor), extend with the `fallback` start, box set, and retain with and without `reanchor`. Verify: `make test PKG=mbv-surfaces` runs the new tests green.
- [x] 1.3 Switch `MediaList` (`media_list.rs`, `media_list/selection.rs`) to hold one `MarkRange<Target>` in place of `multi_selection`, `selection_anchor`, and `frozen_selection`. Keep `live_range`, visual mode, `select_all`, and the `MarkSelection` impl (its `after_mark_mutation` behavior unchanged). Pass the cursor row as `fallback` and `reanchor`. Add the `Hash` bound to the impl blocks that need it. Fix `set_content`'s anchor and mark prune (`media_list.rs:581-625`) to call `retain`. Verify: `make test PKG=mbv-surfaces` passes; the `Queue` tests in `mbv-surfaces/tests/media_list/` still pass.
- [x] 1.4 In `mbv-surfaces/tests/media_list/tests.rs` and `src/media_list/selection.rs` tests, delete each test whose claim `mark_range.rs` tests now own. Keep the tests for cursor, visual mode, `select_all`, and live range. Verify: `make test PKG=mbv-surfaces` passes and no deleted claim lacks an owner in `mark_range.rs`.

## 2. `ListMarks` over `MarkRange` (D2, D3)

- [x] 2.1 Rewrite `crates/mbv-gui/src/gui_core/gui_client_state/marks.rs` so `ListMarks` holds `HashMap<GuiListId, MarkRange<GuiRowKey>>` and calls the shared rules. Keep `new`, `lists`, `select`, `toggle`, `extend_to`, `set`, and `retain_painted`, and keep the rule that an entry with no mark and no anchor is dropped. Delete `MarkSet` and `prune`'s copies of the rules. Verify: `make checks PKG=mbv-gui` passes and `rg "contains" crates/mbv-gui/src/gui_core/gui_client_state/marks.rs` shows no loop-in-loop `contains`.
- [x] 2.2 In the `marks.rs` tests, delete the three rule tests that `mark_range.rs` owns (`a_shift_press_extends_from_the_row_a_plain_press_named`, `a_shift_press_keeps_the_rows_a_ctrl_press_marked`, `a_box_replaces_the_rows_the_marks_held`). Add one test for `retain_painted` that drops a list the window no longer paints and keeps an anchor-only list that it paints, if no test owns that. Verify: `make test PKG=mbv-gui` passes, including `the_press_modes_mark_rows_and_only_a_plain_press_runs_the_destination_press` in `core_thread/intents/tests.rs`.
- [x] 2.3 Update `docs/architecture/gui-client.md` (the list-marks paragraph near line 521) and `CONTEXT.md` (*Mark*) to name `MarkRange` as the owner of the range rules for `MediaList` and `ListMarks`. Update `docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md` scope only if it names the mark store. Verify: `make docs-links` passes.

## 3. `Pick<K>` (D5)

- [x] 3.1 Add `crates/mbv-gui/src/gui_core/gui_library/pick.rs` with `Pick<K>` (private `Option<K>`; `set`, `clear`, `resolve`, `saved`) and declare it in `gui_library.rs`. Add one test that owns the rule: a stored pick resolves only while `listed` accepts it, and resolves again when the row returns. Verify: `make test PKG=mbv-gui` runs the new test green.
- [x] 3.2 Convert the entry-list destinations: `feeds.rs` (`picked_entry`), `podcasts.rs` (`picked_episode`), `audiobooks.rs` (`picked_book`), with their projections `feeds_projection.rs:346`, `podcasts_projection.rs:324`, `audiobooks.rs:183`, and `audiobooks_projection.rs:226-227`. Delete `picked_if_listed` from `entry_list.rs`. Verify: `make checks PKG=mbv-gui` shows no `picked_if_listed` reference and these destinations' stale-pick tests pass.
- [x] 3.3 Convert Emby and favourites: `emby.rs` (`picked_row`) with `emby_projection.rs:434-437`, and `favourites_picks` (`state.rs:200`) with `favourites.rs:105-108`. Update the stale doc comment at `emby.rs:55-59` (a stale row no longer falls back to the first row). Verify: `the_select_action_stores_the_picked_row_and_ignores_a_stale_id` and the favourites tests pass.
- [x] 3.4 Convert Home and shows: `home_selection` (`state.rs:157`) with `home.rs:395-397`, and `tv.rs` `series_id` and `row` with `shows_projection/items.rs:137-170`. Update the stale comment at `shows_projection.rs:230`. Verify: both `a_stale_selection_leaves_no_hero` tests (home and shows) pass.
- [x] 3.5 Convert Music: `music_kept_albums` and `music_artist_pages` (`state.rs:120`, `:144`) with `projection/music_hero.rs:76-79` and `:114-127`. Leave `music_track_picks` as is (design Non-Goals). Convert the launch-state save and restore reads in `ensure.rs` and `launch.rs:515-520` to `saved()`/`set`. Verify: `no_kept_album_shows_no_hero`, `a_kept_album_the_destination_lost_shows_no_hero`, and the Music hero tests pass, and `make test PKG=mbv-gui` passes in full.
- [x] 3.6 Delete the per-destination stale-pick tests that `pick.rs`'s test now owns only if each destination test asserts nothing but the rule. Keep a destination test that asserts its own contract (the stored pick, the Hero, a stale id that changes nothing). Update `docs/architecture/gui-client.md` to say a destination reads its pick only through `Pick::resolve`. Verify: `make test PKG=mbv-gui` and `make docs-links` pass.

## 4. One mute sender (D4)

- [ ] 4.1 In `crates/mbv-client-core/src/app/state/playback_target/local.rs`, add the one `App` method that sends `PlayerCommand::SetMute(self.mute_on)` to the owner `Player` it takes. Make `reconcile_owner_mute` call it; keep its memo and generation rule. Verify: `a_lost_mute_push_is_repeated_once_per_run_generation` and `an_unmuted_gui_leaves_an_unmuted_owner_alone` pass.
- [ ] 4.2 Route the six post-play sites through the method: `dispatch/actions.rs` (`play_items_routed`, `play_series_continuation`, `play_single_item`, `submit_queue_item`), `dispatch/queue/pending_playback.rs` (`start_pending_queue_playback`, which targets `queue_owner_player(playing_queue_link())`), and `music/intents.rs` (`play_subsonic_music`). Route `toggle_command_mute` after it flips `mute_on`. Leave the remote-sent `SetMute` in `dispatch/session/ws_event.rs` and the daemon's `ws.rs` as they are. Verify: `rg "SetMute" crates/mbv-client-core/src` shows `PlayerCommand::SetMute(` only inside the one method and the remote-sent arm, and `a_resting_queue_play_mutes_the_shown_local_owner_not_the_peer` passes.
- [ ] 4.3 Add one test in `playback_target/local/tests.rs` for a cold-start play with mute on: `mute_on` is true; the play sends `SetMute(true)`; adopting `{active: false}` sends nothing; adopting `{active: true, muted: false}` sends `SetMute(true)` once, and a second report of the same generation sends nothing. Use the mock player seam the neighboring tests use. Verify: `make test PKG=mbv-client-core` passes with the new test green.
- [ ] 4.4 Update `docs/invariants/42-the-gui-mute-is-applied-to-the-owner-that-plays.md`: "How the code upholds it today" names the one sender method and says the post-play push and the reconcile both call it. Verify: `make docs-links` passes.

## 5. Integration

- [ ] 5.1 Run `make format`, `make checks`, and `make test`. Fix every failure in this change's files. Verify: all three exit 0 and the nextest run stays inside the `local` profile cap.
- [ ] 5.2 Run `make check-code-file-lines` and `make docs-links`. Verify: both exit 0; no touched file exceeds 800 lines (`app_struct.rs` and `emby_projection.rs` are the near cases).

## Workflow follow-up

- Archive the change only when the user approves the PR for merge, as the last commit before the merge (`AGENTS.md`, Workflow 5).
