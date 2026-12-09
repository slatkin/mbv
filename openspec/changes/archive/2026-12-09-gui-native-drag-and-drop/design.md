# Design

## Context

See `proposal.md` for the motivation. The specs are `specs/gui-drag-and-drop/spec.md` and the deltas
for `gui-client`, `ctrl-protocol`, and `unified-playback-queue`.

The current state that shapes the approach:

- **The gesture.** `crates/mbv-gui/src/window/components/gesture.rs` holds `DragGesture`, the
  window's one press, threshold, capture, move, release, and cancel machine. It carries only points.
  The scrubber and the list reorder use it.
- **The per-list driver.** `list/viewport/drag.rs` (`ListDrag`) is the driver that each reordering
  list root mounts. The root captures the pointer at the motion that crosses the threshold and
  drives the gesture. Two lists use it: the Queue (`list/queue/view.rs:107`) and the Snapcast screen
  (`list/snapcast/view.rs:174`). A list turns reorder on when its row build passes its sink to
  `use_list_rows` (`viewport/cached.rs:83`). The Library list (`library/view.rs:126`) and the
  Workspace list (`workspace/view.rs:56`) pass none.
- **The reorder.** `list/viewport/reorder.rs` resolves the pointer against a row-box table built
  from the row heights. It splits each row at its middle, and it paints the insertion line and a
  rotated ghost row inside the anchor row's box. So the art disappears when the anchor row leaves
  the virtual window. A motion outside the list keeps the last anchor, and a release outside drops
  there.
- **The Queue drop in the core.** `core_thread/intents.rs:179` (`queue_reorder`) turns
  `GuiListAct::Reorder(key, anchor)` into `QueueRequest::MoveToIndex` through the Queue Surface
  state's drag preview. The App sends `UnifiedQueueMoveSlot { slot_id, to_index }`, where
  `to_index` is the index after the removal (`mbv-queue/src/playback_queue.rs:426`).
- **The Snapcast drop.** It resolves in the window: `snapcast/acts.rs` (`drag_move`) reads the
  anchor's row only as "the group this row belongs to", and a marked dragged row takes the marked
  Snapclients.
- **Enqueue in the core.** A Library row's Enqueue resolves through each destination's projection
  `resolve` to `GuiLibraryCommand::AddToQueue`, `AddArtistToQueue`, `HomeRow { verb: Queue }`, or
  `Row { verb: Queue }`. Then it reaches an App tail that calls `append_on_owner(items, None)`
  (`dispatch/actions.rs:441`). Only `do_enqueue_folder_before` and the undo re-append pass a
  `before` slot. The wire already carries `UnifiedQueueAppend { before }`. An Owner rejects a stale
  anchor (`daemon/control/queue_setup.rs:583`).
- **Whole-order edits in the Owner.** Shuffle computes a full order, applies it with
  `PlaybackQueue::reorder_slots`, publishes one snapshot, and sends one
  `PlayerCommand::QueueReorder(order)` that the run applies inside one handler
  (`control/queue_edit.rs:222`).
- **Engine facts.** HTML drag events panic in `dioxus-native-dom` (ADR 0039). Pointer capture works
  in the pinned Blitz fork (`blitz-dom` rev `20fc1bca`, `document.rs:2338`). A captured pointer
  takes its cursor from the capture target. The cursor values `grabbing`, `copy`, `no-drop`, and
  `not-allowed` map in `stylo_to_cursor_icon.rs`. The window has no `requestAnimationFrame`. Its
  timers run through the `Clock` seam (`window/clock.rs`).

## Goals / Non-Goals

**Goals:**

- One window drag session for the Library, Workspace, Queue, and Snapcast row drags, with one hover
  resolver, one preview, one cancel rule, and one capture site.
- The insertion line and the target highlight do not depend on which rows are mounted.
- A Library or Workspace drop resolves through the row's own Enqueue resolution. A drop can do
  nothing that the row's Enqueue control cannot do.
