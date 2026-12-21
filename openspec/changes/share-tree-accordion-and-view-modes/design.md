# Design

## Context

See proposal.md for the motivation. The current state:

- `GuiShowsSection` (`shows_projection/keys.rs`) and `GuiMoviesSection`
  (`movies_projection/keys.rs`) are the same one-variant enum over
  `GuiLetterGroup`. They differ only in the row-id prefix (`shows-section:`
  and `movies-section:`).
- `section_row` (`shows_projection/neutral/rows.rs`) and `band_row`
  (`movies_projection.rs`) build the same row frame.
- `GuiClientState` holds `shows_open_sections` and `movies_open_sections`:
  `HashMap<usize, Option<Section>>` keyed by library index. `None` means the
  user closed every section. A missing key means the tree opens closed.
- Both `resolve` functions run the same `OpenCollection` handler: parse the
  row id, insert the result.
- `launch.rs` builds and restores the Shows entry. `launch/movies.rs` does the
  same for Movies. Both read `names_moved_summary_band` (change
  `library-summary-panel` design D6) and take the first `group_ids` key.
- The Movies view mode is `GuiMoviesViewMode` in the GUI,
  `GuiLaunchMoviesMode` in `mbv-config`, and `launch_mode()` / `mode()` join
  them. `GuiClientState.movies_view_modes` is a `Vec<(TabIdentity, mode)>`
  that uses `stored_by_identity` and `install_by_identity`. The launch file
  holds it in `movies_view_modes`.
- `GuiHeaderSwitchFrame` already carries each option's key as text.

## Goals / Non-Goals

**Goals:**

- Each accordion rule (section key, row id, open seed, launch save and
  restore) has one owner that the Shows and Movies trees both use.
- A new per-destination view switch adds no state field, no launch field,
  and no converter.
- The launch file an earlier build wrote still loads and restores.

**Non-Goals:**

- The Podcasts, homevideos feed, and Music trees keep their own band rows
  and open state. Their open-state keys differ (show ids, folder ids), so the
  helper does not cover them.
- A destination holds at most one view switch. The store is keyed by
  destination identity alone.
- `GuiLaunchCollectionTarget::Shows` and `::Movies` stay. They name the two
  trees in the file, and their saved values do not change.
- `MoviesSetViewMode` stays a typed command. Its resolver validates the
  option key against `GuiMoviesViewMode` before the command exists.
- No visible change. Specs do not change except the one requirement for the
  earlier launch file.

## Decisions

### D1. One generic section type with a per-tree marker

`tree_accordion.rs` (a new module under `gui_library`) defines
`GuiTreeSection<T: AccordionTree>`: a `Copy` struct that holds a
`GuiLetterGroup` and a `PhantomData<T>`. The trait `AccordionTree` carries
one constant, the row-id prefix. The markers `ShowsTree` and `MoviesTree`
derive `Clone, Copy, Debug, PartialEq, Eq`. The aliases
`GuiShowsSection = GuiTreeSection<ShowsTree>` and
`GuiMoviesSection = GuiTreeSection<MoviesTree>` keep the public names.

The struct has `new(group)`, `group()`, `key()`, `from_key()`, `row_id()`,
`from_row_id()`, and `title()`. The two trees can not mix their sections,
because the type differs.

Alternatives: (a) keep two enums and add a shared trait. This keeps both
copies of the trio. (b) A macro that stamps out the enum. It hides the
copies and does not remove them. (c) One non-generic section type with a
runtime prefix. The type would then accept a Movies row id in the Shows
resolver, which the two prefixes prevent today.

The `Group(group)` variant constructor sites change to `new(group)`. This
touches the find sites, the projections, and their tests.

### D2. One open-section store

`GuiOpenSections<T>` wraps `HashMap<usize, Option<GuiTreeSection<T>>>`. Its
methods are:

- `open(lib_idx)`: the section the tree seeds (flattened `Option`).
- `set(lib_idx, section)`: Find in Library and the handler install a section.
- `report(lib_idx, key: Option<&GuiRowKey>)`: the one `OpenCollection`
  handler. It parses the row id and stores the result, `None` for no key or
  a row that is no section.
- `seed(lib_idx, section)`: the launch restore. It keeps a section the
  session already holds (`entry().or_insert`).
- `entries()` and `clear()`: the launch save and Reset UI State.

`GuiClientState` holds `shows_open: GuiOpenSections<ShowsTree>` and
`movies_open: GuiOpenSections<MoviesTree>` in place of the two maps.

### D3. One section row

