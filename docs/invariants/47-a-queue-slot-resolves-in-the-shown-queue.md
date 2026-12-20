# Invariant 47 — A queue slot resolves in the queue the panel shows

**Scope:** the queue selection menu
(`crates/mbv-client-core/src/app/dispatch/context_menu/menu.rs`), the queue
surface projection (`crates/mbv-client-core/src/app/queue_surface.rs`), the
shown-entry accessors (`crates/mbv-client-core/src/app/state/queue_link.rs`,
`state/named_queues.rs`), and the GUI row menu
(`crates/mbv-gui/src/gui_core/gui_client_state/row_menu.rs`).

## The invariant

Every `QueueSlotId` a Client holds was painted from `App::displayed_queue()`:
the shown entry's queue, which is a resting Named queue while one is shown. A
path that resolves such an id SHALL read `displayed_queue()`, and the edit it
sends SHALL name that same queue (`App::queue_edit_target()`). Resolving the id
in the current queue's `local_view` alone SHALL NOT stand in for it.

## Why it matters

One Owner's queues each number their slots from one, so a shown queue's slot id
usually names *a* slot in the current queue too. Resolving the wrong view
therefore finds a different item with no missing slot, no refused edit, no
error, and no toast: the action looks like it ran and changed nothing. A bulk
played mark built that way wrote item state on rows the user never selected and
left every selected row unplayed — the reported Queue bug that made the
selection menu look inert while the server had already marked the current
queue's items.

The single-row queue menu never had the defect: it resolves its row through
`displayed_queue()`. A bulk entry that resolves another view is a failure only
the multi-selection shows, which is why the two paths have to read the one
accessor.

## How the code upholds it today

- `App::build_queue_selection_menu` resolves each marked slot through
  `displayed_queue().slot(id)`, so `Mark played` and `Mark unplayed` carry the
  marked rows' own item ids and `Remove` names those slots.
- `GuiCore::open_gui_row_menu` resolves the single row's index and item through
  `displayed_queue()`, so the per-row entries and the selection entries read one
  queue.
- `queue_surface_projection` fills the Queue Surface's content from
  `displayed_queue().slots()`, so the ids the window sends back are the shown
  rows' own, and `sync_queue_surface` resets presentation when the shown entry
  changes.
- `App::queue_edit_target()` names the shown queue on the shown entry's owner,
  so the removal the same menu lists reaches the queue the marks came from.
- `queue_selection_mark_played_names_the_shown_queues_rows`
  (`crates/mbv-client-core/src/app/tests/context_actions.rs`) pins the pair: a
  shown resting queue's two slots build `Mark played` over that queue's two
  items, never over the current queue's items at the same slot numbers.

## Where it still fails

- `App::propagate_played_to_queue` sends an accepted mark's progress update to
  `queue_link(QueueLink::Local)` whatever entry the panel shows, so a peer-shown
  queue's rows keep their old played state until the peer reports again.
- `queue_item_capabilities` marks every Emby queue slot played-state capable, so
  a selection of Emby music rows lists `Mark played` although the per-row queue
  menu omits it (`!item.is_music()`) and the context-menu spec excludes music.
