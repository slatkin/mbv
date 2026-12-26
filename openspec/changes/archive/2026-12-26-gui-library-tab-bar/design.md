# Design

## Context

See [proposal.md](proposal.md) for the reason and the scope. The approved mockup is the reference for the look: https://claude.ai/artifact/6YMkRdpqkZ3EevqF7i8KTL (tab "Tab bar", and its "Colour rule").

Path short forms in this document:

- `W/` = `crates/mbv-gui/src/window/`
- `C/` = `W/components/`
- `CSS` = `crates/mbv-gui/assets/app.css`

The design was checked by reading the code and the pinned sources. It was not run in a window. "Calculated" below means calculated from the bundled font files and the stylesheet.

## Conflicts

These are the conflicts between the spec, the code, and the mockup. Each has a resolution.

| # | Conflict | Resolution |
|---|---|---|
| 1 | **A finished branch does the opposite.** `feat/gui-library-navigation-sidebar` (26 commits, 10 not pushed) removes the tab bar. It adds a 240 px sidebar and a 52 px rail. The spec says no sidebar. The branch and this change both edit `bar/tabs.rs`, `control/tab.rs`, `library_top_bar.rs`, and `CSS`. | The user cancelled the branch. This change replaces it. See D1. |
| 2 | Two live requirements disagree with the spec. The requirement *The rail and the tab bar show the same icon* in `gui-library-icons` says each name SHALL stay visible. The requirement *The top bar shows the sections and Search* in `gui-client` names no "+N" menu. | The `gui-library-icons` delta changes its requirement. The `gui-client` delta adds two requirements. The existing top bar requirement stays as it is. |
| 3 | **Search and check 8 cannot both hold.** The open Search field takes 256 px (`C/library_search_control.rs`, 220 + 36). In a 480 px bar, that leaves about 26 px for the libraries. While pinned, the room is less than zero. Today the bar also runs over its edge here. | The Search field gives way. The libraries do not. At 480 px the field is about 200 px wide, or 166 px while pinned. At 604 px it keeps its full width. |
| 4 | The spec has no layout for a bar too narrow for the current name plus "+N". This happens with a long library name, or while Search is open. | Add one last step. Cut the current name with "…", and give that tab a tooltip. If less than 24 px is left for the name, show the icon alone. |
| 5 | **The pinned window has one more button**, Close. At 604 px with Close, seven of the eight current libraries still fit in one row. With Audiobooks current, the row needs 353 px and has 340 px, so "+N" shows. | Accepted. Check 1 passes for the bar in the mockup, which has no Close button. |
| 6 | The mockup and the table call the second icon "Queue". In the code, it is **Playlists** (`library_top_bar.rs:398`, `list-music`). | Keep it as Playlists. The divider goes after it. |
| 7 | The line under the bar is not the bar's own. It is the list column's `border-t` in `#3d484d` (`C/library.rs:343`). It does not reach over the Hero pane. | The bar gets its own 1 px `grey1` bottom border. Remove the list column's `border-t`. Without the removal, two lines show. |
| 8 | The colour table omits the Snapcast ("server") icon. The code paints it grey, and at 70 % opacity while Snapcast is not set up (`CSS:457`). | Paint it `fg` at full strength. While disabled, it takes no hover fill, as the disabled carousel arrows do now. A disabled icon then looks the same as an available one that is off. |
| 9 | The pin is `#dabd80` and Close is `#e57e80` (`CSS:142-143`). Neither is an Everforest colour. | Pin: `#dbbc7f`, through the existing `--canvas-owner`. Close: `--ef-red`. |
| 10 | Red on the hover fill `bg1` is 4.38:1. The colour rule forbids that pair. | A hovered Close button gets a solid `red` fill with a `bg_dim` icon (5.79:1). |
| 11 | The same bar also shows in the Mini arrangement, inside the queue column (`W/app.rs:543`). The spec says the queue column stays as it is. | Mini shows no tabs and no "+N" menu. It shows the title that the spec names. It is the same bar component, so it takes the new 44 px height, icon size, and colours. Nothing else in the queue column changes. |
| 12 | The code's bar is 56 px high, not 54 px (`CSS:1455`). | No effect. The new height is 44 px, border included. |

## Open questions answered from the code

