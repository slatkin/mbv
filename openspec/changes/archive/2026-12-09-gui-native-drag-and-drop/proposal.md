# Proposal

## Why

The GUI Client has no way to drag a Library item into the Queue, and the Queue's own drag reorder
does not feel like a desktop list. Its ghost jumps from row to row inside the anchor row, the
insertion line flickers at each row's middle, a long queue does not scroll during a drag, positions
that move nothing still show a line, and a release outside the Queue still moves the row. The user
wants drag and drop with the quality of a native desktop app, built on the window's own pointer
events, because the HTML drag events panic in `dioxus-native-dom` (ADR 0039).

## What Changes

- New: **a drag from the Library into the Queue.** A Library list row (flat or tree) and a
  Workspace row (the Hero's list band and the Music artist page) can be dragged when the row offers
  Enqueue. A drop on the Queue inserts the row's items at the insertion line, in the shown queue,
  with the same resolution as the row's Enqueue. Search results are not a drag source in this
  change.
- New: **one window drag session for every list drag.** The Queue's reorder moves onto it. The
  session carries the source list, the dragged row or rows, the pointer, and the point where the
  user grabbed the row.
- Changed: **the Snapcast screen's Snapclient drag moves onto the same session.** Its rule does not
  change: a drop onto a group moves the Snapclient, and a marked row takes the marked set. It gets
  the same preview and the same cancel rule, and its target shows as the whole group instead of an
  insertion line.
- New: **a compact floating preview card** that follows the pointer above both panels at the offset
  where the user grabbed the row. It shows the row's art, its title, and its kind or subtitle, and
  `+N` when it carries more than one row.
- Changed: **the Queue drop target.** It paints one steady insertion line with hysteresis, scrolls
  the list while the pointer rests near its top or bottom edge, shows no line at a position that
  changes nothing, and dims the source rows of a reorder. An empty queue shows its whole body as
  the target.
- Changed: **a release outside the Queue cancels.** The drag still follows the pointer outside the
  window and back. The line goes away while the pointer is outside the Queue, so what the user sees
  always matches what the release does. **BREAKING** for the current spec scenario "A Queue row
  drag ends outside the window", which drops at the last line shown.
- New: **a drag of a marked Queue row moves the whole marked set**, in queue order, as one Player
  owner edit and one undo step. A peer that does not advertise the new command still takes a
  one-row drag; a marked-set drag to it moves nothing and the Client reports why.
- New: **`UnifiedQueueMoveSlots`, an additive ctrl command** with its own capability and no protocol
  version bump. It moves one or more runs of slots, each before an anchor slot or to the tail, as
  one edit.
- Changed: **"no Play next" is narrower.** The GUI Client still offers no button, menu entry, or key
  that admits an item directly after the active slot. A drop at the line directly below the active
  row inserts there, as a drag already moves a queued slot there.

## Capabilities

### New Capabilities

- `gui-drag-and-drop`: the GUI Client's list drag session: which rows can start a drag, the preview
  card, the Queue as the drop target with its insertion line, autoscroll, and no-op state, the drop
  effects for a Library or Workspace source and for a Queue reorder, a marked-set drag, cancel, and
  the Snapcast screen's Snapclient drag mechanics. `gui-snapcast-screen` keeps its move rule and
  takes no delta.

### Modified Capabilities

- `gui-client`: "The queue shows a row menu and drag reorder" points its drag scenario at
  `gui-drag-and-drop`; "One drag gesture serves every drag" cancels a list drag released away from
  its drop target and names the Library, Workspace, and Snapcast sources; "The GUI Client offers no
  Play next" no longer covers a drop; "The Client core holds the player panel's interaction state"
  names every carried row and the Library drop act.
- `ctrl-protocol`: the new `UnifiedQueueMoveSlots` command and its capability.
- `unified-playback-queue`: a slot-run move as one canonical-queue edit, and undo of a multi-slot
  move as one step.

## Impact

- `crates/mbv-ctrl`: the `UnifiedQueueMoveSlots` variant, its capability, the hello accessor, wire
  tests, and the `protocol/ctrl/v10/` fixtures.
- `crates/mbv-queue` and `crates/mbv-daemon`: the slot-run move and its Owner handling in
  `control_queue.rs`; `crates/mbv-remote-player` sends it.
- `crates/mbv-client-core`: an insert-at-anchor path beside each Enqueue resolution, the group move
  and its undo entry, the capability fallback for a peer without the command.
- `crates/mbv-gui`: the drag session replaces the list use of `components/gesture.rs`, the per-list
  driver `list/viewport/drag.rs`, and most of `list/viewport/reorder.rs`; a root preview layer; the
  Queue and Snapcast drop targets; the LIST BASE drag source for the Library and Workspace levels; a
  new `GuiListAct` variant for a cross-list drop. The scrubber keeps the gesture.
- Docs: `docs/architecture/gui-client.md` (the drag section), `CONTEXT.md` terms for the drag
  session and the drop target, and an invariant if the implementation finds an unenforced rule.
- No new dependency.
