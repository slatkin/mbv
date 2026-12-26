# Tasks

## General rules for every task

- Read `AGENTS.md`, *Code* and *Tests*, and `crates/mbv-gui/AGENTS.md` before you edit.
- Read `design.md` sections *Layout calculation*, *Old code to delete*, and *Icon-only tabs and tooltips* before tasks 1 to 3.
- Run `make format` after each Rust change. Accept all reflow.
- Add no lint suppression. Do not change `[lints]` or `clippy.toml`.
- Use only the `--ef-*` names in CSS and the `EfToken` names in Rust. The pin uses the existing `--canvas-owner` token. Add no new hex value, token, opacity, `rgba`, or gradient.
- Add no test that asserts a colour, a weight, or a font.
- Do not edit `crates/mbv-gui/assets/app.generated.css` by hand. Run `make gui-css` after each CSS change.
- Update each doc comment that names an old colour, place, or behaviour in a function you change.
- Do not push.
- A gate that fails because a later task has not run is expected. Record the error in the task report. The next task removes it.

## 0. Create the change

- [x] 0.1 Create `openspec/changes/gui-library-tab-bar/`. Add the proposal, the design, this file, and the two delta specs. Remove `openspec/changes/gui-library-navigation-sidebar/` (the change was cancelled).
  - Check: `openspec validate gui-library-tab-bar --strict`.
  - Confidence: high.

## 1. Layout function

- [ ] 1.1 Add the pure layout function and its unit tests.
  - Files: new `crates/mbv-gui/src/window/components/bar/tabs/layout.rs`, and new `crates/mbv-gui/src/window/components/bar/tabs/layout/tests.rs`.
  - Change: `tab_layout(avail, names, current) -> TabLayout`, with `NameWidth`, `TabLayout`, and `TabNames` as in `design.md`, *Layout calculation*. Use the constants and the five steps given there. Round name widths up to whole pixels.
  - Contract under test: the layout choice at each width, the last-slot rule for the current library, the cut name, and the stable result for the same width after a narrowing and a widening. Use one `rstest` table only where the expected outcomes differ.
  - No caller yet. The function is first called in task 3.1.
  - Confidence: high.
  - Check: `make checks PKG=mbv-gui`, `make test PKG=mbv-gui`.

## 2. The "+N" open state

- [ ] 2.1 Add the open fact for the "+N" menu.
  - Files: `crates/mbv-gui/src/window/library/state.rs` (`LibraryUiState`). Add `tabs_menu_open` with open, toggle, and close. Follow the pattern of the Search scope menu.
  - Confidence: high.

- [ ] 2.2 Close the menu on an outside press and on Escape.
  - Files: `crates/mbv-gui/src/window/app/pointer.rs`, beside `close_search_scope_menu`. `crates/mbv-gui/src/window/app/key_router.rs`.
  - Change: a press outside the menu closes it. Escape closes it before the screen gates, because the bar also shows above Settings.
  - Do not add arrow keys. The window's dropdowns take only Escape (`crates/mbv-gui/src/window/library/keys.rs`, `route_neutral_choice_key`).
  - Do not edit `crates/mbv-gui/src/window/app.rs`. It is 799 lines long.
  - Contract under test: Escape closes the menu, and an outside press closes the menu. Put the tests beside the modules they test.
  - Confidence: high.

## 3. Paint the new row

- [ ] 3.1 Paint the tab row with the layout function.
  - Files: `crates/mbv-gui/src/window/components/bar/tabs.rs`, `crates/mbv-gui/src/window/components/control/tab.rs`, `crates/mbv-gui/src/window/components/library_top_bar.rs`.
  - Change:
    - `BarTabs` measures each name at 13 px, at weight 500 and at weight 600, with `text_width`. It calls `tab_layout` and paints the tabs in an inner box that clips.
    - The "+N" button and its card sit outside that inner box, so the clip does not hide the card.
    - "+N" is a `Pill` with a chevron. Its accessible name is "N more libraries".
    - The card is a `Menu` with `MenuLook::Chooser`. It has one entry per hidden library, with the library's icon (18 px) and name. A pick calls `open_destination` and closes the card.
    - If the bar widens and no tab is hidden, clear the open fact, so that it cannot take a later Escape.
    - Give each tab a `key`, the library's position.
    - Add `cut: Option<String>` to `Tab`. A cut name shows the cut text. The full name is its tooltip and its accessible name.
    - An icon-only library passes its icon as `glyph`. A named library passes its icon as `lead`. A named tab gets no tooltip.
    - Change `LEAD_GLYPH` from 16 px to 18 px.
  - Delete the Rust code listed in `design.md`, *Old code to delete*, except its CSS lines. That is `CHEVRON_WIDTH`, `TAB_CHROME`, `TAB_LEAD_WIDTH`, `TabWindow`, `tab_width`, `tab_widths`, `tab_window`, `start_showing`, the `first_tab` signal and its effect, both arrow buttons, and their data attributes. Delete `crates/mbv-gui/src/window/components/bar/tabs/tests.rs` too.
  - Keep `IconButtonLook::TabsChevron`, `ControlGlyph::ChevronStepLeft`, and `ControlGlyph::ChevronStepRight`. Correct their comments, which say "tab strip".
  - Mounted tests, in the window's test modules, with the real stylesheet:
    - Narrow, then widen: render the bar at 1000 px, then 604 px, then 1000 px. The painted tabs at the last width equal those at the first. Contract: the layout depends on no earlier layout.
    - Pick from the menu: a pick puts the library in the row and closes the menu. Contract: the current library is always in the row.
    - Tooltips: each icon-only tab carries its full name in its tooltip, and a named tab carries none. Contract: icon-only tabs stay reachable by name.
  - The narrow-then-widen test needs the final sizes of task 4.1 to give the layout a real result. Run it after task 4.1, and say so in the task report.
  - Confidence: medium. Most of the new behaviour is in this task.