`tree_accordion::band_row(section, trailing)` is the one row builder. Shows'
`section_row` and Movies' own `band_row` are deleted. Movies' `push_band`
stays: it builds its own item rows. Each tree calls the shared `band_row` for
its groups.

### D4. One launch entry builder and restore

`launch/accordion.rs` replaces `launch/movies.rs`'s section code and the
Shows code in `launch.rs`:

- `accordion_entries(core, store, target, lib_of)`: for each presented
  destination, `lib_of(kind)` returns the library index when the tree applies
  to that kind. The builder emits the entry for each open section, with the
  one `group_ids` key. Movies' `lib_of` also checks `is_movies_library`.
- `restore_accordion_entry(store, lib_idx, entry)`: no key, or an entry that
  `names_moved_summary_band`, seeds `None`. Any other first key seeds
  `from_key`. Restore keeps a section that the session holds.

`restore_gui_launch_entry` in `launch.rs` still branches on
`GuiLaunchCollectionTarget` and the destination kind. Its Shows and Movies
arms call `restore_accordion_entry`. Moving this code out of `launch.rs`
(794 lines) keeps that file under the 800-line limit.

### D5. One generic view-mode store, option keys as text

`GuiViewModes` (in `gui_client_state`) holds `Vec<(TabIdentity, String)>` in
first-set order. Its methods are `get(&TabIdentity) -> Option<&str>`,
`set(TabIdentity, &str)`, `iter()`, and `clear()`. It does not use
`stored_by_identity`, which requires `Copy`.

`GuiClientState.view_modes` replaces `movies_view_modes`. Movies reads its
mode as `store.get(identity).and_then(GuiMoviesViewMode::from_key)` with
`unwrap_or_default()` (Grouped). `apply_movies_view_mode` writes
`mode.key()`. An unknown saved key reads as Grouped and stays in the store, so
a later build that knows it still finds it.

Why text and not a shared enum: the header switch frame already carries the
option key as text. The store then needs no change when a destination adds
a switch. The tree that owns the switch owns the meaning of its keys.

Alternative: merge `GuiLaunchMoviesMode` and `GuiMoviesViewMode`. This leaves
`movies_view_modes`, `launch/movies.rs`, and the Movies-only launch field, so
each future switch needs another copy. The user chose the generic store.

### D6. One `view_modes` list in the launch file

`mbv-config` replaces `movies_view_modes: Vec<GuiLaunchMoviesViewMode>` with
`view_modes: Vec<GuiLaunchViewMode>`. `GuiLaunchViewMode` holds
`destination: TabIdentity` and `mode: String`. The field is
`#[serde(default, alias = "movies_view_modes")]`.

- An older file's entry is `{ destination, mode: "grouped" | "flat" }`. It has
  the same shape, so the alias loads it with no migration code.
- A save writes `view_modes` only. A build before this change ignores that
  field (the state struct does not deny unknown fields), so a downgrade loses
  the saved Movies mode and opens Grouped. This is accepted.
- `GUI_LAUNCH_STATE_VERSION` stays 1. No other field changes.
- `GuiLaunchMoviesMode` and `GuiLaunchMoviesViewMode` are deleted, with their
  `lib.rs` exports.

`launch/view_modes.rs` replaces the view-mode half of `launch/movies.rs`: a
save that maps the store to entries, and a restore that installs an entry
only when the session holds none for that destination, as the sort and
layout restores do. It runs before any catalog lands.

### D7. Docs

Invariant 38's "How the code upholds it today" gains one bullet: the
accordion section helper is the one owner of the section trio, section row,
open-section store, and launch entry for the letter-group trees. The
`gui-client` delta states the file compatibility. `CONTEXT.md` terms stay:
*Shows section row* and *Movies section row* describe behavior that does not
change.

## Risks / Trade-offs

- [The `Group(...)` constructor change touches many tests] → The change is
  mechanical. `make checks` finds every site.
- [`alias` hides a format change from a reader] → The field doc comment
  names the old field, and a config test loads a file with `movies_view_modes`.
- [An unknown key stays in the store forever] → The list holds one short
  entry for each destination. Reset UI State clears it.
- [A downgrade loses the saved Movies mode] → Accepted. The user sees Grouped,
  the default.
- [A generic helper for two callers can be too early] → The two trees already
  are identical copies, and issue #1143 asks for the merge. The helper stays
  limited to the letter-group trees and does not cover Podcasts, feeds, or
  Music.

## Migration Plan

No data migration. The loader reads `movies_view_modes` as `view_modes`. The
first save after the upgrade writes `view_modes`. No rollback step is needed.
