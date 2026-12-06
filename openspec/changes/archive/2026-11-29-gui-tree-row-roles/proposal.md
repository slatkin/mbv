# Proposal

## Why

In the GUI trees, the child rows of an open parent paint plainly and do not read as part of their
parent. The planning brief `~/mbv-tree-rows-brief.pdf` (2026-11-27, Music used as the worked
example) gives each tree row a role — root, branch, or leaf — and a look that joins an open
parent's children to it: a rail on the open root, one group fill with a muted rail under it,
branch rows told apart by a flat colour swatch, and the leaf rows in one recessed well.

The 2026-11-21 change `gui-tree-indent-guides` deferred this "group framing" on purpose. This
change adds it, and it replaces the indent guides that the group framing makes redundant.

This plan was first written for the per-destination painters. `gui-component-architecture` has
since replaced them: the three trees now paint through one TREE level over LIST BASE and one row
host (that change's `design.md`, D1 to D4). The redesign is therefore one
edit in one place, and it reaches the three trees together.

## What Changes

- The change applies to every GUI tree list. The code holds three, all painted by the TREE
  level: the Music list (artist → album → track), the Shows All view (series → season →
  episode), and the Playlists tree (playlist → item). The brief also names Movies, YouTube,
  Podcasts, Audiobooks, and Feeds. In the GUI these are FLAT lists that do not expand, so they
  do not change (design, "Inventory").
- An open root row (artist, series, playlist) shows a bright rail on its left edge. The rows
  under it sit on one group fill with a muted rail that runs to the group's last row.
- A branch row (album, season) is taller. It shows a flat swatch whose colour follows the row's
  position among its siblings, its title, a secondary line (the year, and the count and total
  time once open), and a state mark at the trailing end. An open branch row shows a green-tinted fill and a brighter title. A branch row loads no
  artwork, as today.
- The leaf rows (track, episode, playlist item) of one parent sit in one recessed well, with a
  separator between rows. In the depth-2 tree (Playlists) the well sits directly under the
  open root, in the same group, with no branch rows and no swatches.
- **BREAKING (look)**: the indent guides go. The rails and the group fill replace them. Three
  `gui-client` requirements about guides are removed.
- New canvas tokens carry every new value: the rails, the group, the open branch, the well,
  its edges and separator, and the five swatch colours. No painter names a hex value. They
  join the list look tokens of `gui-component-architecture` D10 (`--list-row-fill-nested` takes
  the retuned group fill).
- No behaviour changes: press, double-click, Enter, the hover controls, Expand all and
  Collapse all, the filter, the refresh, the pointer target, the sort, and every data fetch stay
  as they are.
- The domain names "chip" and "tray" collide with `CONTEXT.md` (*Fact pill* avoids "chip";
  *Tray* is the desktop status icon). The change names them *Branch swatch* and *Leaf well*.

## Decisions to confirm

`design.md` → Open Questions holds thirteen Yes/No questions, the three of brief §9 among
them, each with a default. The tasks follow the defaults. A different answer changes the named
tasks before work starts. Questions 1 to 13 are unchanged by the component refactor.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-client`: removes the three indent-guide requirements; adds the group, the leaf well, the
  branch swatch, and the open-branch requirements; updates "Library lists and Workspace tables
  paint through shared parts" (the text `gui-component-architecture` leaves) so that a nested
  parent paints as a branch row and a leaf as a leaf row, where it names one "tree row" today.

## Impact

All paths are on `main` after `gui-component-architecture` merges, under
`crates/mbv-gui/src/window/components/list/` unless they say otherwise.

- `host.rs` and new `host/branch.rs`, `host/leaf.rs`: the branch and leaf painters replace
  `nested()`; `flat()` paints the open root's rail. `host/guides.rs` becomes `host/rails.rs`.
- `library/tree.rs` (`painted()`, `TreeExtra`): computes each painted branch's sibling position
  and each painted leaf's well edge. `row.rs` (`RowExtra`) carries them to the host and the
  viewport; `viewport/heights.rs`, `window.rs`, `scroll.rs`, and `reorder.rs` read a row's
  height through one helper that adds the well's gaps. `library/heights.rs`: the branch row is 42 px.
- `components/tree_guide.rs`: replaced by `components/tree_rail.rs`.
- `crates/mbv-gui/src/gui_core/gui_library/music/neutral.rs` and
  `shows_projection/neutral.rs`: a branch row's secondary line and facts move into `cells`.
- `crates/mbv-gui/assets/app.css` and the committed `app.generated.css`: new tokens, one
  retuned token, two retired tokens.
- Docs: `CONTEXT.md` (two terms; the *Tree list* entry), `docs/architecture/gui-client.md` (tree
  rows, Blitz gaps), `docs/invariants/38-…` and `30-…` (the `TreeGuide` name).
- Out of scope: the TUI trees, the Hero and its Workspace tables, the Queue and player panel,
  all flat lists, sorting, fetching, and the open/close logic.
- Branch state: `feat/gui-tree-row-roles` holds groups 1 to 4 built on the old painters. Only
  group 1 (terms and tokens) carries over; the rest rebuilds on the TREE level after the
  rebase (`tasks.md`, group 2).
