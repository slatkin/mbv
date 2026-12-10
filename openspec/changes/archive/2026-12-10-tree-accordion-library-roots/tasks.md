# Tasks

## 1. Remove the Library Status bar and the PREFIX label

- [x] 1.1 Delete `window/components/library_status_bar.rs` and its mount in `window/components/library.rs`, so the list reaches the bottom of the Library column (design D8). Verify: `make checks PKG=mbv-gui` passes and `rg LibraryStatusBar crates/mbv-gui` finds nothing.
- [x] 1.2 Remove the location segments that only the bar read: `GuiLibrarySection.location` and each destination's `location()` builder in `gui_core/gui_library/*`, with their tests. Verify: `make test PKG=mbv-gui` passes.
- [x] 1.3 Remove the PREFIX label from `queue_footer.rs` and `settings_status_bar.rs`, and `GuiStatusBar.prefix_armed` when no reader stays. Prefix mode in the core does not change. Update the footer and Settings status line tests that assert the label. Verify: `make test PKG=mbv-gui` passes and `rg -i prefix crates/mbv-gui/src/window/components/{queue_footer,settings_status_bar}.rs` finds no label.

## 2. Remove Expand all and Collapse all

- [x] 2.1 Remove `expand_all` and `collapse_all` from `GuiListHeaderFrame`, their header controls in `list/library/header.rs`, `GuiListHeaderAct::ExpandAll`/`CollapseAll` and every dispatch arm for them, and `write_expand_all`/`write_collapse_all` in `tree.rs` with their tests (design D8). Verify: `make checks PKG=mbv-gui` and `make test PKG=mbv-gui` pass.

## 3. Accordion in the tree level

- [x] 3.1 Build the parent index (expandable row key → parent key) in `tree/rows.rs`'s build from the frame's rows, and carry it on `TreeRows` (design D1). Verify: a unit test in `tree/tests.rs` over a three-depth frame names each row's parent.
- [x] 3.2 Make an open write in `write_toggle` close the key's siblings: remove them from `open` outside a filter, add them to `filter_closed` under a filter (design D1). Route `intent_sink`, `key_toggle`, and `key_activate` through the index. Verify: unit tests own the contracts "an open closes open siblings at the same parent and leaves their descendants' state" and "an open under a narrowing filter shuts the filter-opened siblings".
- [x] 3.3 Add the one-shot scroll anchor for the opened row (design D2). Verify: a unit test on the anchor arithmetic: a sibling above with N rows closes, and the opened row's offset in view stays the same.
- [x] 3.4 Confirm the Playlists mirror and the window's accordion agree: a second playlist open leaves one open key in the window state. Verify: extend the existing Playlists tree test in `window/components/playlists.rs` tests or `tree/tests.rs` with that one case.

## 4. Pinned rows

- [x] 4.1 Add `tree/pinned.rs` with the pure `pinned_chain(rows, layout, top) -> Vec<usize>` (design D3). Verify: `#[case]` table tests for: no open node in view (empty), one open root scrolled past (one row), nested root and branch scrolled past (two rows, outermost first), the node's own row in view (empty), scrolled past a node's last row (that row drops).
- [x] 4.2 Paint the band in `LibraryTreeView`'s shell: `position: relative` shell, absolute band at the viewport's top with an opaque fill, each row through the row painter as in the list, with a press target only and no region mark. The band handles the wheel (design D3). Verify: a component test in `tree/tests.rs` scrolls a tree past an open root and finds one `data-tree-pinned` row whose title matches the root; a component test sends a wheel event to the band and checks the new scroll offset.
- [x] 4.3 A press on a pinned row sends `Toggle(key, false)` and scrolls the row under its ancestors' pinned rows; it sends no `Press` (design D4). Verify: a component test asserts the sent acts and the new scroll offset.
- [x] 4.4 Make `reveal` and the rail jump add the band's height to the target offset, so a target lands below the band. Verify: extend the existing `reveal` test with a pinned band of one row.

## 5. Music collection rows

