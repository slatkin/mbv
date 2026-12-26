# Proposal

## Why

The library text and icons use grey tones from the Everforest palette. Several of these greys are hard to read. The show header chevron has a contrast ratio of 2.25:1 on its background. Watched items fade their art and their text, so they are hard to see. The approved mockup uses the foreground tone for text and icons. It shows state with fill, a mark, and font weight. The window does not match the mockup yet.

## What Changes

- Text and icons in the library list, tree, summary panel, and pills use the foreground token (`fg`). The grey tokens leave these places.
- Watched items are not faded. Watched art shows at full colour.
- Played state uses two marks of the same size. A watched mark is a ring with a tick. An unplayed mark is a green dot. Both sit in a round, dark box of 18 px.
- Watched titles use weight 400. Unplayed titles use weight 600.
- An open show header uses `fg`, not green. Its label uses weight 500.
- Each carousel card has a solid band under its titles. The band replaces the gradient. The card date line has no muted ink.
- Both carousel arrows stay at full strength. A disabled arrow no longer fades.
- Podcast episode rows under a show keep their art, their duration line, and their height. An expanded episode row sits on a dark tray. Its mark leads its title.
- Hover uses a solid `bg2` fill. The 14 % veil and the card's dark layer are removed.
- Pills have no divider between segments. They use the border and the corner of the filter text box, and they are 20 px high in the summary panel. In the list header line they are 28 px high, as are the other controls there. This is a user decision that departs from the mockup.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-library-summary-panel`: A carousel card shows its titles on a solid band, not a gradient. A watched card's art is not faded. The card's date line no longer uses a muted ink.
- `gui-library-layouts`: A tile and a row show the played look. A podcast tree row shows its played mark, its art, its title, its subtitle, and its publish date. On an expanded tree row with a play state, the played mark leads the title.

## Impact

- **`crates/mbv-gui`**:
  - Components in `src/window/components/`: the play mark (`play_mark.rs`), the flat row and tile (`list/host.rs`, `list/host/thumb.rs`, `list/host/tile.rs`), the tree (`list/library/tree/band.rs`, `tree/root.rs`, `tree/branch.rs`, `tree/leaf.rs`), the summary header (`list/summary_panel/header.rs`), and the carousel card (`list/summary_panel/carousel/card.rs`).
  - Styling: `assets/app.css`. Then run `make gui-css`. Do not edit `assets/app.generated.css` by hand.
  - Tests: remove one assertion of the old look (the watched art opacity in `list/library/grid/tests.rs`). Add no test that asserts a colour, a weight, or a font.
- **Docs**: `docs/architecture/gui-client.md` describes the new look.
- **Specs**: two delta specs, listed under Capabilities. Other look changes need no delta. The mockup sets the look, and the main specs state no paint.
- **Dependencies**: None added or upgraded.
- **Other crates**: None. `mbv-client-core` and the wire protocol do not change.
- **Merge risk**: The change `gui-library-tab-bar` also edits `assets/app.css`. It removes the top bar tab strip's overflow arrows, which use the arrow look that the carousel arrows share. The branch `feat/gui-library-navigation-sidebar` was cancelled, so it adds no risk. Whichever change lands second needs a rebase. After the rebase, run `make gui-css` again. See `design.md`, section *Merge risk*.
