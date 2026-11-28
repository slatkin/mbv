# Invariant 38 — A repeated GUI shape has one mechanics owner

**Scope:** the whole GUI Client (`crates/mbv-gui`): the window components and
their composites, the window state and keys, the bridge frames and intents,
and the core-thread path — every place a shape's mechanics can be painted,
resolved, or reported a second time.

## The invariant

1. Every GUI surface is one shape with one mechanics owner: one component
   holds its chrome, state derivation, cursor or selection look, and input or
   layout-report plumbing. A Library list, the Queue, a Hero, a Workspace
   table, a menu, a dialog, a bar, a Settings row, a panel, and the player
   panel each have exactly one. A second implementation of a shape's
   mechanics is a review finding.
2. The level rule (`gui-component-architecture` design D1). A shape's
   mechanics live at the highest level that all of its children share:
   LIST BASE → LIBRARY LIST (→ FLAT, TREE) | QUEUE | WORKSPACE, HERO BASE,
   CONTROL BASE, FIELD BASE, POPUP BASE (→ MENU, DIALOG), BAR BASE,
   SETTINGS ROW, and PANEL BASE, with LIBRARY as the composite
   (BAR + LIST + HERO + BAR) and TOAST as its own single owner. A child level
   adds to its parent and never re-implements it. A level's parts are
   `pub(in <level path>)`; only the level's entry component and its data
   types are `pub`, so nothing outside the level can compose its parts.
3. The sealed-extension rule. A child level extends its parent through a
   sealed trait (for the list: `ListSource` and `RowExtra`, design D2) that
   only modules inside the parent can implement. A consumer composes shapes
   only through a level's entry component; it cannot reach a level's
   internals, re-derive its state, or paint its parts itself.
4. The data-only rule. A base's props hold data only: neutral frames and
   intent sinks. No `Element`, no `children`, no closure that returns an
   `Element`. Only a composite puts bases together. A consumer that supplies
   its own rsx to a shared part is painting a second copy of that part.
5. No exception. A surface may not claim different semantics, a different
   token family, or a different size to keep its own copy of a mechanic.
   Where variants differ, they differ in the token values set at their level
   root (design D10); the mechanic's implementation stays one. There is no
   "these shapes are different enough" escape hatch.
6. One input path per shape. A shape's mechanics include its input: Dioxus
   Native handlers, Blitz hover, and pointer markers that name the key target
   (design D8). No surface adds a second input path, such as a region set the
   core hit-tests.
7. Interaction state stays with its owner (design D11). The window holds the
   generic list state — scroll, hover, open nodes, filter text, rename draft —
   keyed by `GuiListId`, and the core holds the Queue's active row, marks,
   prefix mode, folds, and open menu. A consumer never mirrors or re-derives
   that state.

## Why it matters

One rule reaches only the surfaces that were wired by hand. The GUI grew one
copy per destination and per surface, so a list fix or a look change goes into
each copy, and the copies drift when one surface receives a fix and the other
does not. Issue #1074 records the latest proof: the row parts were shared
(`gui-unified-list-rows`), yet every list still composed them in its own
painter.

Invariant 38 previously did not stop this. Its consumer-composition rule let a
surface rebuild a shape from shared parts, its different-semantics rule let
every shape claim an exception, and `Element` props let a consumer hand its
own rsx to a shared part. Every earlier partial migration passed through an
`Element` slot. Rules 2 to 5 close those doors.

## How the code upholds it today

- The neutral layer of `gui-component-architecture` sections 1 to 3 is in:
  `bridge/frame/list.rs` and `bridge/frame/hero.rs` hold the neutral frames
  (`GuiListFrame`, `GuiListRowFrame`, `GuiChoiceFrame`, `GuiHeroFrame`, and
  their row, cell, action, letters, and notice types), `bridge/intent.rs`
  holds the neutral intents (`GuiListIntent`, `GuiHeroIntent`,
  `GuiPointerAct`), and the `gui_core` projections mint the frames and
  resolve the intents per destination.