- [x] 5.1 Add `GuiRowRole::Collection` to `bridge/frame/list.rs`, with every exhaustive match updated: the base paints it with no hover controls other than Expand/collapse, no menu, no drag (design D5). Verify: `make checks PKG=mbv-gui` passes.
- [x] 5.2 In `tree/paint.rs`, treat `Collection` as an item row for the filter and the open chain, and reset the swatch, well, and sibling counts on it. A `Collection` row drops a pending letter heading. A `Collection` row paints through the top-level row painter (design D5). Verify: unit tests own "a collection's artist roots get the root group and tray under an open collection" and "a filter match under a closed collection opens it" and "closed collections paint no letter heading".
- [x] 5.3 Change the Music projection to one artist list per collection (design D6): read every collection's loaded group albums, drop the checked-set read, keep the load timing (every collection loads when Music opens). Verify: a core test over two collections that share an artist builds two artist lists, each with only its own albums.
- [x] 5.4 Emit the Music frame with `Collection` rows and collection-prefixed keys one depth deeper; emit the old shape for a destination with no collections (design D5). Verify: `music/neutral.rs` tests cover an aggregate (library rows), a grouped single library (group rows), and an album-only library (no collection row).
- [x] 5.5 Resolve collection-prefixed keys in `music/resolve.rs`: an artist row acts on its own collection's albums. `ShowArtist` and the stored artist-page pick carry the collection, and the picked row keys carry the prefix (design D5). Verify: resolve tests own "Play on an artist under Jazz queues only Jazz albums" and "a press on an artist under Soul shows only its Soul albums and marks that row".
- [x] 5.6 A press on a collection row picks nothing and does not change the Hero. Verify: a resolve test asserts no pick command for a `Press` on a collection key.
- [x] 5.7 Add `GuiListAct::OpenCollection`. The tree sends it when the open collection changes. The Music core keeps the value and asks again for a failed collection (design D6, D10). Verify: tree tests own "an Enter open reports the collection" and "a toggle under the filter reports nothing"; a core test owns "opening a failed collection asks again once".

## 6. The rail inside the open collection

- [x] 6.1 (Amended after live test, see D7.) Scope the rail to the open collection of the first row in view, and hide it when there is none (design D7). Verify: unit tests on the rail-scope function own: no open collection (no rail), view inside Jazz (Jazz letters only; letters without a Jazz artist disabled), view above the open collection (no rail), a tree without collection rows (rail as today).

## 7. Remove the Music collection dropdown and restore the open collection

- [x] 7.1 Remove the Music `collections` choice from the header frame, `COLLECTIONS_CHOICE_ID`, `GuiCollectionTarget::Music`, and the Music arms of the collection commands; keep the other destinations' dropdowns (design D8). Change the Music filter placeholder to name the destination. Verify: `make checks PKG=mbv-gui` passes and the Podcasts and Feeds dropdown tests pass unchanged.
- [x] 7.2 Move the Music Hero pick to one kept album per Music destination; opening or closing a collection does not change it; a missing album falls back to the first album of the first collection (spec "Music keeps its last picked album"). Verify: core tests own the fallback and "a collection open keeps the Hero".
- [x] 7.3 Save and restore the open collection and the kept album through the existing launch entry (design D9): one key opens it; zero or several keys open nothing. The Music frame carries `open_seed`, and the window applies it one time (design D10). Verify: `crates/mbv-gui/tests/core_thread/launch.rs` and `gui_core/tests/gui_library/launch.rs` cover one saved key, an old two-key entry, and a key the destination no longer holds; a window test shows that the seed opens the saved collection, and that a collection the user closed stays closed.

## 8. Docs

- [x] 8.1 Update `CONTEXT.md`: remove *Library Status bar*; narrow *Collection dropdown* to the non-Music destinations; update *Letter rail*, *Tree list*, *Artist root*, *Member library*, and *GUI Library panel*; add *Collection row* and *Pinned row* as `###` terms. Verify: `make docs-links` passes.
- [x] 8.2 Update `docs/architecture/gui-client.md` and `crates/mbv-gui/AGENTS.md` for the accordion write, the pinned band (and why not sticky), the collection row role, the rail scope, and the removed bar. Verify: `make docs-links` passes.
- [x] 8.3 Run `make format`, `make checks`, `make test`, and `make check-code-file-lines`; split any file the change pushed past 800 lines along its responsibility seams. Verify: all four pass.

## Workflow follow-up

- Sync the deltas into `openspec/specs/`, update `## Related` in `gui-tree-navigation` and each changed spec, and archive the change only when the user approves the merge.
