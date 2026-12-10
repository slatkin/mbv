# Tasks

Design decisions D1 to D7 are in `design.md`. The table "Pending user decisions" in `design.md` lists Q1 to Q9. Each answer is folded into these tasks before implementation starts.

## 1. Shared colour source

- [ ] 1.1 Create `crates/mbv-gui/src/window/swatch.rs` and move `SWATCH_TOKENS`, `swatch_index`, `swatch_var`, and their two tests (`swatch_var_wraps_from_blue`, the swatch half of `every_token_names_a_stylesheet_property`) there from `window/components/tree_rail.rs` (D1). Register the module in `window.rs`. Point `tree/branch.rs` at `crate::window::swatch`. `tree_rail.rs` keeps the rail and its own token test. Verify: `make checks PKG=mbv-gui` and `make test PKG=mbv-gui` pass, and the moved tests run from the new module.

## 2. Core frame

- [ ] 2.1 In `gui_core/gui_library/music/neutral.rs`, make `album_heading_row` set `expandable: true`, title the album's name, and put the year in `subtitle` (`None` when empty). Delete `album_label` (D2). Update the module's mapping table (the "the subject's albums and tracks" row). Verify: extend the artist page test in `gui_core/tests/gui_library/artist_page.rs`. Contract: "an artist page body's album heading row is expandable, with the name as its title and the year as its subtitle, and a yearless album has no subtitle". Add no new test for the album Hero body: its rows do not change.

## 3. Section state

- [ ] 3.1 Add `sections: Option<Vec<GuiRowKey>>` to `ListState` in `window/list_states.rs`, with `None` as default. Add a pure `section_open_set(sections, headings) -> Vec<GuiRowKey>` (the defaults while `None`: the one heading of a single-heading body, else none) and `ListStates::toggle_section(id, key, headings)` (D3). Verify: a `#[case]` unit test in `list_states`' tests. Contract: "a body with one heading paints it open and a body with more paints none while untouched; a toggle flips one key and stores the set". Only cases with different outcomes.

## 4. Workspace sectioned body

- [ ] 4.1 Add a pure `fold_sections(rows, open)` in a new `workspace/sections.rs` that drops each `Leaf` row after a closed heading up to the next heading, and call it in `workspace/view.rs` before `ListRows::new` when the frame has an expandable `Heading` row (D4). Carry each heading's position among the expandable headings and its open fact in `WorkspaceCells`. Verify: a unit test in `workspace/tests.rs`. Contract: "a closed section paints its heading and none of its tracks; an open section paints both".
- [ ] 4.2 Move the face, weight, and tracking of `hero/frame.rs::HERO_HEADING_STYLE` into one shared constant in `window/theme.rs`. `hero/frame.rs` builds its style from it (D5). Verify: the existing hero paint tests pass with no change to their expectations.
- [ ] 4.3 Add `workspace/album_header.rs`: the expandable heading painter with the title in `swatch_var(position)`, the year, the state mark, and the rule, as D5 states. Route an expandable `Heading` row from the shared host to the level's `paint_row` hook. A non-expandable heading keeps the base heading painter. The header's press calls `toggle_section` and sends no list act. It is not a drag source and paints no hover controls. Verify: tests in `workspace/tests.rs`. Contracts: "a press on an album header toggles its section and sends no act" and "the header's title colour is `swatch_var` of its position". Extend `a_heading_row_arms_none` to cover the album header, and do not add a second drag test.
- [ ] 4.4 In `workspace/header.rs`, skip the column header row for a sectioned body (D6). Verify: a `#[case]` test in `workspace/tests.rs`. Contract: "a sectioned body paints no column header row; a body with no expandable heading still paints it".
- [ ] 4.5 Put `data-workspace-sections` on the `WorkspaceView` root of a sectioned body. Add the `--workspace-card-radius` and `--workspace-card-gap` tokens to `assets/app.css` under `[data-workspace-list]` with today's values (6px, 2px), and set them to 0 with `--list-row-fill-striped: transparent` under `[data-workspace-sections]`. Make `workspace/row.rs` read the radius and gap from the tokens (D6). Verify: extend the token test from 1.1's pattern so that every token `row.rs` names is a property in `app.css`. Add no test of painted values.

## 5. Docs

- [ ] 5.1 Update `CONTEXT.md`. *Branch swatch (GUI)*: the swatch colour also names the album on the artist page. *Artist page*: albums are sections with album headers. Add the term *Album header* (the artist page's header for one album section: name, year, open state, in the album's swatch colour; _Avoid_: album label, album chip, album row). Verify: `make docs-links` passes.
- [ ] 5.2 Update `docs/architecture/gui-client.md` (the Workspace level: the sectioned body, the fold, and the window-owned section state) and the module docs of `workspace.rs` and `tree_rail.rs`. Verify: `make docs-links` passes.

## 6. Gates

- [ ] 6.1 Run `make format`, `make checks PKG=mbv-gui`, and `make test`, and fix every failure. Verify: all three pass, within the nextest `local` time budget.

## Workflow follow-up

- Archive `tree-accordion-library-roots` before this change, or update that change's delta for "A picked Music artist shows an artist page" to keep the album sections.
- Sync and archive only when the user approves the merge.