- The shared leaf parts keep one owner each: `ArtImage`, `TypedText`,
  `Truncate`, `PlayMark`/`RowPlay` (the one played-state derivation and
  mark), `RowHoverActions`, `TreeGuide`, and `toast_stack`. The level
  modules own the rest: CONTROL BASE (`control/`), FIELD BASE (`field/`),
  POPUP BASE's MENU and DIALOG (`popup/`), BAR BASE (`bar/`), SETTINGS ROW
  (`settings_row.rs`), PANEL BASE (`panel/`), LIST BASE (`list.rs`,
  `list/`), and LIBRARY LIST (`list/library/`), whose FLAT view the mounted
  destinations paint.
- The level tree of rule 2 exists for the levels the change has built:
  CONTROL BASE, FIELD BASE, POPUP BASE (→ MENU, DIALOG), BAR BASE,
  SETTINGS ROW, PANEL BASE, LIST BASE, and LIBRARY LIST (→ FLAT). HERO BASE,
  the QUEUE level, and the Workspace-table level do not exist yet. The
  failure list below records every surface that still paints its own copy;
  each task of the change that moves a surface removes its line.

## Where it currently fails

- The Library lists: four painters — the Music `LibraryList`, the Shows All
  tree `LibraryShowsList`, the Playlists tree in `playlists_panel`, and the
  Queue list in `queue_panel` — each compose the shared row parts into their
  own list mechanics. The flat destinations (Home, the plain Emby library and
  its Favourites view, Audiobooks, Podcasts, Feeds, the Shows New, Upcoming,
  and Favourites views, and the Search results) paint LIBRARY LIST.
- The viewports: LIST BASE owns one (`list/viewport.rs`), and three copies
  remain — the `library_virtual_list` shell that the Music `LibraryList` and
  the Shows All tree still paint, the core-owned Queue viewport, and the
  full-render Playlists and Workspace lists.
- The Queue: `queue_panel` (with `row`, `row_cells`, `geometry`) and
  `folded_queue` paint their own rows, fills, and reports, and the core owns
  the viewport, hover, and drag state that D11 gives the window.
- The Workspace tables: `library_workspace_table`, `library_tracklist`, and
  `library_artist_tracklist` each paint the Hero body's list again.
- The Heroes: every destination paints its own Hero (`library_hero`,
  `library_home_hero`, `library_shows_hero`, `library_emby_hero`,
  `library_favourites_hero`, `library_audiobooks_hero`,
  `library_podcasts_hero`, `library_feeds_hero`), each composing
  `LibraryHeroFrame` with its own action row and list band through `Element`
  slots.
- The controls: the button-shaped controls (button, icon button, text button, tab, pill,
  switch, checkbox, pick button, hover action) paint CONTROL BASE, and their moved sites no
  longer build a second copy. What still fails: the playlists rename input in `playlists_panel`
  builds its own `input` until task 7.4 moves it onto FIELD BASE, and raw
  `button {` paint remains where its owning level has not taken it yet — the
  row, hero, and workspace composites their own bullets name.
- The panels: the `queue_playback_panel` frame still owns its own panel mechanics.
- The input: two systems — the Library's Dioxus handlers, Blitz hover, and
  pointer markers, versus the region sets (`window/layout/region_set.rs`)
  that `core_thread/pointer.rs` hit-tests against `HitMap`.
- The drag: two sites with no shared gesture — the Queue reorder and the
  scrubber seek, each with its own state machine.
- The destinations in the window: per-destination bridge frames
  (`bridge/frame/library/`, `bridge/frame/playlists.rs`), per-destination
  window state and key files (`window/library/`, about 11,700 lines), and 45
  `GuiLibraryCommand` variants plus 9 `GuiPlaylistsCommand` variants that
  name destination acts the neutral intents should carry.
