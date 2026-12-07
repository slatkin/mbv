# Invariant 30 — Shared UI is never bent to fit a consumer

**Scope:** every shared UI piece that more than one screen paints: the GUI
Library Hero frame (`LibraryHeroFrame`, `LibraryHeroArt`,
`LibraryHeroActions`), and the TUI's shared Panels, slots, and render
components (documented in the TUI repository).

## The invariant

1. A screen that adopts a shared piece paints the look the piece defines. A
   shared piece exists to give every screen one look, so the look is the
   contract.
2. The consumer maps its data onto the piece's shape. The piece is never given
   an escape hatch (an optional band, a flag that drops a part) so that a
   consumer with thin data can paint something else. A piece that can drop its
   header is two layouts under one name.
3. If the data cannot fit the shape, the author asks the user before the
   piece changes. The question names what the user will see, in visual terms.
   "An optional header band" is an implementation phrase and is not a valid
   question.
4. A look change is verified by looking: the screen next to its siblings.
   Passing type checks and unit tests prove attributes and commands, not
   appearance. Do not report a look-sharing change as done until someone has
   seen it.
5. The Hero's title is the picked item's own name, and the meta line under it
   starts with the larger unit when the item has one: the podcast, the feed,
   the series, the artist. A movie or a book is its own largest unit, so its
   meta line starts with its own facts. The Hero's parts tell that one story
   in one column: no part sits beside another, and the pinned artwork and
   title hold the top of the GUI Library Hero while the meta line down
   through the list band scrolls under them. A destination that wants a
   second column of text has no arm for it; it supplies meta entries and fact
   rows, and adds no block of its own.
6. The shared GUI bases live under `crates/mbv-gui/src/window/components/`
   (gui-component-architecture design D1) and are: the CONTROL base
   (`components/control.rs`), the FIELD base (`components/field.rs`), the
   POPUP base (`components/popup.rs`, with the MENU level
   (`components/popup/menu/`) and the DIALOG level
   (`components/popup/dialog/`)), the BAR base (`components/bar.rs`), the
   PANEL base (`components/panel.rs`), the LIST base (`components/list.rs`,
   with the LIBRARY LIST level (`components/list/library/`), the QUEUE level
   (`components/list/queue/`), and the WORKSPACE level
   (`components/list/workspace/`)), and the HERO base (`components/hero.rs`).
   A base takes data only: its props hold no `Element`, no children, and no
   closure that returns an `Element`. The consumer passes frames and intent
   sinks (design D2). A child level extends its parent through a sealed trait
   that only modules inside the parent can implement.

## Why it matters

The Hero frame exists so Music, Shows, Podcasts, Audiobooks, Feeds, and Movies
look the same (add-gui-library-panel design D15). In `400d0fd28` the frame's
`header` became optional so that Podcasts, Audiobooks, and Feeds, whose facts
describe one row, could skip it. The three Heroes then looked nothing like
Music and TV. The checks passed, and the work was reported done. `ecfa33595`
reversed it: the header is required, and each consumer fills it. The TUI work
had the same failure earlier: a shared surface changed to suit a screen, then
a screen-specific copy.

## How the code maintains it today

- `LibraryHeroFrame` takes a required `header`. `heroLayout` in
  `$lib/library/hero.ts` maps a Hero's facts onto the header (the picked
  item's own name as the title, the larger unit first on the meta line), and
  Podcasts, Audiobooks,
  Feeds, Shows Latest, and Movies use it — a movie is its own largest unit, so
  the item titles the header, its kind word is the kicker, its credits table
  and IMDb button are the list band and the header action, and the `IMDb` meta
  row is mapped out of the facts because the header's facts string cannot hold
  a link. The core carries the largest unit as `parent` on the Podcasts,
  Feeds, and Shows Hero frames.
- `LibraryHeroActions`, `LibraryWorkspaceTable`, `LibraryPillButton`,
  `RowHost` and its shared `flat()` body, `LibraryLetterHeading`, and
  `LibraryVirtualList` are the one painter of their part: the Hero buttons, the
  Workspace list band (Music's tracklist, Shows' episodes, Audiobooks'
  chapters, Feeds' entries), the pills (top row and season pills), the rows of
  every list through the host's box and shared flat body, the letter heading,
  and the scroller (Music's list too).
- A row's painted height is a neutral per-row fact (`ListRow::extra_height`),
  and the tree look (the branch swatch, the leaf well, the rails) is painted by
  the tree level through its sealed `paint_row` hook, so no viewport function
  and no row-host branch carries a tree fact (gui-tree-row-neutral-heights
  design D1 to D5).
- One test per frame consumer asserts that the header kicker and title paint.

## Where it currently fails / how it could regress

Nothing mechanical enforces rules 2 to 4.

- **Optional props on a shared piece.** Each new optional prop that removes a
  band, or swaps a layout, is the same escape hatch. Review these as findings.
- **Looks that tests cannot see.** Spacing, size, and band order are not
  asserted. A consumer can match the attributes and still differ in look.
- **Destinations not yet on the shared piece.** Home still paints through
  `LibraryHeroSummary`, a second layout; it is redone after the GUI
  migration.
- **Music has no loading line.** Its tracklist has no loading signal from the
  core, so the Workspace table paints none for it.
