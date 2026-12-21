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

One rule once reached only the surfaces that were wired by hand. The GUI grew
one copy per destination and per surface, so a list fix or a look change went
into each copy, and the copies drifted when one surface received a fix and the
other did not. Issue #1074 recorded the latest proof: the row parts were
shared (`gui-unified-list-rows`), yet every list still composed them in its
own painter.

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
- The level tree of rule 2 exists in full, one module per level under
  `window/components/`. Each level keeps its parts visible only inside the
  level (`pub(super)`, or `pub(in crate::window::components)` where a
  neighbour may reuse a part): CONTROL BASE (`control.rs`, `control/`),
  FIELD BASE (`field.rs`, `field/`), POPUP BASE (`popup.rs`, `popup/`) with
  MENU (`popup/menu.rs`) and DIALOG (`popup/dialog.rs`), BAR BASE
  (`bar.rs`, `bar/`), SETTINGS ROW (`settings_row.rs`), PANEL BASE
  (`panel.rs`, `panel/`), LIST BASE (`list.rs`, `list/`) with its one
  viewport in `list/viewport.rs`, LIBRARY LIST (`list/library.rs`,
  `list/library/`) with FLAT (`LibraryListView`, in `list/library.rs`) and
  TREE (`list/library/tree.rs`), QUEUE (`list/queue.rs`, `list/queue/`),
  WORKSPACE (`list/workspace.rs`, `list/workspace/`), HERO BASE
  (`hero.rs`, `hero/`), the LIBRARY composite (`library.rs`, `library/`),
  and TOAST (`toast_stack.rs`). A child level paints through
  its parent's viewport and parts and adds only its own; nothing outside a
  level composes its parts.
- The destinations paint through the levels: the Library destinations and
  Search paint FLAT or TREE over LIST BASE's viewport, the Queue panel
  paints QUEUE, and the Hero bands and the Music artist page paint
  WORKSPACE bodies inside HERO BASE, and the LIBRARY composite puts the
  bar, list, hero, and bar levels together.
- The Settings page shapes have one owner each (change
  `per-source-settings-pages`, design D10):
  - **Page container**: `settings_screen.rs`'s `SettingsPage` takes the items
    as data (cards and checkbox grids) and a one- or two-column count. Rows,
    Keys, Library, Feeds, Snapcast, and the Emby and Audiobookshelf pages
    paint through it.
  - **Service-page card**: `settings_service_pages.rs`'s `service_card` takes
    the Service, its enabled fact, the body blocks its page paints (an enabled
    Service's settings, or a disabled Service's read-only well the caller
    builds), its optional trail, and its actions. The order is fixed: the
    Enable row, then the body blocks, then the actions. Emby, Audiobookshelf,
    Snapcast, and Feeds use it, and `enable_row` takes the Service only.
  - **Setup well and disabled view**: the same module holds the one
    `setup_well`, which Emby, Audiobookshelf, and Snapcast paint, and the one
    `disabled_well`, which paints every disabled Service page's saved values.
  - **Field constructor**: `settings_row/well.rs`'s `SettingsWellField::new`
    builds every Settings form field, with `placeholder`, `secret`, and
    `mount_focus` chained onto it.
  - **Pick-menu entries**: `settings_row/row.rs`'s `pick_entries` builds every
    pick's values menu from its labels, the entry the setting holds (`Chosen`),
    and the entry the open menu's cursor rests on (`Current`). The Feeds kind
    pick, the two Snapclient picks, and the Rows pick use it.
  - **Rows to items**: `settings_rows.rs`'s `rows_items` builds the Rows
    sections' items and the Library section's.
- The Shows and Movies letter-group trees have one owner for their accordion
  mechanics. `gui_core/gui_library/tree_accordion.rs` holds the generic
  `GuiTreeSection`, the one derivation of a section's trio — the stable key the
  launch file saves, the `row_id` its section row carries, and the `title` it
  paints — from the tree's own `AccordionTree` marker and its `SECTION_PREFIX`,
  the one `band_row` that paints every section row of either tree, and the one
  open-section store `GuiOpenSections`, whose `report`, `set`, `seed`, and
  `clear` are the only writers of it. `gui_core/gui_library/launch/accordion.rs`
  holds the launch entry against that same store: `accordion_entries` saves the
  section each library's tree held open, and `restore_accordion_entry` restores
  it. Each tree supplies only its own item rows.
- The two group trees have one owner for their open-band mechanics.
  `gui_core/gui_library/tree_group.rs` holds the one store `OpenGroups<K>`, the
  one launch entry builder `entry`, the one restore `restore`, whose "the user's
  own open wins" guard returns before a library the session decided changes,
  the one-key rule, and the `prefix:{id}` codec that builds a band's row and
  saved keys, behind the `TreeGroupKind` trait. Each Service keeps only what
  differs on purpose: how a saved band is checked against the landed listing
  (`listing` — Podcasts retries while its show catalog is pending, the feed tree
  lets a saved folder stand until its root listing has landed), what an open
  does (`open`), how a vanished item closes its band, and the legacy saved forms
  it migrates before it calls `restore`.
- The shared leaf parts keep one owner each: `ArtImage`, `TypedText`,
  `Truncate`, `PlayMark`/`RowPlay` (the one played-state derivation and
  mark), `RowHoverActions`, `TreeRail`, and `toast_stack`.

## Where it currently fails

The list is empty. No surface paints a shape's mechanics a second time, and
no level re-implements its parent. A review that finds a second copy adds its
line back here, with the surface and the copy it names.
