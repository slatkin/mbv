# gui-drag-and-drop Specification

## Purpose
The GUI Client's list drag and drop: a drag from the Library or a Workspace into the Queue, the
Queue's own reorder, and the Snapcast screen's Snapclient move, with one preview, one drop-target
rule, and one cancel rule for all of them.

## Related

- [ADR 0036: The GUI Library Panel Owns Its Interaction State](../../../docs/adr/0036-gui-library-panel-owns-its-interaction-state.md)
- [ADR 0039: The GUI Client Renders With Dioxus Native on Blitz](../../../docs/adr/0039-gui-client-renders-with-dioxus-native-on-blitz.md)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Library panel](../../../CONTEXT.md#library-panel)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Queue list](../../../CONTEXT.md#queue-list)
- [Workspace](../../../CONTEXT.md#workspace)
- [Workspace list](../../../CONTEXT.md#workspace-list)
- [List drag](../../../CONTEXT.md#list-drag)
- [Drop target](../../../CONTEXT.md#drop-target)
- [Insertion position](../../../CONTEXT.md#insertion-position)
- [Queue slot](../../../CONTEXT.md#queue-slot)
- [Slot-run move](../../../CONTEXT.md#slot-run-move)
- [Mark](../../../CONTEXT.md#mark)
- [Named queue](../../../CONTEXT.md#named-queue)
- [Snapclient](../../../CONTEXT.md#snapclient)
- [gui-client](../gui-client/spec.md)
- [gui-snapcast-screen](../gui-snapcast-screen/spec.md)
- [unified-playback-queue](../unified-playback-queue/spec.md)

## Requirements

### Requirement: A Library or Workspace row that offers Enqueue can be dragged

A Library list row, flat or tree, and a Workspace row SHALL start a drag when the user presses it with the primary button and no modifier and moves the pointer past the drag threshold, if the row offers Enqueue. A row that offers no Enqueue SHALL start no drag. A press with no motion past the threshold SHALL stay a press. A press that starts a drag SHALL NOT also press, select, or activate the row.

#### Scenario: An album row is dragged

- **GIVEN** the Music list shows an album row
- **WHEN** the user presses the row and moves the pointer past the threshold
- **THEN** a drag of that album starts
- **AND** the Hero keeps the item it showed before the press

#### Scenario: A Workspace track row is dragged

- **GIVEN** the album Hero shows its tracklist
- **WHEN** the user presses a track row and moves the pointer past the threshold
- **THEN** a drag of that track starts

#### Scenario: A row with no Enqueue does not drag

- **GIVEN** the Shows Upcoming section shows a row that offers no Enqueue
- **WHEN** the user presses the row and moves the pointer
- **THEN** no drag starts

#### Scenario: A modified press does not drag

- **WHEN** the user presses a Library row with Ctrl or Shift held and moves the pointer
- **THEN** no drag starts

#### Scenario: A click stays a click

- **WHEN** the user presses an album row and releases it without moving the pointer past the threshold
- **THEN** the press acts as a press on the row, and no drag starts

### Requirement: A drag preview follows the pointer

While a drag runs, a preview of the dragged row SHALL follow the pointer over the whole window, above every panel, and keep the offset from the pointer at which the user grabbed the row. The preview SHALL show the row's artwork, its title, and its kind or subtitle from the row's own data, with no fetch. A drag that carries more than one row SHALL show how many more rows it carries. The preview SHALL take no pointer input.

#### Scenario: The preview crosses the panels

- **WHEN** the user drags a Library row from the Library panel over the Queue column
- **THEN** the preview stays under the pointer at the grab offset the whole way

#### Scenario: A marked drag shows its count

- **GIVEN** three Queue rows are marked
- **WHEN** the user drags one of the marked rows
- **THEN** the preview shows the pressed row and that the drag carries two more rows

### Requirement: The Queue list is the drop target of a row drag

The shown Queue's list SHALL be the drop target of a Library, Workspace, or Queue row drag. While the pointer is over the Queue's list, the Queue SHALL show the one insertion position a release would use, between two rows or at either end. While the pointer is anywhere else, the Queue SHALL show no insertion position. A Queue that shows no list SHALL be no drop target.

#### Scenario: The position shows over the Queue

- **WHEN** the user drags an album row over the Queue between its third and fourth rows
- **THEN** the Queue shows the insertion position between the third and fourth rows

#### Scenario: The position goes away outside the Queue

- **GIVEN** the Queue shows an insertion position during a drag
- **WHEN** the pointer moves over the Library panel
- **THEN** the Queue shows no insertion position

#### Scenario: Below the last row

- **WHEN** the user drags a row over the Queue's list below its last row
- **THEN** the Queue shows the insertion position after the last row

### Requirement: The insertion position does not flicker

The insertion position SHALL change only when the pointer has moved clearly past the boundary between two positions, so that a pointer that rests on or near a boundary keeps one steady position.

#### Scenario: A pointer on a boundary

- **GIVEN** the Queue shows the insertion position between its third and fourth rows
- **WHEN** the pointer moves a little back and forth across the middle of the fourth row
- **THEN** the insertion position does not change until the pointer is clearly past that middle

### Requirement: The Queue scrolls while a drag rests near its edge

While a drag's pointer is over the Queue's list near its top or bottom edge, the list SHALL scroll toward that edge, faster the closer the pointer is to the edge, until the list reaches its end or the pointer leaves the edge band. The insertion position SHALL follow the content under the pointer while the list scrolls.

#### Scenario: A drag to a far position

- **GIVEN** the Queue holds more rows than it shows
- **WHEN** the user drags a row to the bottom edge of the Queue's list and holds it there
- **THEN** the list scrolls down, and the insertion position moves with the rows under the pointer

#### Scenario: The scroll stops at the end

- **WHEN** the list has scrolled to its last row during a drag
- **THEN** the list scrolls no further

### Requirement: A drop from the Library or a Workspace inserts at the position

A release over the Queue's list that ends a Library or Workspace row drag SHALL insert the row's items into the shown queue at the insertion position, in the order the row's Enqueue would append them. The row's items SHALL be the ones its Enqueue resolves to. A position directly after the active row SHALL be valid. An empty queue's whole list SHALL be the target, and a drop there SHALL add the items. Every other effect SHALL be the effect of the row's Enqueue.

#### Scenario: An album is dropped between rows

- **GIVEN** the shown queue holds five items
- **WHEN** the user drops a Music album row between the second and third rows
- **THEN** the album's tracks are in the shown queue directly after the second item, in album order

#### Scenario: A drop after the active row

- **GIVEN** the second slot of the shown queue plays
- **WHEN** the user drops a track row directly below the second row
- **THEN** the track is the third item, and playback does not change

#### Scenario: A drop into an empty queue

- **GIVEN** the shown queue is empty
- **WHEN** the user drags a series row over the Queue's list and releases it
- **THEN** the series' episodes are the shown queue's items, as the series' Enqueue adds them

#### Scenario: A drop on a resting Named queue

- **GIVEN** the GUI Client shows the resting Named queue `Kids` while `Default` plays
- **WHEN** the user drops an album row into the Queue
- **THEN** the album's tracks are inserted into `Kids`, and `Default` does not change

#### Scenario: The Player owner refuses the items

- **WHEN** the user drops a row whose items the Player owner of the shown queue does not admit
- **THEN** the Client reports the refusal as the row's Enqueue reports it, and the queue shows the owner's state

### Requirement: A filtered Queue anchors a drop on the shown rows

While the Queue filter narrows the shown rows, the insertion position SHALL be between two shown rows or at either end of them. A drop SHALL land directly before the shown row below the position, or directly after the last shown row when the position is at the end.

#### Scenario: A drop into a filtered queue

- **GIVEN** the Queue filter shows only the first and fifth items of the shown queue
- **WHEN** the user drops a track row between those two shown rows
- **THEN** the track lands directly before the fifth item

### Requirement: A Queue row drag moves its rows to the position

A Queue row drag SHALL start on a plain press of any Queue row and motion past the threshold. A release over the Queue's list SHALL move the dragged rows to the insertion position as one edit of the Player owner of the shown queue. A drag that starts on a marked row SHALL carry every marked row, in queue order, and a drag that starts on an unmarked row SHALL carry that row only. While the drag runs, the Queue SHALL show which rows the drag carries.

#### Scenario: One row is moved

- **GIVEN** the shown queue holds five items and no row is marked
- **WHEN** the user drags the fifth row and drops it between the first and second rows
- **THEN** the fifth item becomes the second item

#### Scenario: A marked set is moved

- **GIVEN** the second and fifth rows are marked
- **WHEN** the user drags the fifth row and drops it above the first row
- **THEN** the second and fifth items become the first and second items, in that order, and the others keep their order

#### Scenario: An unmarked row leaves the marks

- **GIVEN** the second and fifth rows are marked
- **WHEN** the user drags the third row to a new position
- **THEN** only the third item moves

#### Scenario: The moved rows show as carried

- **WHEN** the user drags a marked row
- **THEN** every marked row shows as carried by the drag until the drag ends

### Requirement: A position that changes nothing shows nothing

During a Queue row drag, a position at which a release would leave the queue order unchanged SHALL show no insertion position, and a release there SHALL change nothing and send no edit.

#### Scenario: Directly below itself

- **GIVEN** no row is marked
- **WHEN** the user drags the third row so that the position is directly above or directly below the third row
- **THEN** the Queue shows no insertion position, and a release sends no edit

#### Scenario: A gathering move is no no-op

- **GIVEN** the second and fifth rows are marked
- **WHEN** the user drags the fifth row so that the position is directly below the second row
- **THEN** the Queue shows the insertion position, and a release makes the fifth item the third item

### Requirement: A group move to an owner without group moves is refused

When the Player owner of the shown queue does not support moving several slots in one edit, a Queue row drag that carries one row SHALL still move it, and a drag that carries more than one row SHALL move nothing and SHALL report that the player cannot move several rows at once.

#### Scenario: An older peer

- **GIVEN** the GUI Client shows the queue of a peer that does not support group moves, and two rows are marked
- **WHEN** the user drags a marked row to a new position and releases it there
- **THEN** no row moves, and the Client reports that the player cannot move several rows at once

#### Scenario: One row on an older peer

- **GIVEN** the GUI Client shows the queue of a peer that does not support group moves, and no row is marked
- **WHEN** the user drags a row to a new position and releases it there
- **THEN** the row moves

### Requirement: A release away from the drop target cancels the drag

A release while no insertion position shows SHALL end the drag with no effect: over another panel, over the Queue's header or controls, or outside the window. A drag SHALL follow the pointer outside the window and back. Esc and a new press SHALL cancel a drag with no effect, and the Esc SHALL do nothing else.

#### Scenario: A release over the Library cancels

- **WHEN** the user drags an album row over the Queue and back over the Library panel and releases it there
- **THEN** nothing is added to any queue

#### Scenario: A release outside the window cancels

- **GIVEN** the user drags a Queue row and the Queue shows an insertion position
- **WHEN** the user moves the pointer outside the window and releases it there
- **THEN** the queue order does not change

#### Scenario: A drag returns to the window

- **WHEN** the user drags a row outside the window and back over the Queue's list without a release
- **THEN** the preview follows the pointer again and the Queue shows the insertion position

#### Scenario: Esc cancels

- **WHEN** the user presses Esc during a drag
- **THEN** the drag ends with no effect, and the key does nothing else

### Requirement: The Snapcast screen's Snapclient drag uses the same drag

A Snapclient row drag on the Snapcast screen SHALL show the same preview as a Queue row drag. While the pointer is over a group, a group row or a Snapclient row under it, the screen SHALL show that whole group as the drop target, unless the drop would change nothing. A release while no group shows as the target SHALL cancel the drag. Which Snapclients move and where SHALL stay as the Snapcast screen's own rules state.

#### Scenario: A drag over another group

- **GIVEN** a connected Snapclient sits in the group Kitchen
- **WHEN** the user drags its row over a Snapclient row of the group Living
- **THEN** the screen shows the group Living as the drop target, and a release moves the Snapclient into Living

#### Scenario: A drag over its own group

- **GIVEN** one connected Snapclient sits in the group Kitchen and no row is marked
- **WHEN** the user drags its row over the group Kitchen
- **THEN** no group shows as the drop target, and a release changes nothing

#### Scenario: A release outside the Snapcast list

- **WHEN** the user drags a Snapclient row and releases it over no group
- **THEN** no Snapclient moves
