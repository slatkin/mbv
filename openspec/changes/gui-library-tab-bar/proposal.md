# Proposal

## Why

At 604 px the Library tab bar shows three of eight libraries. The other five sit behind arrows. When the bar gets wider, the visible run does not move back. The approved spec asks for one compact row. It shows all names, then icons with the current name, then a "+N" menu for the rest.

The approved spec is tab "Tab bar" of the mockup: https://claude.ai/artifact/6YMkRdpqkZ3EevqF7i8KTL

The plan that this change follows is in `design.md`. It records the conflicts between the spec, the code, and the mockup.

## What Changes

- The Library tab bar shows one row with three layouts, used in this order as the width drops:
  - every library with its name;
  - icons only, with the current library's name as far as the row has room;
  - icons for the libraries that fit, and a "+N" menu for the rest.
- The current library is always in the row. It is never only in the menu.
- The "+N" menu lists each library that is not in the row. A press on an entry opens that library and closes the menu. Escape and an outside press close the menu.
- The tab bar has no arrows. It no longer keeps a remembered first tab.
- The open Search field gives way in a narrow bar. The libraries keep their room.
- The bar has its own bottom border. The list column's top border goes.
- The bar's hover uses no veil. Its colours come from the Everforest tokens already in use.
- The cancelled sidebar change is removed from `openspec/changes/`. Its branch and worktree stay on disk, and this change does not touch them.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-library-icons`: A tab shows its icon, and its name when the row has room. An icon-only tab gives its name in a tooltip.
- `gui-client`: The top bar shows the three layouts, the "+N" menu, and the rule that keeps the current library in the row.

## Impact

- **`crates/mbv-gui`**:
  - Tab bar: `src/window/components/bar/tabs.rs`, a new `bar/tabs/layout.rs` with its tests, `control/tab.rs`, `library_top_bar.rs`, and `library_search_control.rs`.
  - The list column's top border: `src/window/components/library.rs`.
  - "+N" open state: `src/window/library/state.rs`, `src/window/app/pointer.rs`, and `src/window/app/key_router.rs`.
  - Styling: `assets/app.css`. Then run `make gui-css`. Do not edit `assets/app.generated.css` by hand.
  - Old code: the tab strip's scroll window, its arrows, and its test are removed. The chevron look stays, because the carousel uses it.
- **Docs**: `docs/architecture/gui-client.md` and some code comments describe the new bar.
- **Specs**: two delta specs, listed under Capabilities.
- **Dependencies**: None added or upgraded.
- **Other crates**: None. `mbv-client-core` and the ctrl protocol do not change.
- **Other changes**: `gui-contrast-fix` also edits `assets/app.css`. Whichever change lands second needs a rebase. Run `make gui-css` after it.
- **Mini arrangement**: The same bar sits in the queue column. It shows its title and no tabs, as the spec states. It takes the same height, icon size, and colours. The queue column changes in no other way.