- A Queue group move is one Owner edit and one undo step.

**Non-Goals:**

- OS drag and drop (the Wayland data device): no drag out of the window and no drop from other apps.
- Search results, the Playlists screen, and Hero action buttons as drag sources.
- A drop on the Library (drag-out-to-remove), on the Queue chooser, or on another Named queue.
- Row animation (the gap that opens). The user chose a steady line.
- A placeholder row while a folder resolves. Enqueue shows none today, and a drop shows none.
- A change to the TUI Client's drag (`queue-canonical-list`).

## Decisions

### D1. A list drag session over the existing gesture

A new module, `crates/mbv-gui/src/window/components/list_drag.rs` (with `list_drag/`), holds
`ListDragSession`. The root creates it once and provides it as context, as it does with
`DragGesture` today. The session owns every list drag: the payload, the last pointer, the hover
target, the preview, and the drop-target registry. It arms the existing `DragGesture` with its own
handlers, so the threshold, the `took_release` click hold-back, the Esc rule, and the cancel causes
keep one implementation. The scrubber keeps its direct use of `DragGesture`.

Alternatives: grow `reorder.rs` per list (rejected: no list can paint over another panel, and every
list would have to repeat the cross-list rule); HTML drag events (rejected: they panic); the OS data
device (rejected: out of scope, and Blitz has no support for it).

### D2. One capture site: the window root

A list drag captures the pointer on the window root (`main#mbv-root`, `window/app.rs`) at the motion
that crosses the threshold. The root's `onpointermove`, `onpointerup`, `onlostpointercapture`, and
`onclick` handlers drive the session. They already exist for activity reporting and the click
hold-back. The per-list driver `list/viewport/drag.rs` (`ListDrag`, `use_list_drag`) and its wiring
in the Queue and Snapcast roots are deleted.

Rationale: a source list can unmount during a drag. Examples are a Hero overlay that closes, a
destination refresh, and a Workspace that a new pick replaces. A capture on a removed node is lost,
and the root never unmounts. One site also removes the class of bug where a level armed a drag with
no driver (plan `2026-12-03-pr1091-review-fixes-and-wiring-hardening`, task 6). Before the capture,
the motion bubbles from the row to the root, so the root sees the crossing motion.

### D3. The payload is set by the source level

On a press, a source level arms the session with a `DragSource`:

- `list: GuiListId` is the source list.
- `rows: Vec<GuiRowKey>` holds the carried rows in list order. It is never empty and holds the
  pressed row.
- `kind: DragKind` is `Enqueue` (a Library or Workspace row) or `Reorder` (a Queue or Snapcast row).
- `preview: DragPreview` holds the pressed row's `art: Option<GuiRowThumbFrame>`, `title`,
  `subtitle`, and `more: usize` (`rows.len() - 1`).
- `grab: DragPoint` is the press point relative to the pressed row's top-left corner. It is built
  from the row box and the list box, with no DOM read.
- `on_drop: Callback<GuiListDrop>` is the level's own sender. It wraps the drop into the level's
  intent type: a `GuiListIntent` for the Library and the Queue, `GuiHeroAct::Body` for a Workspace,
  and the window-side `drag_move` for Snapcast.

The Queue and Snapcast levels fill `rows` from the marks in their frame (`GuiQueue.marks`, the
Snapcast marks) when the pressed row is marked, and with the pressed row alone otherwise. This is
what Snapcast does today. The window sends exactly the rows that it painted as carried, and the
core resolves each key and drops the keys it no longer holds.

A row can be a source when:

- the level is a source, the row's role takes a press, and the press is a plain primary press (no
  Ctrl, Shift, Alt, or Meta), and
- for `Enqueue`, the row's `hover_actions.actions` contains `GuiRowActionId::Enqueue`.

The Library panel passes the source flag to its main list only. The Search results list and the
Playlists tree do not get it.

