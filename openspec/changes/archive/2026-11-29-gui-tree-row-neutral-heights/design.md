# Design

## Context

PR #1078 added tree rows. It put two things in shared code: the leaf well gaps (through
`RowExtra::tree_facts` read by `RowHeights::of`) and the tree look (in `RowHost`, which branches on
`role` and `depth`). The proposal holds the motivation. `docs/invariants/30` holds the rule: a base
takes data only and is never bent to one consumer. `Extra::paint_row` already exists
(used by Queue and Workspace); `TreeExtra::paint_row` returns `None` today.

## Decisions

**D1. Height is a neutral row fact.** `ListRow` gains `extra_height: f32` (default `0.0`): the
painted pixels the level adds to the role's height. `RowHeights::of(row)` becomes
`height(row.role) + row.extra_height`, with no `RowExtra` bound. Rejected: a
`Fn(&ListRow) -> f32` (a new parameter on every viewport function) and a precomputed slice (a second
structure that must stay in step with the rows).

**D2. One derive step.** `library/tree/paint.rs` already walks the rows once. It stays the only place
that computes sibling position and well edge, and it also sets `extra_height` (the well's top plus
bottom gap on a leaf, else `0.0`). `key_rows`, paint and heights read the result. The facts live
in `TreeExtra` alone. `TreeExtra::{Branch, Leaf}` drop any restatement of `row.role`; the painter
reads `row.role` and the extra's position facts.

**D3. The tree level paints tree bodies.** `TreeExtra::paint_row` returns the branch body, the leaf
body, or the plain tree root row. `RowHost` keeps spacer, heading, field, and the shared flat body
for a level that returns `None`. `RowHost` no longer tests `depth == 0` or `role == Branch`. Branch,
leaf and rail code moves from `host/` to `library/tree/`. `host/rails.rs` `subtree_facts` stays
shared (the shell calls it).

**D4. One geometry source.** A `library/tree/geometry.rs` holds the branch height (42), leaf height
(28) and the swatch size. `library/heights.rs` and the tree painter both read it.
`LEAF_BUTTON_PX` goes.

**D5. `states.step` once.** `library/keys.rs` merges the two arms so one call serves every row
kind.

**D6. Look is checked by looking (invariant 30.4).** The last group is a manual check by the user:
Music, Shows All and Playlists, open and closed, filter on, next to Movies. Unit tests do not stand
in for it.

## Risks

- Group 3 moves about 570 lines. A moved painter that reads `RowExtra` generics must now read
  `TreeExtra` directly; a missed edge shows as a paint diff, not a compile error.
- The well gap stays inside the row's box. If the painter and `extra_height` disagree, rows
  mis-scroll. D2 sets both from one `WellEdge`.

## Tests

Minimum, functionality only. Keep one contract in the derive step (sibling count and well edge
survive a filter, and `extra_height` equals the edge's gaps) and one in `viewport/tests.rs` (layout
total is role heights plus `extra_height`). Delete the `LeafFacts` fixture. No label or shape tests.
