# Design

## Context

See `proposal.md` for the motivation. The specs in this change hold the behaviour.

The pinned window's state is the window-scope signal `PinState` (`crates/mbv-gui/src/window/pin/state.rs`): `Unpinned`, or `Pinned { view }` with `PinnedView::Queue` or `PinnedView::Full`. Pure rules in that file decide every transition: `pinned_destination_view` (header press), `pinned_play_view` (accepted user play), `pinned_focus_loss_view`, and `pinned_collapse_view`. `pinned_columns` decides which columns paint. The drain (`crates/mbv-gui/src/window/app/drain.rs`) applies the play, collapse, and focus-loss rules. The header press reaches `destination_pressed` (`crates/mbv-gui/src/window/app/views.rs`).

The unpinned Mini window has its own pick, the `MiniView` signal (`Queue` or `Library`), and `painted_view` lets an open Playlists or Snapcast screen take the Library slot. No pinned rule touches `MiniView`, so an Unpin returns to the pre-pin Mini pick.

A pinned Queue view is the Mini arrangement: its Library column width (window width minus the Queue column width) is zero. In Mini the Library panel paints no Hero pane and no Hero overlay: the overlay opens only in Narrow (`crates/mbv-gui/src/window/components/library.rs:248`). So the Library panel at the Queue view's width already paints no Hero.