### D4. Drop targets register with the session

A list that accepts drops calls `use_drop_target(DropTargetSpec)` in its view. The hook adds the
spec to the session's registry, keyed by `GuiListId`, and removes it when the list unmounts. The
spec holds:

- `kind: DropKind`: `Between` (the Queue) or `Onto` (Snapcast).
- `accepts: DropAccepts`: `EnqueueAndSelf` (the Queue takes `Enqueue` drags and its own `Reorder`
  drags) or `SelfOnly` (Snapcast).
- `viewport: Signal<ListBox>` and `scroll: Signal<ListScroll>`, as `reorder.rs` reads them today.
- `boxes: Signal<RowBoxes>` is the full row table from the level's heights. It covers every row,
  not only the mounted ones. Each `RowBox` gains `drop_key: Option<GuiRowKey>`. For `Between` it
  is the row's own key. For `Onto` it is the key of the group the row belongs to, and `None` for a
  row that takes no drop (a stream, a heading).
- `noop: Option<Callback<(Vec<GuiRowKey>, GuiRowAnchor), bool>>` is the level's own no-op rule for
  an `Onto` target (Snapcast: `drag_move(..).is_none()`). A `Between` target uses the session's
  own rule (D6).

The session resolves the hover with pure functions over these facts (D5, D6). The registry holds
at most the targets that are mounted: the Queue list (Panel or folded) and the Snapcast list.

### D5. The resolver and its hysteresis

The pointer becomes a content y as it does today (`ListBox::content_y`). A point outside every
accepting target's `viewport` box resolves to no target, so the line goes away and a release
cancels. This holds also outside the window, where Blitz reports coordinates beyond the window
under capture.

- `Between`: the positions are the row edges `b0..bn` in content y. An empty list has one position,
  `End`. The candidate is the edge nearest the pointer. The current position stays until the
  candidate is nearer by more than `DROP_HYSTERESIS_PX = 6.0`. A point below the last row resolves
  to `bn`. The position becomes `GuiRowAnchor::Before(key of row i)` for `bi` with `i < n`,
  `After(last key)` for `bn`, and `End` for an empty list.
- `Onto`: the row under the pointer gives its `drop_key`. Rows are discrete, so no hysteresis
  applies. `None` means no target.

These are pure functions in `list_drag/resolve.rs`, with unit tests.

### D6. The no-op rule of a reorder

For a `Reorder` drag over its own `Between` target, the session finds the carried rows' indices in
the target's row table. If they form one contiguous run `[s, e]`, every position `b_s..=b_(e+1)`
changes nothing. The session shows no line there, and a release there sends nothing. A
non-contiguous set has no no-op position, because every drop gathers it. For `Onto`, the level's
`noop` callback decides. The core also drops a move that leaves the order unchanged (D12), so the
window rule is only for paint.

### D7. What the targets paint

The paint is not in the specs. These are the design choices:

- **The insertion line.** It is one absolutely positioned element in the target's scroll content at
  the position's content y. It scrolls with the rows and does not depend on which rows are mounted.
  It keeps today's token `--list-row-insertion` and its size constants from `reorder.rs`.
- **An empty Queue.** The scroller box shows a drop ring through a new token, `--list-drop-target`.
- **A Snapcast group.** Every row whose `drop_key` is the hovered key carries `data-drop-target`,
  which takes a fill from a new token, `--list-row-drop-target`.
- **The carried rows of a reorder.** They carry `RowState.carried`, which mutes the row's text and
  art through a new token, `--list-row-carried`. The tokens are colours, not opacity, as the rest
  of the window uses.
- **The ghost.** The rotated ghost row in the anchor row (`reorder_art`, `GHOST_*`) is deleted.
- **The cursor.** During a started drag, the root's inline style sets `cursor`: `grabbing` over a
  `Reorder` target, `copy` over the Queue for an `Enqueue` drag, and `no-drop` with no target. The
  capture target's cursor applies wherever the pointer is.