1. **Where are the widths, the run, and the arrows calculated?** All in `C/bar/tabs.rs`. Widths are at `:82`, the run at `:100`, the scroll to the current tab at `:137`, and the arrows at `:175` and `:208`. The strip measures itself through `width_resize` (`W/layout.rs:316`). Nothing else depends on these values. `Tab`, `Shift+Tab`, and the digits 1 to 9 use the core's list of libraries (`gui_core/gui_library/tabs.rs`, `step_gui_library_tab`; `gui_core/input.rs:467`). So they also reach libraries inside "+N".
2. **Are tooltips hover only?** Yes. The target comes from Blitz's hovered node (`W/tooltip/hover.rs:86`). No focus path exists. An element opts in with `data-tooltip`. The delay is 500 ms.
3. **Can the library dropdown be reused?** Its parts, yes. `LibraryDropdown` as it is, no. It fixes a 320 px card, fills its row, and labels its rows as checkboxes (`C/library_dropdown.rs:28`, `C/popup/menu/entry.rs`, `row_role`). This change uses the same two parts it uses: `Pill` for the button and `Menu` for the card.
4. **What is the narrowest bar that shows tabs?** 480 px (`LIBRARY_MINI_MAX_WIDTH_PX`, `W/arrangement.rs:50`). Below that, the bar shows a title and no tabs. A queue drag and the pinned window both stop at that width (`W/resize.rs:95`, `W/pin/state.rs:255`). At 480 px the libraries get 250 px, or 216 px while pinned. "Audiobooks" plus "+N" needs 165 px.
5. **Can two libraries share an icon?** Yes. The icon comes from the library type (`library_icon.rs`, `from_collection_type`). Two libraries of one type share it when they are not aggregated. Every unknown type gets a folder. See D2.
6. **Do the other icons have tooltips?** Yes, all of them: Home, Playlists, Search, Snapcast, Settings, and Pin. A test holds this (`C/library_top_bar/tests.rs`, `a_header_icon_carries_its_short_action_tooltip`). Close has one too.
7. **What are the hover and focus colours now?** Hover is a 14 % `fg` layer painted as a gradient (`CSS:186`, `:2798`). The spec forbids that. Focus has no rule, so it looks the same as rest. Blitz never matches `:focus-visible` (`blitz-dom/src/stylo/dom.rs:294`). This change adds no focus look, because the spec asks for none.

## Layout calculation

A pure function in a new file, `C/bar/tabs/layout.rs`:

```rust
/// One name's width: at weight 500 and, while current, at weight 600.
pub struct NameWidth { pub rest: f32, pub current: f32 }

pub fn tab_layout(avail: f32, names: &[NameWidth], current: Option<usize>) -> TabLayout

pub struct TabLayout {
    pub visible: Vec<usize>, // in library order, except a current tab moved into the last slot
    pub hidden: Vec<usize>,  // library order; its length is N
    pub names: TabNames,
}
pub enum TabNames { All, Current, CurrentCut(f32), None }
```

The inputs are four: the width, the order (the slice), the name widths, and the current library. The function keeps nothing between calls.

**Constants:** an icon tab is 32 px. A named tab is 7 + 18 + 6 + name + 7 px. The gap between tabs is 2 px. The "+N" button is 48 px. It holds two digits, so its width never depends on N. Name widths round up to whole pixels.

**Steps. The function uses the first step that fits:**

1. `avail <= 0` (not measured): every tab, `None`.
2. Every tab, `All`.
3. Every tab, `Current`.
4. For `k` from `n - 1` down to 1: the first `k` tabs plus "+N". If the current tab is not in the first `k`, it takes slot `k`, and the tab it displaces goes to the menu.
5. The current tab (or the first tab) plus "+N", with the name cut to the room left (`CurrentCut`). With less than 24 px of room, the result is `None`.

With no current library (Home, for example), `Current` shows icons only.

**Calculated results in a 604 px bar** (374 px for the libraries, no Close button):

| Case | Needs | Result |
|---|---|---|
| 8 libraries, longest current name (Audiobooks) | 353 px | All eight in the row |
| 12 libraries, YouTube current, 7 in the row | 350 px | Fits, with "+5" |
| Same, 8 in the row | 384 px | Does not fit |
| All eight named | Bar of about 915 px (949 px with Close) | Agrees with the spec's "about 940 px" |

**Unit tests** (`C/bar/tabs/layout/tests.rs`). One `rstest` table, where the outcomes differ:

- Each layout at the width where it just fits, and at 1 px below that width.
- A hidden current library takes the last slot. The tab it displaces is in `hidden`, in library order.
- No current library; one library; no library; width not measured.
- A long current name is cut, and then becomes an icon.
- Steps 1 and 2 with the real font: each of the eight libraries as current, at 374 px. Also 12 libraries with YouTube current, which gives seven tabs and "+5".
- Narrow, then widen: the widths from 900 px down to 216 px and back give the same layout at each width. The painted width never goes over `avail`.

## Old code to delete