## 4. Sizes

- [ ] 4.1 Set the bar and tab sizes in the stylesheet, and remove the old tab-strip sizes.
  - Files: `crates/mbv-gui/assets/app.css`, `[data-bar="top-bar"]` and the `bar` tab. Then run `make gui-css`.
  - Change:
    - The bar is 44 px high, border included.
    - Controls are 28 px high.
    - Icon boxes are 28 px to 32 px wide. Padding is `0 8px`.
    - Use a 2 px gap between tabs. Use a 2 px gap between the icons at each end, as in the mockup.
    - Names use `--font-sans` at 13 px, normal letter spacing, and no capitals.
    - The divider is a 1 px by 20 px box in `--ef-grey1`, with 6 px of space on each side. It shows only where tabs show. It is part of the strip's lead in `library_top_bar.rs`.
    - Remove the old values: `[data-bar-tabs]` at 56 px high, 6 px gap, and 120 px minimum width; the `bar` tab's capitals, letter spacing, and mono face.
  - Confidence: high.

## 5. Colours

- [ ] 5.1 Set the bar, tab, and menu colours in the stylesheet, and remove the bar's top border from the list column.
  - Files: `crates/mbv-gui/assets/app.css`. `crates/mbv-gui/src/window/components/library.rs` (line 343, `border-t` in `#3d484d`).
  - Change: use these tokens.

| Part | Rest | Hover |
|---|---|---|
| Bar | Fill `--ef-bg-dim`. Bottom border 1 px `--ef-grey1` | |
| Tab, not current | No fill, `--ef-fg`, weight 500 | Fill `--ef-bg1` |
| Current tab | Fill `--ef-green`, text `--ef-bg-dim`, weight 600 | Same |
| Home, Playlists, Search, Snapcast, Settings | `--ef-fg` | Fill `--ef-bg1` |
| Pin | `--canvas-owner` (yellow) | Fill `--ef-bg1` |
| Close | `--ef-red` | Fill `--ef-red`, icon `--ef-bg-dim` |
| "+N", closed and open | No fill, `--ef-fg`, weight 500 | Fill `--ef-bg1` |
| Menu card | Fill `--ef-bg1`. Border 1 px `--ef-grey1`. Corner 6 px. Sits 4 px under the bar | |
| Menu row, 32 px high, 13 px text | `--ef-fg` | Fill `--ef-bg-dim` |

  - Set `--hover-veil: transparent` on the bar. This removes the 14 % layer. Set the veil back on the Search field and its two cards, so they keep today's look.
  - Snapcast, while disabled: `--ef-fg` at full opacity, with no hover fill.
  - The purple mark on a current Home, Playlists, or Settings icon stays. It is an accent.
  - In `library.rs`, remove the `border-t` and correct its comment.
  - Confidence: high. The order of the hover rules is the point to check. Confidence is medium there.

## 6. Search gives way in a narrow bar

- [ ] 6.1 Let the Search field shrink in the top bar, and keep room for the libraries.
  - Files: `crates/mbv-gui/assets/app.css` and `crates/mbv-gui/src/window/components/library_search_control.rs`.
  - Change: in the top bar, the libraries keep a minimum of 82 px. That is one icon, the gap, and "+N". The left icons do not shrink. The Search field's box may shrink. When Search is closed, nothing changes.
  - Mounted test, in the window's test modules, with the real stylesheet: at 480 px, with Search open and with it closed, and with and without the pin controls, every button's box is inside the bar. Contract: nothing is cut off at the narrowest bar that shows tabs.
  - Confidence: medium.

## 7. Docs and comments

- [ ] 7.1 Update the docs and the comments that describe the tab bar.
  - Files: `docs/architecture/gui-client.md` (about lines 1929 to 1960 and 2036 to 2040). Comments in `crates/mbv-gui/src/window/components/bar.rs`, `library_top_bar.rs`, and `crates/mbv-gui/src/window/app/render.rs` (about line 32).
  - Change: describe the three layouts, the "+N" menu, and the rule for the current library. Remove the description of the arrows and the remembered first tab.
  - Do not cite a path under `openspec/changes/` in a docs wiki page. Link the spec that holds the truth.
  - Check: `make docs-links`.
  - Confidence: high.

## 8. Final gate

- [ ] 8.1 Run the final gates for the GUI crate and the docs.
  - Check: `make format-check`, `make checks PKG=mbv-gui`, `make test PKG=mbv-gui`, `make docs-links`, `make check-code-file-lines`.
  - The acceptance checks in `design.md` run after this task. They are not part of it.
  - Confidence: high.