### D8. The preview layer

A new component, `DragPreviewLayer` (`list_drag/preview.rs`), mounts in `window/app/render.rs` after
`ToastStack`, so it paints above the panels, the modals, and the toasts. It is absolutely
positioned with `pointer-events: none` and a `z-index` above the toast stack's 40. It shows nothing
while no drag has started. The card is at most 240 px wide. It has a 32 px art square (the
`GuiArtRef` source, or the `Missing` or `NoSource` media-kind icon), a one-line title and a
one-line subtitle through `Truncate`, and a `+N` badge when `more > 0`. Its top-left corner is at
the pointer minus `grab`, with `grab.x` clamped to `[8, 232]` and `grab.y` clamped to the card
height. So the card stays under the pointer when the user grabs a wide Library row far from its
left edge. The new classes need `make gui-css`.

### D9. Autoscroll through the Clock seam

While a drag's pointer is inside an accepting target's box and within the edge band of its top or
bottom edge, the session arms `clock.after(16 ms)`. The edge band is `min(48 px, 25 % of the box
height)`. On each fired tick it does these steps:

1. It computes `top ± step`. The step is `AUTOSCROLL_MAX_STEP_PX = 24.0 × d²`, where `d` is the
   depth into the band, from 0 to 1. It clamps the value to `[0, max_top]`, where `max_top` is
   `max(0, content_height − viewport_height)`: `content_height` comes from the target's `boxes`, and
   `viewport_height` from its `viewport`. Then it writes the value with `set_scroll_top`. The store
   does not clamp: `set_scroll_top` writes the value as given, and every caller clamps first, as the
   scrollbar does.
2. It resolves the hover again at the last pointer.
3. It arms the next tick if the pointer is still in the band and the clamped value is not equal to
   the old `top`. At either end the value does not change, so the ticks stop.

A drop, a cancel, the pointer leaving the band, or the target unmounting cancels the pending timer.
The tests drive it with `RecordingClock` and sleep for no time.

### D10. The neutral acts

These changes go in `crates/mbv-gui/src/bridge/intent.rs`:

- `GuiRowAnchor` gains `Onto(GuiRowKey)` and `End`.
- `GuiListAct::Reorder(Vec<GuiRowKey>, GuiRowAnchor)` carries the carried rows in list order.
- A new act, `GuiListAct::Drop(GuiRowKey, GuiListDrop)`, with
  `GuiListDrop { target: GuiListId, anchor: GuiRowAnchor }`. It is a drop of this list's row onto
  another list. A Library row sends it in a `GuiListIntent` that names the Library list. A Workspace
  row sends it in `GuiHeroAct::Body`.

Every core resolver gets an exhaustive arm. The Queue, Playlists, and Search resolvers resolve
`Drop` to nothing, because they are not sources of a cross-list drop. The Library and Hero resolvers
resolve it by D11. The Snapcast view's window-side `Reorder` arm reads `Onto`.

### D11. A drop resolves through the row's Enqueue

`core_thread/intents.rs` resolves `Drop(key, GuiListDrop { target, anchor })` in three steps:

1. If `target` is not `queue_list_id()`, nothing happens.
2. The anchor becomes a `QueueInsertAt` through `queue_row_slot`: `Before(k)` becomes
   `Before(slot)`, `After(k)` becomes `After(slot)`, and `End` becomes `Tail`.
