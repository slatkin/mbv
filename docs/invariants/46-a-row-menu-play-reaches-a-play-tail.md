# Invariant 46 — A row menu entry that plays reaches a play tail

**Scope:** the GUI Library panel's row-menu execution
(`crates/mbv-gui/src/gui_core/gui_library/item_menu.rs`, `item_menu/selection.rs`), the shared
context-menu executor (`crates/mbv-client-core/src/app/dispatch/context_menu/actions.rs`), the
folder play and shuffle tails (`crates/mbv-client-core/src/app/dispatch/library/shuffle_folder.rs`),
and the pinned view rule that reads the result (`crates/mbv-gui/src/window/pin/state.rs`).

## The invariant

Every row-menu entry that starts playback SHALL reach a play tail — one of the calls into
`advance_user_play_epoch` — on every screen that paints the row, with the same result. An entry whose
row context the screen does not know (a Home row names no library) SHALL still play: the unknown
context may change the route, the fetch shape, or the queue source, and it never turns the entry into
a no-op. Enqueue SHALL NOT reach a play tail, and it SHALL NOT replace the queue.

## Why it matters

`user_play_epoch` is the only signal a Client reads to know that a user play started. The GUI's pinned
window reads it as the pin rule's `played` fact: a moved epoch shows the Queue in the Queue view, and
an untouched one keeps the view and the pick. An entry that plays nothing moves nothing, so it looks
exactly like an Enqueue to the window: the Mini browse stays, the queue the user asked for never
appears, and both failures — a menu entry that does nothing and one that plays without showing the
Queue — are the same dead row menu to the user.

The failure hides well because the entry's label comes from the shared menu builder, which is
capability-driven: the menu keeps offering Shuffle while the executor can no longer resolve what the
entry needs, and the executor's `if let Some(...)` drops the action with no error, no toast, and no
log line.

## How the code upholds it today

- The GUI Library panel's row target carries the row's own library
  (`GuiLibraryMenuTarget::Library { lib_idx, item }`), and `run_single_menu_entry` hands it to
  `App::execute_context_action_for_library`, so the shared executor never re-reads the active tab for
  a row whose destination is known. A Home target passes `None` and states that it names no library.
- `App::execute_context_action_with_stores` keeps the tab-resolved library for the surfaces that
  address a cursor rather than a row (the TUI's menus, the GUI's Music, Audiobookshelf, and Feeds
  rows), and it delegates to the same executor, so one dispatch chain serves every Client.
- `App::shuffle_folder` takes `Option<usize>` and always runs: an unknown library keeps the broad
  playable-items fetch and `PlayOrigin::NavContext`, and everything it plays goes through
  `play_items_routed`, which advances the epoch when the Owner accepts the replacement.
- `crates/mbv-client-core/tests/core_api/user_play_epoch.rs` pins both halves of the contract: a row
  menu's Shuffle moves the epoch and replaces the Owner queue with no library tab naming the row's
  library, and the same row's Enqueue moves nothing.

## Where it still fails

- `item_actions::play_library_item` answers a folder row with no library collection type by
  returning, silently. The library index comes from the row's own store lookup, so a frame the
  library store no longer holds reaches it; the entry then plays nothing and moves no epoch.
- A multi-selection's bulk Play and Shuffle carry no library at all: they play and move the epoch,
  but their route origin is the navigation context even when every row belongs to one library.