- `C/bar/tabs.rs`: `CHEVRON_WIDTH`, `TAB_CHROME`, `TAB_LEAD_WIDTH`, `TabWindow`, `tab_width`, `tab_widths`, `tab_window`, `start_showing`, the `first_tab` signal and its effect, both arrow buttons, and the `data-library-tabs-left` and `data-library-tabs-right` attributes.
- `C/bar/tabs/tests.rs`: its one test. The new layout tests take over its contract.
- `CSS`: the `bar` tab's capitals, letter spacing, and mono face, and the `#2d353b` fill. Also the `[data-bar-tabs]` height of 56 px, gap of 6 px, and minimum width of 120 px.
- **Keep** `IconButtonLook::TabsChevron`, `ControlGlyph::ChevronStepLeft`, and `ControlGlyph::ChevronStepRight`. The carousel uses them (`carousel.rs:525`, `:550`). Correct their comments, which say "tab strip".

## Icon-only tabs and tooltips

`Tab` already does this for the List layout switch. A tab with `glyph` set hides its label. It puts the label in `data-tooltip` and `aria-label` (`C/control/tab.rs`). So an icon-only library passes its icon as `glyph`. A named library passes its icon as `lead`. A named tab gets no tooltip.

This change adds one property: `cut: Option<String>` on `Tab`. A cut name shows the cut text. It keeps the full name as its tooltip and its accessible name.

Each tab gets a `key`, the library's position. So a hover stays on its tab when the row changes.

## Blitz support

The features were read in the pinned sources: the Blitz fork at `20fc1bc`, and `taffy 0.16.0`. They were not checked in a running window.

| Feature | Supported | Evidence |
|---|---|---|
| Width report of a box (`onresize`) | Yes | `W/layout.rs:316`. The strip uses it today. |
| Name width before layout | Yes | `text_width`, `W/truncate.rs`. It uses the same text engine and bundled font that Blitz paints with. |
| `flex-shrink`, `min-width` | Yes | `stylo_taffy/src/wrapper.rs:260`, `:596`. The Search field layout test in task 6 covers it. |
| `overflow: hidden` clips children | Yes | `blitz-paint/src/render.rs:361` |
| A card that hangs below the bar and takes presses | Yes | The Search scope menu does this in the same bar. |
| Card kept inside the window | Yes | `C/popup/clamp.rs`, with tests |
| `:hover`, attribute selectors, `var()` | Yes | `blitz-dom/src/stylo/dom.rs:296`. Used across `CSS`. |
| `:focus-visible` | **No** | `dom.rs:294`. Not used. |
| `text-overflow: ellipsis` | **No** | The header of `W/truncate.rs`. This change uses `fit_text`. |
| `ResizeObserver`, container queries | Not used | |

## Decisions

### D1. The sidebar branch is cancelled

The user cancelled `feat/gui-library-navigation-sidebar`. This change replaces it. The change's planning folder, `openspec/changes/gui-library-navigation-sidebar/`, is removed from `main`. The branch and its worktree stay on disk. Nobody asked to delete them, and 10 of its commits exist only there.

### D2. Two libraries with one icon: add nothing

The tooltip and the "+N" menu give the name. Settings already lets the user choose a different icon for each library.

## Acceptance checks

These checks run after the last task. They are not tasks.

| Check | Test |
|---|---|
| 1. Eight libraries at 604 px | Unit test with the real font, each library as current |
| 2. 12 libraries: seven tabs and "+5" | Unit test with the real font, YouTube current |
| 3. Narrow, then widen | Unit test on the function. Also one mounted test that renders the bar with the real stylesheet, resizes it to 1000, 604, and 1000 px, and compares the painted tabs. This guards the old defect. |
| 4. The current library is always visible | Unit test at every width. One mounted test: pick a library from the menu. It is then in the row, and the menu is closed. |
| 5. Icon-only tabs have tooltips | Mounted test: each icon-only tab carries its full name. A named tab carries none. |
| 6. No arrows and no remembered tab | `rg 'first_tab\|tab_window\|start_showing\|data-library-tabs-(left\|right)' crates/` finds nothing. |
| 7. Contrast | Calculated from the hex values, in the table below. Calculated again from the final `CSS`. |
| 8. Nothing cut off | Mounted test at 480 px, with Search open and closed, and with and without the pin controls. Every button's box is inside the bar. |

One more test: Escape and an outside press each close the "+N" menu.

Contrast ratios, WCAG 2 on the token hex values:

| Pair | Ratio | On hover |
|---|---|---|
| `fg` on `bg_dim` (tabs, icons, "+N") | 9.39 | 7.11 (`bg1`) |
| `bg_dim` on `green` (current tab) | 7.93 | 7.93 |
| `fg` on `bg1` (menu rows) | 7.11 | 9.39 (`bg_dim`) |
| `yellow` on `bg_dim` (pin) | 8.70 | 6.59 |
| `red` on `bg_dim` (Close) | 5.79 | 5.79 (reversed) |

**Live checks by the user** (`make run`): both mockup pictures at 604 px and at full width, the hover fills, a queue-divider drag from wide to narrow and back, the menu over the list, Search open in a narrow window, and the pinned Queue and Full views.

## Dependencies

No dependency is added or upgraded. No crate version, renderer, or backend changes.
