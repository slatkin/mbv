# Tasks

Design decisions D1 to D9 and the decisions Q1 to Q10 are in `design.md`.

## 1. Shared colour source

- [ ] 1.1 Create `crates/mbv-gui/src/window/swatch.rs` and move `SWATCH_TOKENS`, `swatch_index`, `swatch_var`, and their tests (`swatch_var_wraps_from_blue`, the swatch half of `every_token_names_a_stylesheet_property`) there from `window/components/tree_rail.rs` (D1). Register the module in `window.rs`. Point `tree/branch.rs` at `crate::window::swatch`. `tree_rail.rs` keeps the rail and its own token test. Verify: `make checks PKG=mbv-gui` and `make test PKG=mbv-gui` pass, and the moved tests run from the new module.
- [ ] 1.2 Compute each branch row's position among all the branch rows under its parent in the frame, once per frame revision in `tree/rows.rs`'s cached build, and make `tree/paint.rs::item_extra` set `TreeExtra::Item.sibling` from it (D1). Verify: change `a_branch_sibling_counts_the_painted_branches_under_its_root` in `tree/tests.rs` to the new contract, "a branch's swatch position counts the frame's branch rows under its root and a filter does not change it", and rename it to match.

## 2. Frame types and core

- [ ] 2.1 Add `GuiHeroBodyFrame::Tracklist(GuiListFrame)` in `bridge/frame/hero.rs` and give every match site an explicit arm (D2): `core_thread/intents.rs`, `window/library/keys.rs`, `window/components/list/library/keys.rs`, and `hero/frame.rs` (paints `WorkspaceView` as today until 4.1). Verify: `make checks PKG=mbv-gui` passes.
- [ ] 2.2 In `gui_core/gui_library/music/neutral.rs`, emit `GuiHeroBodyFrame::Tracklist` for both Music Hero bodies. Make `album_heading_row` set `expandable: true`, title the album's name, and put the year in `subtitle` (`None` when empty). Delete `album_label` (D3). Update the module's mapping table. Verify: extend the artist page test in `gui_core/tests/gui_library/artist_page.rs`. Contract: "a Music Hero body is a Tracklist; an artist page album heading row is expandable, with the name as its title and the year as its subtitle; a yearless album has no subtitle".

## 3. Section state

