# Proposal

## Why

Issue #1079 (found in the `/simplify` review of PR #1078, `gui-tree-row-roles`) names five
altitude faults. The Library tree's well gaps and tree look live in shared GUI code. Every viewport
function needs `Extra: RowExtra` only so `RowHeights::of(row)` can read `tree_facts`. The shared
`RowHost` branches on `role == Branch` and `depth == 0` and holds the tree look. This bends a
shared piece to one consumer (`docs/invariants/30`). The fix is cheaper now, before a second tree
consumer copies the pattern.

## What Changes

- A row's painted height becomes a neutral per-row fact: `ListRow` carries an extra height. `RowHeights`
  and the viewport read the role plus that fact, and need no `RowExtra` bound.
- `RowExtra::tree_facts`, `TreeRowFacts` and the `Extra: RowExtra` bounds in `cached.rs`,
  `scroll.rs`, `window.rs`, `reorder.rs` and `list_states.rs` are removed.
- One derive step in the tree level computes sibling position and well edge, and the extra height.
  `key_rows`, paint and heights read its output. `TreeExtra::{Branch,Leaf}` stop restating `row.role`.
- `RowHost` keeps box, fill, hover and handlers. The tree level paints branch and leaf bodies through
  `Extra::paint_row`. The branch, leaf and rail code moves under `library/tree/`.
- Tree row geometry (28, 42, swatch) has one source, used by heights and by the painter.
- `keys.rs` calls `states.step(...)` once.
- **No look or behaviour change.** Music, Shows All and Playlists paint as they do on `main`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. This is a pure refactor, so `.openspec.yaml` sets `skip_specs: true`.

## Impact

- `crates/mbv-gui/src/window/components/list/` (`row.rs`, `host.rs`, `host/*`, `viewport/*`,
  `library/tree*`, `library/heights.rs`, `workspace`, `queue`) and `window/list_states.rs`.
- `docs/invariants/30-*.md` gains one line on neutral row height.
- No change to the core, the bridge frames, the CSS tokens, or any other crate.
