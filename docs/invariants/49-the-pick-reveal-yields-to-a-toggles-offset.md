# Invariant 49 — The pick reveal yields to the offset a user's toggle owns

**Scope:** the pick reveal and the tree's anchor settle
(`crates/mbv-gui/src/window/components/list/viewport/shell/reveal.rs`,
`crates/mbv-gui/src/window/components/list/library/tree/write.rs`).

## The invariant

1. A pick whose row the window does not paint is still the pick. The reveal
   remembers the picked key, not the span it had, so a parent the user closes
   and opens again is the same pick and never a navigation.
2. The reveal writes the list's offset for a key it has not handled yet, or for
   the same key while the user has not scrolled since the reveal's own write.
   Nothing else writes it.
3. While any row of the list carries an open or close mark, the accordion's
   anchor owns the offset: the reveal writes nothing, whatever the key's
   history.
4. Once a user's own toggle painted the pick's row in, the reveal leaves that
   key's scroll alone for as long as it stays the pick.

## Why it matters

Live testing on the Movies tree found the pick fighting the accordion. The
picked movie sat inside the closed `G-I` letter group, so the window painted no
such row and `pick_span` answered nothing; the reveal read that as the list
holding no pick and forgot its record. Clicking `G-I`'s header at the top of the
scrollbar then painted the row back in, and the reveal — now believing a
navigation had moved the pick — scrolled the list into the group, overwriting
the offset `settle_anchor` had just written to keep `G-I` where the user left
it. The spec requires the opposite: an open that closes a sibling above the
opened row leaves that row at the same place in the view
([gui-tree-navigation](../../openspec/specs/gui-tree-navigation/spec.md)).

The same write exposed a second symptom. The reveal asked for an offset the
scroll content could not reach yet, because the rows entering the list were
still at the height the `tree-row-enter` keyframes start them at (no height).
Blitz clamped the scroller, the window painted for the offset the store held,
and the difference showed as a blank strip under the last painted row. Clicking
the header again settled it.

## How the code upholds it today

- `pick_span` answers the picked key with the row's span *optionally*, so the
  reveal can tell a hidden pick from no pick at all.
- `use_pick_reveal` holds one `Picked { list, key, written, user_owned }`
  record. A key it already holds keeps its record through spans that come and
  go; a key it does not hold is the navigation that may write. `written` carries
  the offset the reveal's own write left, so a list the user has scrolled since
  is the user's. `user_owned` is set when the user's own press selected the key
  or when a toggle-owned run reaches the row (whether or not the key already has
  a record), and from then on the reveal keeps its hands off that key. Remembering
  a pressed key instead of clearing the record stops a subsequent click on
  another row (a tree toggle or a collection band that leaves `frame.selected`
  unchanged while overwriting `pressed`) from reading the old pick as a fresh
  navigation and jumping the list to it.
- The shell passes `rows.iter().any(RowMotion::moves)` as `toggling`: the rows'
  own marks are the one fact that says a user's open or close is animating, so
  no level has to tell the base about its motion record.
- `a_toggle_that_paints_the_picked_row_in_keeps_the_offset` pins the hidden-pick
  reopen sequence, `clicking_another_row_to_toggle_keeps_the_offset` pins the
  pressed-pick + second-row-toggle sequence, and
  `a_pick_whose_row_lands_after_it_reveals` keeps the wait for a row that lands
  later, which is the Search paging case
  (`crates/mbv-gui/src/window/components/list/viewport/shell/tests.rs`).

## What remains unenforced

Nothing forces a second writer of a list's scroll store to declare whether it
may run while rows animate. `toggling` is derived from the rows' marks, so a
level that animates without marking its rows, or a new surface that scrolls the
store mid-animation, gets no compiler prompt; review of the writer and the two
tests is the guard.
