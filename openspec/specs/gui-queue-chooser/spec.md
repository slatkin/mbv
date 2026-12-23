# gui-queue-chooser Specification

## Purpose
The GUI Client's Queue chooser picks which queue the Queue panel shows: one of the local Owner's
Named queues or the queue of a connected peer Player owner. This capability defines the chooser,
its controls, and what follows the shown queue.

## Related

- [ADR 0014: Multi-Connection Ctrl Model](../../../docs/adr/0014-multi-connection-model.md)
- [ADR 0041: The GUI Shows One Entry per Queue](../../../docs/adr/0041-gui-shows-one-entry-per-queue.md)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Queue slot](../../../CONTEXT.md#queue-slot)
- [Named queue](../../../CONTEXT.md#named-queue)
- [Current queue](../../../CONTEXT.md#current-queue)
- [Start slot](../../../CONTEXT.md#start-slot)
- [Queue chooser](../../../CONTEXT.md#queue-chooser)
- [Multi-selection](../../../CONTEXT.md#multi-selection)
- [Mark](../../../CONTEXT.md#mark)
- [Playback target](../../../CONTEXT.md#playback-target)
- [Direct remote control](../../../CONTEXT.md#direct-remote-control)
- [daemon-disconnect-handling](../daemon-disconnect-handling/spec.md)
- [gui-client](../gui-client/spec.md)
- [named-queues](../named-queues/spec.md)
- [window-video-route](../window-video-route/spec.md)

## Requirements

### Requirement: The queue header holds the chooser and its controls

The GUI queue header SHALL show, in this order from its leading edge: the playback target control, the Queue chooser, and the control that makes a new queue. The header's trailing edge SHALL hold the Queue filter control. The Queue chooser SHALL be a dropdown list, not a row of tabs. The chooser SHALL show at all times, also while the list holds exactly one entry. While unpinned, the chooser SHALL show the name of the shown entry and the shown entry's slot count, and SHALL NOT show a label of its own in place of the name. While pinned, both the playback target control and the Queue chooser SHALL paint icons and chevrons only (hiding text and slot count), with short tooltips, sharing the same dropdown trigger style as the Queue footer's Speaker control. When the Owner's first queue list arrives and no entry is shown, the current queue SHALL become the shown entry. The header SHALL show nothing else.

#### Scenario: One queue and no peer

- **GIVEN** the local Owner holds only `Default` with 26 slots, the GUI Client is unpinned and connected to no peer
- **WHEN** the queue header paints
- **THEN** it shows the playback target control, the chooser with `Default` and the count 26, the new-queue control, and at the trailing edge the Queue filter control
- **AND** a press on the chooser opens the dropdown with the one entry

#### Scenario: Several entries

- **GIVEN** the local Owner holds `Default` and `Kids`, the GUI Client is unpinned, and `Kids` is shown
- **WHEN** the queue header paints
- **THEN** it shows the chooser with `Kids` and its slot count, the new-queue control, and at the trailing edge the Queue filter control

#### Scenario: Pinned header dropdowns are icons only

- **GIVEN** the GUI window is pinned
- **WHEN** the queue header paints
- **THEN** both the playback target control and the Queue chooser paint their icon and chevron only, with no text label or slot count chip

#### Scenario: The filter narrows the rows

- **GIVEN** the Queue filter narrows the shown queue and the window is unpinned
- **WHEN** the queue header paints
- **THEN** the chooser's count still counts every slot of the shown queue

### Requirement: The chooser lists local queues and connected peers

The Queue chooser SHALL list every Named queue of the local Owner in queue order, then one entry for each peer Player owner the GUI Client is connected to, named by the peer's device name. Each entry SHALL show its queue's slot count. The list SHALL mark the shown entry and the current queue, and SHALL mark a peer entry as a peer. While the local Owner plays the current queue, its entry SHALL carry a playing mark in place of the current mark; a stopped or paused current queue keeps the current mark. Choosing an entry SHALL show it and SHALL NOT start, stop, or move playback. A press on an entry row SHALL close the chooser, and a press on the row's own controls SHALL act inside it and SHALL NOT close it.

#### Scenario: Choose a resting queue

- **GIVEN** `Default` plays
- **WHEN** the user chooses `Kids` in the chooser
- **THEN** the Queue panel shows `Kids` and `Default` keeps playing

#### Scenario: The current queue is marked while it plays

- **GIVEN** `Default` is the current queue and plays, and `Kids` is shown
- **WHEN** the user opens the chooser
- **THEN** `Default` carries the playing mark, `Kids` carries the shown mark, and no entry carries both the playing mark and the current mark

#### Scenario: Each entry shows its slot count

- **GIVEN** `Default` holds 26 slots and plays, `Kids` holds 4 slots and rests, and the GUI Client is connected to a peer whose queue holds 9 slots
- **WHEN** the user opens the chooser
- **THEN** `Default` shows 26, `Kids` shows 4, and the peer entry shows 9

#### Scenario: The current queue's count follows edits

- **GIVEN** `Default` is the current queue with 26 slots
- **WHEN** the user removes one slot from `Default` and opens the chooser
- **THEN** `Default` shows 25

### Requirement: A row carries its own close and rename

Each local entry of the Queue chooser SHALL paint its own rename control and its own close control at its trailing end, in the glyphs and the tooltips the Queue header's bar held before. A peer entry SHALL paint neither, because it owns no Named queue. A press on a row's control SHALL act on that row's queue and SHALL NOT show that queue or any other; the press SHALL stop at the control, so the row's own show SHALL NOT run beside it.

The rename control SHALL open the queue's name for edit in the chooser's inline draft, with the queue's current name and the whole text selected, and the chooser SHALL stay open. The close control SHALL close the queue by name through the close path the `Ctrl+W` chord reaches, with the same confirmation and the same refusals. The close control SHALL be disabled on the only local queue, and SHALL act on every local queue while the local Owner holds two or more.

#### Scenario: Rename a resting queue from its row

- **GIVEN** `Default` is shown and `Kids` rests
- **WHEN** the user presses the rename control on the `Kids` row
- **THEN** the chooser stays open with the name `Kids` in its inline draft, the whole text selected, and `Default` still shown
- **AND** Enter sends one rename of `Kids` to the typed name

#### Scenario: Close a resting queue from its row

- **GIVEN** `Default` is shown and plays, and `Kids` rests
- **WHEN** the user presses the close control on the `Kids` row
- **THEN** one close of `Kids` reaches the Owner with no prompt, `Kids` leaves the chooser, and `Default` stays shown and playing

#### Scenario: The only local queue's close does not act

- **GIVEN** the local Owner holds only `Default` and the chooser lists a connected peer
- **WHEN** the chooser paints
- **THEN** every local row's close control is disabled, and the peer row paints no control

#### Scenario: The peer row carries no controls

- **GIVEN** the chooser lists the connected peer
- **WHEN** the chooser paints
- **THEN** the peer row paints its brand mark and its slot count, and no rename or close control

### Requirement: A connect adds a peer entry

A connect to a peer Player owner from the playback-target chooser SHALL add that peer's entry to the Queue chooser and SHALL show it. A disconnect SHALL remove the entry and SHALL show the current local queue when the peer entry was shown. A lost connection SHALL remove the entry in the same way.

#### Scenario: Connect to mbvd

- **WHEN** the user picks a direct peer in the playback-target chooser
- **THEN** the Queue chooser lists the peer and the Queue panel shows the peer queue

#### Scenario: The connection is lost

- **GIVEN** the peer entry is shown
- **WHEN** the connection to the peer is lost
- **THEN** the peer entry leaves the chooser and the Queue panel shows the current local queue

### Requirement: The player panel follows the shown entry's owner

While a local Named queue is shown, the player panel (artwork, title, scrubber, transport, and track chips) SHALL show and control the local Owner's playback. While a peer entry is shown, it SHALL show and control that peer's playback. The transport SHALL control the current queue of the owner it shows, whichever of that owner's queues is shown.

#### Scenario: A resting queue is shown while another plays

- **GIVEN** `Default` plays and the GUI Client shows `Kids`
- **WHEN** the user presses pause
- **THEN** the playback of `Default` pauses

#### Scenario: A peer entry is shown

- **GIVEN** the GUI Client is connected to a peer that plays
- **WHEN** the user shows the peer entry
- **THEN** the player panel shows the peer's item and position, and its transport controls the peer

### Requirement: Play with nothing playing starts the shown queue

While the local Owner plays nothing and a local Named queue is shown, Play SHALL ask the Owner to play the shown queue. Showing a queue SHALL NOT start playback. Activating a row SHALL ask the Owner to play that slot of the shown queue.

#### Scenario: Play a stopped queue

- **GIVEN** nothing plays and the GUI Client shows `Kids`, whose start slot is its third slot
- **WHEN** the user presses Play
- **THEN** `Kids` becomes current and its third slot plays

### Requirement: Edits and enqueue reach the shown queue

Every queue edit, enqueue, play-next, and whole-queue replacement from the GUI Client SHALL reach the shown entry: the shown local Named queue, or the shown peer's queue. A replacement of a resting local queue SHALL make it current and play it, as a replacement does today. A replacement of a populated queue SHALL run without a confirmation prompt (user decision 2026-11-27: no confirmation stands before a queue replacement), and it SHALL still apply to the shown queue. An undo SHALL send its inverse edit to the queue that the undone edit reached, whichever entry is shown.

#### Scenario: Enqueue to a resting queue

- **GIVEN** `Default` plays and the GUI Client shows `Kids`
- **WHEN** the user adds an album from the Library panel
- **THEN** the album's tracks are appended to `Kids` and `Default` keeps playing

#### Scenario: Undo reaches the queue it edited

- **GIVEN** the user removed a row from `Kids` and then showed `Default`
- **WHEN** the user undoes the removal
- **THEN** the row returns to `Kids` and `Default` does not change

### Requirement: The new-queue control makes and shows a queue

The new-queue control SHALL ask the local Owner for a new Named queue, SHALL show it when the Owner reports it, and SHALL open its name for edit. Confirming the edit SHALL rename the queue; cancelling it SHALL keep the given name. The user SHALL also be able to rename any local Named queue from the Queue chooser. A peer entry SHALL NOT be renamed.

#### Scenario: Make a queue

- **WHEN** the user presses the new-queue control
- **THEN** the Queue panel shows a new empty queue and its name is open for edit

### Requirement: The close chord closes the shown entry

The `Ctrl+W` chord SHALL close the shown entry. It SHALL ask for confirmation only on the current queue while it plays, naming the queue and saying that playback stops. Every other local queue SHALL close with no confirmation, and a peer entry SHALL disconnect. A row's close control SHALL reach the same close of its own queue, and SHALL do nothing on the only local queue. After a close the Queue panel SHALL show the current local queue.

#### Scenario: Close the playing queue

- **GIVEN** `Kids` is current and plays
- **WHEN** the user presses the close control of the `Kids` row and confirms
- **THEN** playback stops, `Kids` is gone, and the Queue panel shows the new current queue

#### Scenario: Close the stopped current queue

- **GIVEN** `Kids` is current and stopped, and `Default` rests
- **WHEN** the user presses `Ctrl+W`
- **THEN** `Kids` is gone with no confirmation and `Default` becomes current without playing

#### Scenario: Cancel the close

- **GIVEN** `Kids` is current and plays
- **WHEN** the user presses `Ctrl+W` and cancels
- **THEN** nothing changes

#### Scenario: Close a peer entry

- **WHEN** the user presses `Ctrl+W` on a shown peer entry
- **THEN** the GUI Client disconnects from the peer and the peer keeps playing

### Requirement: The Queue filter covers only the shown queue

The Queue filter SHALL match the rows of the shown entry only, with the fuzzy word match that the Library uses. Showing another entry SHALL close and clear the Queue filter.

#### Scenario: Filter then switch

- **GIVEN** the Queue filter narrows `Kids` to two rows
- **WHEN** the user shows `Default`
- **THEN** the Queue filter is closed and empty, and `Default` shows every row

### Requirement: Showing an entry resets the Queue active row and marks

Showing another entry SHALL clear the marks and SHALL make the shown queue's start slot the Queue's active row, or its first row when it has no start slot.

#### Scenario: Switch with marks

- **GIVEN** three rows of `Kids` are marked
- **WHEN** the user shows `Default`
- **THEN** no row is marked and the start slot of `Default` is the active row

### Requirement: The chooser and its controls are reachable from the keyboard

While the pointer target is the Queue list box, the GUI-only key context SHALL bind `t` to open and close the Queue chooser, `Ctrl+T` to the new-queue control, and `Ctrl+W` to the close of the shown entry.

#### Scenario: Open the chooser by key

- **WHEN** the pointer rests over the Queue list box and the user presses `t`
- **THEN** the Queue chooser opens with its cursor on the shown entry

### Requirement: The open chooser takes its keys

While the Queue chooser is open, the arrow keys SHALL move its cursor, Enter SHALL show the entry under the cursor and close the chooser, `r` SHALL open the name of the local queue under the cursor for edit, and Esc SHALL close the chooser. While a name is open for edit, Enter SHALL confirm it and Esc SHALL cancel it.

#### Scenario: Rename by key

- **GIVEN** the chooser is open with its cursor on `Kids`
- **WHEN** the user presses `r`, types a new name, and presses Enter
- **THEN** the Owner renames `Kids` to the typed name
