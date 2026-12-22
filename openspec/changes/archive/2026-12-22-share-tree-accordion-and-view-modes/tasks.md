# Tasks

Group 1 breaks the `mbv-gui` build until group 2 lands. Group 2 expects this.
Groups 3 and 4 touch no config type, so they build once group 2 is done.

## 1. Launch file: one `view_modes` list (`mbv-config`)

- [x] 1.1 In `crates/mbv-config/src/gui_launch_state.rs`, replace `GuiLaunchMoviesMode` and `GuiLaunchMoviesViewMode` with `GuiLaunchViewMode { destination: TabIdentity, mode: String }`. Replace the `movies_view_modes` field with `view_modes: Vec<GuiLaunchViewMode>`, marked `#[serde(default, alias = "movies_view_modes")]`, with a doc comment that names the old field. Update the `Default` value, the `lib.rs` exports, and every `GuiLaunchState` literal in `crates/mbv-config`. Verify: `make checks PKG=mbv-config` passes.
- [x] 1.2 Update the contract test of the launch file's round trip in `crates/mbv-config/src/tests/gui_launch_state.rs` (and the public-API copy in `tests/config/gui_launch_state.rs`) to use `view_modes`. Add one test that loads a file with a `movies_view_modes` entry (`{ destination, mode: "flat" }`) and expects one `view_modes` entry. The test guards the earlier-build file contract in `spec delta gui-client`. Verify: `make test PKG=mbv-config` passes.

## 2. GUI: one per-destination view-mode store

- [x] 2.1 In `gui_client_state`, add `GuiViewModes` (a `Vec<(TabIdentity, String)>` in first-set order) with `get(&TabIdentity) -> Option<&str>`, `set(TabIdentity, &str)`, `iter()`, and `clear()`. Replace the `movies_view_modes` field of `GuiClientState` with `view_modes: GuiViewModes`. Verify: the type compiles in its crate (the crate may not build yet).
- [x] 2.2 In `movies_projection.rs`, make `movies_view_mode` read `view_modes.get(identity)` through `GuiMoviesViewMode::from_key` with a Grouped default, and `apply_movies_view_mode` write `mode.key()`. Verify: the Movies grouped tests in `gui_core/tests/gui_library/movies_grouped.rs` that switch mode still pass in group 4's full run.
- [x] 2.3 Add `launch/view_modes.rs` with the save (store to `GuiLaunchViewMode` entries, all destinations, in store order) and the restore (install an entry only when the session holds none for that destination). Wire both into `gui_launch_state` and `open_gui_launch_destination` in `launch.rs`. Delete the view-mode half of `launch/movies.rs`, `launch_mode()`, and `mode()`. Verify: `rg "GuiLaunchMoviesMode|movies_view_modes" crates --glob '!**/mbv-config/**'` returns only the `alias` doc comment.
- [x] 2.4 Make `reset.rs` clear `view_modes`. Update `gui_core/tests/gui_library/launch/movies.rs`, the `GuiLaunchState` literals in `gui_library_feeds.rs`, `tests/core_thread/launch.rs`, and the reset test, so each reads `view_modes`. Keep one test of a saved Flat mode that restores, and one test that a saved key no Movies view offers opens Grouped. Verify: `make test PKG=mbv-gui` passes for the launch and reset tests.

## 3. GUI: one accordion section type, store, and row

- [x] 3.1 Add `gui_library/tree_accordion.rs` (module file plus declaration in `gui_library.rs`) with `AccordionTree`, the markers `ShowsTree` and `MoviesTree`, `GuiTreeSection<T>` (`new`, `group`, `key`, `from_key`, `row_id`, `from_row_id`, `title`), `GuiOpenSections<T>` (`open`, `set`, `report`, `seed`, `entries`, `clear`), and the one `band_row`. Keep the row-id prefixes `shows-section:` and `movies-section:`. Add one unit test in `tree_accordion/tests.rs`: a section's row id parses back to the same section, and a row id with the other tree's prefix parses to none. Verify: `make test PKG=mbv-gui` runs the new test green.
- [x] 3.2 Make `GuiShowsSection` and `GuiMoviesSection` aliases of `GuiTreeSection<..>`. Delete the two enums and their impls from `shows_projection/keys.rs` and `movies_projection/keys.rs`. Change every `::Group(group)` constructor to `::new(group)`. Verify: `make checks PKG=mbv-gui` passes.
- [x] 3.3 Replace `shows_open_sections` and `movies_open_sections` in `GuiClientState` with `shows_open` and `movies_open` (`GuiOpenSections`). Change their readers (`shows_projection.rs`, `movies_projection.rs`), the two `OpenCollection` handlers (`shows_projection/resolve.rs`, `movies_projection/resolve.rs`) to `report`, the two Find in Library sites (`find/shows.rs`, `find/emby.rs`) to `set`, and `reset.rs` to `clear`. Verify: `make test PKG=mbv-gui` passes, including `find_in_library` and `movies_grouped`.
- [x] 3.4 Delete Shows' `section_row` and Movies' `band_row`. Call the shared `band_row` from `shows_projection/neutral/rows.rs` and `movies_projection.rs`. Verify: `rg "fn section_row|fn band_row" crates/mbv-gui/src/gui_core/gui_library/shows_projection crates/mbv-gui/src/gui_core/gui_library/movies_projection.rs` returns nothing, and the Shows neutral tests pass.

## 4. GUI: one launch entry builder and restore

- [x] 4.1 Add `launch/accordion.rs` with `accordion_entries` and `restore_accordion_entry` as in design D4 (including `names_moved_summary_band` and the keep-the-session's-section rule). Verify: it compiles with the two call sites of 4.2.
- [x] 4.2 Move Shows' `restore_shows_entry` and `gui_launch_shows_entries` out of `launch.rs`, and delete `launch/movies.rs` (`gui_launch_movies_entries`, `restore_gui_launch_movies_entry`). Call the shared functions from `gui_launch_state` and from the Shows and Movies arms of `restore_gui_launch_entry`. Keep the `is_movies_library` check in the Movies caller. Verify: `make test PKG=mbv-gui` passes the open-section launch tests (`launch/summary.rs`, `launch/movies.rs`, `tests/core_thread/launch.rs`), and `wc -l crates/mbv-gui/src/gui_core/gui_library/launch.rs` is below 800.
- [x] 4.3 Run `make format`, then `make checks`. Verify: both pass with no lint suppression added.

## 5. Docs

- [x] 5.1 Add one bullet to "How the code upholds it today" in `docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md`: the accordion section helper (`tree_accordion.rs` and `launch/accordion.rs`) owns the section trio, the section row, the open-section store, and the launch entry for the letter-group trees. Verify: `make docs-links` passes.
- [x] 5.2 Verify that no wiki page names a removed item: `rg "movies_view_modes|GuiLaunchMoviesMode|shows_open_sections|movies_open_sections" docs openspec/specs CONTEXT.md` returns no match outside `docs/plans/`.
