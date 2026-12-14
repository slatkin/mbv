# Proposal: tree-list-visual-hierarchy

## Why

The GUI tree lists (Shows, Music, the Playlists screen) no longer show their hierarchy. Every level paints the same 56/42/28 px row on near-equal fills with a 1 px divider, a level-1 row starts at the same x as its group label, and the 3 px tree rails on open parents add lines without telling depth. The problem is worst for a one-child parent (a single-season show, a single-album artist), where the user opens two rows to reach one list.

The focus of this change is the row style of the hierarchical list. Depth must read from surface and indent alone.

## What Changes

- **Three surfaces, all solid Everforest Dark Hard tokens, no lines.**
  - Level 0, the group rows (Shows section rows, Music collection rows): a raised `bg1` band, about 30 px high, with a left chevron, a mono uppercase letter-spaced label in `grey1` (`green` while open), and the count directly after the label in `grey0`.
  - Level 1, the rows under a group (series, artists, playlists, Recent/Upcoming/Favourites items): a flat `bg0` row, about 44 px high, indented 16 px past the band's text. It has a thumbnail, a title, and mono meta in `grey0` at the right end. It has no divider. A selected row is filled with `bg2`.
  - Level 2 and deeper (seasons, albums, episodes, tracks, playlist items): the *Leaf well*, a recessed `bg_dim` surface inset to the level-1 indent, with 30 px rows. Season and album rows keep their *Branch swatch* at 14 px. Episode and track rows paint a mono index on the left and the duration on the right. The episodes of an open season in a multi-season show stay in the same well, indented so their index lines up with the season title.
- **Remove every tree rail and every tree row separator**: the open-root rail, the group rail, the row divider and tail divider, the well's inner rules, its top shade and its bottom lip, and the branch row's state chevron.
- **Flatten one-child parents in the projection.** A series with exactly one season opens directly to its episodes, and its count reads `8 episodes`. An artist with exactly one album opens directly to its tracks, shows the album title under the artist name, and its count reads `12 tracks`. Parents with more than one child do not change.
- **A 12 px gap between Favourites and `#`** in the Shows tree.
- Music's letter headings inside a collection keep their current look. They do not open or close, so they do not get the band. The letter rail and the Shows letter rows keep their behaviour.

### Decisions recorded with the user

- Music: only collection rows take the level-0 band. Letter headings stay as they are.
- Episodes of an open season in a multi-season show stay in the same well, indented by the swatch width plus its gap.
- The glossary keeps the term *Leaf well (GUI)*. Its definition widens to hold branch rows too. The docs never say "tray", because *Tray* is the desktop status icon.

### Not in scope

- The Hero and its season sections. They do not reuse the tree's swatch or well look.
- Flat Library lists, the Queue, Workspace tables, Snapcast.
- The shared hover veil. It is the existing pointer look of every list, not a surface, and it stays.
- No setting, toggle, or alternative layout.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `gui-tree-navigation`: a one-child parent opens directly to its grandchildren, and its count names them. The row look itself is paint, so no requirement pins it (project spec rule).

## Impact

- `crates/mbv-gui/src/gui_core/gui_library/shows_projection/neutral/rows.rs`, `music/neutral/tree.rs`, `music/resolve.rs`, `shows_open_loads.rs`: flattening, the Shows spacer, and the loads a flattened open starts.
- `crates/mbv-gui/src/window/components/list/library/tree/` (`branch.rs`, `leaf.rs`, `paint.rs`, `geometry.rs`, new `band.rs` and `root.rs`), `library/tree.rs`, `library/heights.rs`, `list/viewport/heights.rs`, `list/row.rs`, `list/host.rs`, `list/host/rails.rs`, `list/host/thumb.rs`, `list/viewport/shell.rs`, `library/tree/pinned.rs`, `window/components/tree_rail.rs` (deleted).
- `crates/mbv-gui/assets/app.css` (tokens), then `make gui-css`.
- `CONTEXT.md` (*Tree list*, *Leaf well (GUI)*, *Branch swatch (GUI)*).
- No new dependency. No ctrl protocol, Owner, or core (`mbv-client-core`) change.
