# Proposal

## Why

In the pinned window's Queue view, a pick from the destination dropdown grows the window to the Full view. The user cannot look at a library list without the window covering the tiled windows. The user wants to browse a library at the Queue view's width and get back to the Queue when they play.

## What Changes

- **Mini browse.** In the pinned Queue view, a destination pick from the header (a dropdown row, the Home icon, or the Playlists icon) shows that destination's list in the Queue's place. The window keeps its width. The list paints no Library summary panel and no Hero. A row pick only selects the row.
- **The way back to the Queue.** The dropdown's `Queue` row, a second press on the same destination, or a play shows the Queue again. A play returns after the Owner accepts it. Enqueue, a refused or cancelled play, and a remote-control Play keep the list. A press outside the window keeps the list.
- **BREAKING: the Full view opens by drag only.** A header press in the Queue view no longer opens the Full view. The inner-edge drag widens the Queue view up to its maximum. A pull past the maximum snaps the window open to the Full view at its learned width. In the Full view, a drag in past the Full view's minimum snaps the window back to the Queue view at its saved width. The Full view stays a drawer: it covers the tiled windows, and a play, a collapse, a press outside the window, or a press on the active destination's tab closes it.
- **The Queue view keeps its pick.** A close of the Full view without a play, and an expand from the rail, show what the Queue view showed before: the Queue or the Mini browse.
- **Find in Library** in the pinned Queue view shows the item in the Mini browse, not in the Full view.
- **Spec upkeep.** The `gui-client` arrangement text says that nothing can show the Library in Mini. That is already false for the unpinned Mini window and becomes false for the pinned Queue view. The text changes to say that Mini shows one panel at a time. The top-bar text records the dropdown's `Queue` row, which work outside this change adds.

The unpinned Mini window does not change. It keeps its summary panel, and a play there keeps the list.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `gui-pin-window`: the Queue view gets the Mini browse; the header no longer opens the Full view; the inner-edge drag snaps between the views; a play from the Mini browse shows the Queue; a Full view close and a rail expand keep the Queue view's pick.
- `gui-client`: the pinned top-bar scenario browses in place; the Mini dropdown's first row is `Queue`, and the trigger names `Queue` while the Queue shows; the Mini arrangement shows one panel at a time.
- `gui-library-summary-panel`: the Mini browse paints no summary panel.
- `item-library-navigation`: Find in Library in a pinned Queue view surfaces the Mini browse, with no Hero.

## Impact

- `crates/mbv-gui/src/window/pin/state.rs`: the pinned state holds the Queue view's pick; the header, play, focus-loss, and collapse rules change.
- `crates/mbv-gui/src/window/pin/edge_handle.rs`: the drag snaps between the views.
- `crates/mbv-gui/src/window/app.rs`, `crates/mbv-gui/src/window/app/views.rs`, `crates/mbv-gui/src/window/app/drain.rs`: the column choice, the header press, the Find in Library reveal, and the play return read the new pick.
- `crates/mbv-gui/src/window/components/library.rs`: the Library panel hides the summary panel in the Mini browse.
- `CONTEXT.md`: a new **Mini browse** term; the **Queue view** and **Full view** terms change.
- No new dependency. No Client core, ctrl protocol, or Owner change.
- This change builds on the uncommitted `QUEUE` dropdown row work (`HeaderPress::Queue` in `crates/mbv-gui/src/window/app/views.rs`). That work must land first.