3. It resolves `GuiListAct::RowAction(key, GuiRowActionId::Enqueue)` (or the Hero body's same act)
   through the existing resolver, and re-anchors the result with
   `GuiLibraryCommand::queued_at(self, at) -> Option<Self>`. That function returns `Some` only for
   the commands that enqueue. Any other result resolves to nothing.

So each destination's Enqueue rule stays in one place, and a drop can never do what the row's
Enqueue control would not do. `queued_at` lives in a new submodule,
`gui_core/gui_library/queued_at.rs`, because `gui_library.rs` has 782 lines.

### D12. `QueueInsertAt` and the enqueue tails

`crates/mbv-ui-msg/src/queue.rs` gains `QueueInsertAt { Tail, Before(QueueSlotId),
After(QueueSlotId) }`. The commands that enqueue carry it:

- `GuiRowVerb::Queue(QueueInsertAt)`, which serves `HomeRow` and `Row`.
- `AddToQueue { item_id, at }`.
- `AddArtistToQueue { album_ids, at }`.
- `EnqueueMusic { dest, target, at }`, the Music destination's row and Hero Enqueue.

The Enqueue control and the menus pass `Tail`. Before the command enqueues anything, the GUI's
command apply calls `App::queue_insert_before(at) -> Result<Option<u64>, StaleInsert>` once. That
function resolves the anchor against the full order of the queue that the edit targets
(`queue_edit_target()`, so a peer, a resting Named queue, and a filtered Queue all work):

- `Tail` becomes `None`.
- `Before(s)` becomes `Some(s)`.
- `After(s)` becomes the slot after `s`, or `None` when `s` is last.
- A slot that the view no longer holds becomes `Err`. The Client reports "The queue changed;
  nothing was added" (Warning) and sends nothing.

Then it passes the resolved `before: Option<u64>` down the existing tails: `add_library_item`,
`enqueue_lib_item(s)`, `enqueue_home_item`, `enqueue_favourite_artist`, the shared context-action
enqueue, `submit_queue_item`'s enqueue arm, the Feeds and Audiobookshelf enqueue paths,
`enqueue_playlist_items`, `App::enqueue_music`, and `do_enqueue_folder`. Each tail ends in
`append_on_owner(items, before)`. `App::enqueue_music` takes the anchor itself and hands it to both
of its arms: the Emby one through `enqueue_emby_music` and `enqueue_emby_albums` into
`enqueue_lib_items`, and the Subsonic one, whose own `append_on_owner(items, None)` becomes
`append_on_owner(items, before)`. Its two callers, `enqueue_music_row` and `enqueue_artist`, pass
the anchor their command carries. `AddArtistToQueue` and `EnqueueMusic` both reach it, so a Music
album row, a Music track row, the artist page, and the Hero's Enqueue keep one resolution and one
anchor. `AddArtistToQueue` hands every album's tracks to one `enqueue_lib_items` append through
`enqueue_emby_albums`, so the anchor names one insertion point and the album order stays. The
Owner's admission and rejection paths do not change. A refused item reports as the row's Enqueue
reports it.

### D13. A Queue reorder becomes a slot-run move

`resolve_queue` turns `Reorder(keys, anchor)` into the new
`QueueRequest::MoveSlots { link, slot_ids, at: QueueInsertAt }`. `Onto` and `End` resolve to
nothing on the Queue. `MoveToIndex` stays for the TUI's drag. The GUI no longer calls the Queue
Surface state's `begin_row_drag`. The App's handler, `move_queue_slots` in a new module
`dispatch/queue/move_slots.rs` (`dispatch/queue.rs` has 520 lines), runs these steps:

1. It keeps the slots that the shown view holds, in queue order. If none remain, it does nothing.
2. It resolves the anchor so that it is never a moved slot. `Before(s)` becomes the first slot at
   or after `s` that is not moved. `After(s)` becomes the first slot after `s` that is not moved.
   `Tail` becomes `None`.
3. It computes the new order with `mbv_queue::apply_slot_runs`. If the order does not change, it
   sends nothing.
4. If the Owner advertises `queue-move-slots`, it sends `QueueOp::MoveSlots { runs: vec![run] }`
   and pushes `UndoEntry::MoveRuns { target, runs: mbv_queue::inverse_slot_runs(&old_order,
   &moved) }`.
5. If the Owner does not advertise it and one slot moves, it uses today's path: `MoveSlot` with the
   index after the removal, and `UndoEntry::Move`.
6. If the Owner does not advertise it and more than one slot moves, it sends nothing and flashes
   "This player cannot move several rows at once" (Warning). This is the user's decision (B).

The undo of `MoveRuns` sends one `MoveSlots` with the stored runs. An Owner rejects a stale undo
whole, as `unified-playback-queue` states.

### D14. The slot-run rule in `mbv-queue`

There are two pure functions in a new module, `crates/mbv-queue/src/slot_runs.rs`. Both are tested
in `mbv-queue`'s `tests/` binary.

- `apply_slot_runs(order: &[QueueSlotId], runs: &[SlotRun]) -> Result<Vec<QueueSlotId>,
  SlotRunError>`, with `SlotRun { slots: Vec<QueueSlotId>, before: Option<QueueSlotId> }`. It first
  checks three conditions: every named slot and every anchor is present, no slot is in two runs,
  and no anchor is a moved slot. Then it removes every moved slot, and inserts each run, in list
  order, before its anchor or at the tail. `SlotRunError` is a domain error type (`Missing`,
  `Duplicate`, `AnchorMoved`) with no `thiserror`.
- `inverse_slot_runs(old_order, moved) -> Vec<SlotRun>`. It returns one run per maximal run of
  moved slots in the old order. Each run is anchored on the slot that followed it then, or on the
  tail. Applying it to the moved order gives the old order back. Each anchor is a slot that did not
  move, so the order in which the runs apply does not matter.

The Client uses both for its no-op check and its undo. The Owner uses `apply_slot_runs`.

### D15. The ctrl command and the Owner

These steps follow the recipe in `docs/recipes.md` "Add a ctrl protocol variant":

- **The command.** It is additive, with a capability and no version bump:

  ```rust
  #[serde(rename = "UnifiedQueueMoveSlots")]
  UnifiedQueueMoveSlots {
      runs: Vec<UnifiedQueueSlotRun>, // { slot_ids: Vec<u64>, before: Option<u64> }
      #[serde(default)] op: Option<QueueOpId>,
      #[serde(default)] queue: Option<NamedQueueId>,
  }
  ```

- **The capability.** `CTRL_CAP_QUEUE_MOVE_SLOTS = "queue-move-slots"` and
  `CtrlHello::supports_queue_move_slots`. The per-user Owner and `mbvd` advertise it through
  `DaemonHelloCaps`. `RemotePlayer::supports_queue_move_slots` and
  `App::supports_queue_move_slots` follow `supports_queue_shuffle`.
- **The Owner.** `handle_queue_move_slots` goes in `control/queue_edit.rs`. A resting Named queue
  goes through `named_queue::move_slots`. For the current queue, the handler runs
  `apply_slot_runs`. An `Err` gives `reject_command("slot not found; move skipped")`. An unchanged
  order returns. Otherwise it runs `queue.reorder_slots(&order)`, one `broadcast_queue_state`, and
  one `PlayerCommand::QueueReorder(order)`. That is shuffle's one-command path, so the run never
  sees a half-applied order. The active occurrence keeps playing, because `QueueReorder` keeps the
  run's `current_idx` on the same slot.
- **The client.** `QueueOp::MoveSlots` goes in `mbv-remote-player/src/queue_op.rs` and maps to the
  command.

### D16. The Snapcast port

The Snapcast view drops `use_list_drag` and calls `use_drop_target` with `kind: Onto`,
`accepts: SelfOnly`. Each `RowBox` gets a `drop_key`: the group key for a group row and for its
Snapclient rows, and `None` for the other rows. The `noop` callback is `drag_move(..).is_none()`.
The view's `Reorder` arm keeps calling `drag_move` with `GuiRowAnchor::Onto(group_key)`, and
`drop_group` reads `Onto`. Its rows arm the session as a `Reorder` source with its marks. A release
over no group now cancels, where today it moves to the last anchor shown. The spec's move rule does
not change.

### D17. Test ownership

The tests are by contract, at the layer that owns each contract (invariant 14):

- **`mbv-queue` (`tests/`).** `apply_slot_runs`, a `#[case]` table of the outcomes: a single run,
  a tail run, several runs, a missing slot, a duplicate, an anchor that moved. Also
  `inverse_slot_runs` round-trips the spec's group-move scenario.
- **`mbv-ctrl`.** The pinned wire tag and a round trip in `wire.rs`/`queue.rs`, the capability in
  `handshake.rs`, and the blessed `protocol/ctrl/v10/` fixture.
- **`mbv-daemon`.** One snapshot for a two-slot move, a stale slot is rejected with no change, and a
  resting queue changes while `Default` does not.
- **`mbv-client-core`.** On a capable Owner, the client sends one `MoveSlots` and undo sends the
  inverse. On an incapable Owner, a multi-slot move sends nothing and flashes, and a single-slot
  move sends `MoveSlot`. `queue_insert_before` resolves `After(last)` to the tail and reports a
  stale anchor.
- **`mbv-gui` core thread (`core_thread/intents/tests.rs`).** A Library `Drop` on the Queue resolves
  to the row's Enqueue command at `Before(slot)`. A `Drop` on another list resolves to nothing. A
  Queue `Reorder` of two keys becomes one `MoveSlots`.
- **`mbv-gui` window.** The `resolve.rs` pure functions: hysteresis, the end and empty cases,
  no-op, `Onto`. The session machine: a release with no target sends nothing (this replaces
  `a_row_drag_that_ends_outside_the_window_drops_at_the_last_insertion_point`, whose contract this
  change reverses). Autoscroll steps under `RecordingClock`. One painted-structure test for the
  preview layer: the card and its `+N`.
- **Kept.** The `gesture/tests.rs` threshold, release, and cancel tests and
  `a_click_on_the_row_play_control_reaches_it`.
- **Deleted.** `reorder/tests.rs`'s middle-split anchor tests, with the code they test.

No test sleeps, opens a window, or reaches an Owner.

### D18. Docs

- `docs/architecture/gui-client.md`: the drag passage (around line 1092) is rewritten for the
  session, the root capture, the targets, and the preview.
- `CONTEXT.md`: new `###` terms *List drag*, *Drop target*, *Insertion position*, and *Slot-run
  move*. The *Queue list* term stops naming `reorder`.
- `crates/mbv-gui/AGENTS.md`: the "Queue's ... drag gesture stay window-side" line names the list
  drag session.

## Risks / Trade-offs

- [The root capture changes who sees `pointermove` during a drag: no row hover updates while a drag
  runs.] → This is intended. Native lists freeze hover during a drag.
- [Blitz pointer-capture retargeting is pre-release behaviour.] → The Queue drag relies on the same
  mechanism today. Only the capture element moves to the root.
- [A drop between two Owner snapshots names a slot that has just gone.] → `queue_insert_before`
  reports it locally, and the Owner rejects a stale anchor. Nothing lands in a wrong place.
- [A large Enqueue (an artist with many albums) blocks the core thread on its sync fetch, as Enqueue
  does today.] → No regression. The line goes away on release, so the window stays responsive.
- [In the non-Wide Hero overlay, a release over the dimmed Library remainder could close the
  overlay.] → Under root capture the click lands on the root, not on the backdrop, and
  `took_release` holds it back.
- [The 16 ms autoscroll tick repaints the Queue while it scrolls.] → The repaint runs only while
  the pointer rests in the edge band. It is the same cost as a wheel scroll.

## Migration Plan

There is no persisted state and no protocol version bump. A packaged `mbvd` older than this change
still takes every one-row drag through `MoveSlot`, and refuses a group drag with the toast (D13
step 6). Rollback is a revert.