The inner-edge handle (`crates/mbv-gui/src/window/pin/edge_handle.rs`) clamps a Queue view drag to 400..800 px (`QUEUE_PANEL_WIDTH_PX`..`QUEUE_PANEL_MAX_WIDTH_PX`) and a Full view drag by `full_view_width` (at least the Queue column width plus the Library's Mini threshold).

Work outside this change, uncommitted in the main workspace when this design was written, adds the Mini dropdown's Queue row and `HeaderPress::Queue`. In a pinned window that press sets the Queue view. This change builds on that press.

## Goals / Non-Goals

**Goals:**

- One pinned state that holds both the view and the Queue view's pick, so every pinned rule stays a pure function of that state.
- Keep the Full view's drawer rules (covering, learned width, focus loss, collapse) as they are. Only the way in and out changes.

**Non-Goals:**

- No change to the unpinned window. `MiniView`, `painted_view`, and the unpinned header rule stay as they are.
- No Client core change. The pick is window-side state, as `PinState` is.
- No change to how the Library summary panel stores its tab, mode, or window.

## Decisions

### D1: The pinned state holds the Queue view's pick

`PinState::Pinned` gets a second field, `pick: MiniView`: `Pinned { view, pick }`. `pick` is the Queue view's choice, the Queue or the Mini browse. It stays the same while the Full view or the rail shows, so a Full view close and a rail expand show it again (spec "The Queue view keeps its pick"). A pin commit sets `Pinned { view: Queue, pick: Queue }`. An Unpin drops the field, and the unpinned `MiniView` signal stays untouched, so the pre-pin pick comes back.

Alternative: use the unpinned `MiniView` signal for the pinned Queue view too. Rejected: a pin from an unpinned Mini window that shows the Library must show the Queue, and an Unpin must show the Library again (spec "A pinned window has a Queue view and a Full view"). One signal cannot hold both picks.

Alternative: a third `PinnedView::Browse`. Rejected: the Full view must remember whether it came from the Queue or from the Mini browse, so the pick is a second axis, not a third view.

### D2: The columns follow the view and the pick

`pinned_columns(view, pick)` returns:

| View | Pick | Queue column | Library column |
| --- | --- | --- | --- |
| Queue view | Queue | yes | no |
| Queue view | Library | no | yes, in the Queue column's place |
| Full view | either | yes | yes |

The rail is the Queue view while the panel is collapsed. It paints the Queue panel's rail whatever the pick, because the collapse rule already routes the rail through the Queue column. The Library column still needs its content (`panel_shows`), as today.

In the Queue view, an open Playlists or Snapcast screen paints in the Library slot only under the Library pick (D4 sets that pick when a screen opens). This differs from the unpinned `painted_view`, which paints a screen under either pick. The reason: a Full view close keeps the pick (spec "The Queue view keeps its pick"), so a screen that the user opened in the Full view must not take over a Queue view that showed the Queue.

### D3: The header rule

`pinned_destination_view` becomes `pinned_header_press(view, pick, press, already_active) -> (PinnedView, MiniView)`:

- Queue view, a destination press (dropdown row, Home icon): `already_active && pick == Library` gives the Queue pick; any other press gives the Library pick. The view stays the Queue view.
- Queue view, `HeaderPress::Playlists { screen_shows }`: `screen_shows` gives the Queue pick (the press's own `Toggle` closes the screen); otherwise the Library pick.
- Queue view, `HeaderPress::Queue`: the Queue pick.
- Full view, a press on the active destination (or `HeaderPress::Playlists { screen_shows: true }`): the Queue view, pick unchanged.
- Full view, any other press: the Full view, pick unchanged. `HeaderPress::Queue` cannot come from the Full view, because the Full view is never Mini (its minimum width leaves the Library column at least the Mini threshold), but its arm sets the Queue view with the Queue pick for completeness.

`destination_pressed` calls the rule in its pinned branch, in place of today's `pinned_destination_view` call and the `HeaderPress::Queue` pinned arm.

### D4: The Queue pick closes the covering screens; a screen opens under the Library pick

While the pinned window shows the Queue view with the Queue pick and the Playlists or Snapcast screen is open, the window sends `GuiPlaylistsCommand::Close` or the Snapcast screen's close command. One effect on the pin state and the screens' open facts does this. It covers every route to that state: the Queue row, a play, and each close of the Full view (a press outside the window, a collapse, the drag snap, the active tab). Otherwise the screen stays open and does not paint, the header marks Playlists as active, and the next Playlists press reads `screen_shows` as true. The press's own `Toggle` then closes the hidden screen, D3 keeps the Queue pick, and nothing visible happens (`open_playlists` in `library_top_bar.rs` sends `Toggle` and reports the screen's open fact). The second Playlists press in the Mini browse needs no extra close, because its own `Toggle` closes the screen.

The open effect below fires only when a screen opens. The close effect fires only while the Queue pick holds. A Playlists press under the Queue pick sets the Library pick (D3) before its `Toggle` opens the screen, so the two effects do not conflict.

When the Playlists or Snapcast screen opens while the pinned window shows the Queue view, the window sets the Library pick. One effect on the screens' open facts does this, beside the existing Find in Library reveal effect in `crates/mbv-gui/src/window/app.rs`. That covers the Playlists icon, the dropdown's Playlists row, and the Snapcast icon's right-click with one rule. A destination press already closes the Playlists screen first (`library_top_bar.rs`), so a list and a screen never both claim the Library pick.

### D5: A play sets the Queue view and the Queue pick

`pinned_play_view(state, played)` returns `Pinned { view: Queue, pick: Queue }` when `played` holds and the state is pinned with the Full view or with the Library pick. It returns nothing for the Queue view with the Queue pick and for an unpinned window. The drain already compares `user_play_epoch` before and after each batch, and only accepted user plays advance it. So enqueue, a refused or cancelled play, and a remote-control Play change nothing (spec "A play shows the Queue"). D4's close effect then closes an open screen.

### D6: Focus loss and collapse keep the pick

`pinned_focus_loss_view` and `pinned_collapse_view` keep their rule (Full view to Queue view) and keep `pick` as it is. A focus loss in the Queue view, with either pick, writes nothing.

### D7: Find in Library reveals in place

The reveal effect in `crates/mbv-gui/src/window/app.rs` sets the Library pick for a pinned Queue view instead of the Full view. It leaves a pinned Full view and the unpinned `MiniView` rule as they are.

### D8: The inner edge snaps between the views

The edge handle gets a pure rule, `pinned_drag_snap(view, pointer_width, dragged, output, gutters) -> Option<PinnedView>`:

- Queue view: `Some(Full)` when the pointer width passes `QUEUE_PANEL_MAX_WIDTH_PX + SNAP_PULL_PX`.
- Full view: `Some(Queue)` when the pointer width falls below the Full view's minimum width (the low clamp of `full_view_width`) minus `SNAP_PULL_PX`.
- Otherwise `None`, and the drag resizes as today.

`SNAP_PULL_PX` is 48 px: far enough past the clamp that a drag to the limit does not snap by accident, and short enough to read as one pull. On a snap the handle sets `PinState` to the new view, with the pick unchanged, and marks the drag as spent: every later move of that press changes nothing, and the release ends it. The width that the drag saved before the snap stays saved: the Queue column at its maximum, or the Full view at its minimum. The size effect then sends the new view's width (the saved Full view width, or the saved Queue column width), and the right-dock animation applies as for any view change.

Alternative: keep resizing after the snap. Rejected: the Full view's learned width is usually far from the pointer, so the next move would pull the window to the pointer and below the Full view's minimum, and snap straight back.

### D9: The Mini browse hides the summary panel

The window passes one fact, `mini_browse` (pinned, Queue view, Library pick, and no covering screen), to the Library panel. While it holds, `crates/mbv-gui/src/window/components/library.rs` does not mount `LibrarySummaryPanel`. The list's own measured box then takes the panel's height. The summary panel's tab, mode, and window are core state, so they are not lost and paint again in the Full view.

The Library key map (`crates/mbv-gui/src/window/components/list/library/keys.rs`) routes a key to the list that the pointer marks (`pointer_list`), and `painted_caps` matches the summary panel's list id as one of the painted lists. The map has no focus. While `mini_browse` holds, `painted_caps` must not match the summary panel's id. Otherwise a pointer marker left on the unmounted panel uses up each key, and the key does nothing until the pointer moves. The Library panel passes the same fact into the key map. It does not change the section frame, so the Full view gets the summary panel back with no core round trip.

### D10: Docs

- `CONTEXT.md`: a new `### Mini browse` term under the pinned-window terms; the `Queue view` and `Full view` terms say that the drag opens the Full view, that the header browses in place, and that the Queue view keeps its pick.
- `docs/architecture/gui-client.md`, "The pinned window": the state shape, the column table, and the transition table follow D1 to D8.
- `docs/invariants/45-find-in-library-resolves-through-painted-frames.md`: the pinned Queue view reveals the Mini browse, not the Library column beside the Queue.
- `crates/mbv-gui/AGENTS.md`: the pinned-window lines that name the header opening the Full view.

## Risks / Trade-offs

- [The `QUEUE` row work changes `destination_pressed` while this change is planned.] → Task 1 reads the landed code first and builds D3 on it. If that work has not landed, the implementer stops and reports it, and does not write it again.
- [A user who used the header to open the Full view loses that path.] → The drag is the new path, and the spec's REMOVED notes name it. The active-tab press in the Full view still closes it.
- [A snap during a right-dock drag: the container width changes under the pointer.] → D8 marks the drag spent on a snap, so the changing container does not feed back into the width.
- [The key map and the painted panel disagree about the summary panel.] → D9 drives both from one `mini_browse` fact.
- [The Mini browse at 400 px is narrow for wide list layouts.] → The Library panel already lays out at Mini widths in the unpinned window. No new layout work.

## Migration Plan

None. The pinned state is window-side and not saved, apart from the pinned bit, which does not change.