- [ ] 3.1 Add `sections: Option<Option<GuiRowKey>>` to `ListState` in `window/list_states.rs` (`None` by default). Add a pure `default_section(rows) -> Option<GuiRowKey>` (the playing track's album heading, else the only heading of a one-album body, else none), `ListStates::seed_sections(id, default)` (writes only while `None`), and `ListStates::toggle_section(id, key)` (the accordion rule) (D4). Verify: `#[case]` unit tests in `list_states`' tests, with only cases that have different outcomes. Contracts: "the default opens the playing album, else the single album, else none" and "a toggle opens one section and closes the open one, and a press on the open section closes it".
- [ ] 3.2 Seed the body's section state from `HeroView`'s item effect when a Tracklist body first paints (D4). Verify: a test in `hero/tests.rs`. Contract: "a seeded body keeps its open section when the frame's playing row moves to another album".

## 4. Workspace Tracklist look

- [ ] 4.1 Add the `look: WorkspaceLook` prop (`Table`, `Tracklist`) to `WorkspaceView`, and pass `Tracklist` from `hero/frame.rs` for a `Tracklist` body (D2). The section header band in `hero/section.rs` passes `Table`. Verify: `make checks PKG=mbv-gui` passes.
- [ ] 4.2 Add a pure `fold_sections(rows, open)` in a new `workspace/sections.rs` that drops each `Leaf` row after a closed heading up to the next heading, and call it in `workspace/view.rs` before `ListRows::new` for the Tracklist look (D5). Carry each heading's position among the expandable headings and its open fact in `WorkspaceCells`. Verify: a unit test in `workspace/tests.rs`. Contract: "a closed section paints its heading and none of its tracks; the open section paints both".
- [ ] 4.3 Move the face, weight, and tracking of `hero/frame.rs::HERO_HEADING_STYLE` into one shared constant in `window/theme.rs`. `hero/frame.rs` builds its style from it (D6). Verify: the existing hero paint tests pass with no change to their expectations.
- [ ] 4.4 Add `workspace/album_header.rs`: the expandable heading painter with the title in `swatch_var(position)` and truncated through `Truncate`, the year, the state mark, and the rule, as D6 states. Route an expandable `Heading` row from the shared host to the level's `paint_row` hook. A non-expandable heading keeps the base heading painter. The header's press calls `toggle_section` and sends no list act. It is not a drag source and paints no hover controls. Verify: tests in `workspace/tests.rs`. Contracts: "a press on an album header toggles its section and sends no act" and "the header's title colour is `swatch_var` of its position". Extend `a_heading_row_arms_none` to cover the album header, and add no second drag test.
- [ ] 4.5 In `workspace/header.rs`, skip the column header row for the Tracklist look (D7). Verify: a `#[case]` test in `workspace/tests.rs`. Contract: "the Tracklist look paints no column header row; the Table look still paints it".
- [ ] 4.6 Put `data-workspace-tracklist` on the `WorkspaceView` root for the Tracklist look. Add the `--workspace-card-radius` and `--workspace-card-gap` tokens to `assets/app.css` under `[data-workspace-list]` with today's values (6px, 2px). Under `[data-workspace-tracklist]`, set them to 0 with `--list-row-fill-striped: transparent` and `--list-row-fill-active: transparent`. Make `workspace/row.rs` read the radius and gap from the tokens, and make `title_tone` and `title_weight` keep the rest look on a playing row of the Tracklist look (D7). Verify: a test in `workspace/tests.rs`. Contract: "a Tracklist playing row paints the playing mark and the rest title look; a Table playing row keeps its emphasis". Extend the stylesheet token test so that every token `row.rs` names is a property in `app.css`.

## 5. Playing mark

- [ ] 5.1 Add `window/playhead/mark.rs` with `MarkPhase` (the step signal and the mount count) and its timer rule: arm `clock.after(250 ms)` while the anchor is active, not paused, and at least one mark is mounted; on each firing move the step and arm again; otherwise cancel and set `None` (D9). Provide it through context beside the playhead. Verify: `#[case]` unit tests with `RecordingClock`. Contracts: "the phase steps while playback plays and a mark is mounted" and "a pause, a stop, or the last unmount cancels the timer and rests the mark".
- [ ] 5.2 Make `PlayingBars` mount into `MarkPhase` and paint the bar heights of the current step, and today's shape at rest (D9). Verify: a test in `workspace/tests.rs`. Contract: "the playing row's mark paints the heights of the current step and the rest shape while paused".

## 6. Docs

- [ ] 6.1 Update `CONTEXT.md`. *Branch swatch (GUI)*: the colour follows the row's position among all its siblings, a filter does not change it, and a Music album's colour also names it on the artist page. *Artist page*: albums are accordion sections with album headers. Add the term *Album header* (the artist page's header for one album section: name, year, open state, in the album's swatch colour; _Avoid_: album label, album chip, album row). Verify: `make docs-links` passes.
- [ ] 6.2 Update `docs/architecture/gui-client.md` (the Tracklist look, the fold, the window-owned section state, the swatch module, and the playing mark's timer under "Clocks, the stylesheet, and the ellipsis") and the module docs of `workspace.rs` and `tree_rail.rs`. Verify: `make docs-links` passes.

## 7. Gates

- [ ] 7.1 Run `make format`, `make checks PKG=mbv-gui`, and `make test`, and fix every failure. Verify: all three pass, within the nextest `local` time budget.

## Workflow follow-up

- Archive `tree-accordion-library-roots` before this change, or update that change's deltas for "A picked Music artist shows an artist page" and "Sibling branch rows are told apart by a swatch" to keep this change's text.
- Sync and archive only when the user approves the merge.
