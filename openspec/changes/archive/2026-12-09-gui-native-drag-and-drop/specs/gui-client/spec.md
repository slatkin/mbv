# Spec Delta

## MODIFIED Requirements

### Requirement: The queue shows a row menu and drag reorder

The queue header SHALL hold only what the requirement "The queue header holds the chooser and its controls" (`gui-queue-chooser`) names. Every row SHALL have the same fixed height and SHALL carry its queue ordinal, its title, and a right column. The right column SHALL show the item's duration in every row state, except while the row shows its hover Play control in its place. A row with progress (partly played, or now playing) SHALL show a progress ring after its title; the ring SHALL be the row's only progress mark and SHALL NOT add height to the row. The now-playing row's ring SHALL follow the playhead. Music is exempt from played state: a music row SHALL show neither the played mark nor the unplayed mark and SHALL keep the ordinary title look, whatever played facts the item carries. A music row has no resume progress, so only the now-playing music row SHALL show a ring, and that ring SHALL follow the playhead. A row SHALL show no time-left text and no start mark. A played row and an unplayed row SHALL each show its played or unplayed mark before the duration in the right column, as the requirement "Rows mark their played state" states; a partly played row is an unplayed row. The now-playing row SHALL keep its own look and SHALL show neither mark, and no row SHALL be struck through. Every queue edit SHALL be a request to the Player owner of the shown queue. The window content SHALL NOT change the canonical queue.

#### Scenario: Rows show their state

- **WHEN** the queue holds a watched row, the active row, and a row with partial progress
- **THEN** the watched row shows the played mark and the played look, and its title is not struck through
- **AND** the active row is filled and shows no played or unplayed mark
- **AND** the partial row shows the unplayed mark and keeps its progress ring
- **AND** every row has the same height, the partial row included
- **AND** each row carries its 1-based queue ordinal as the canvas paints it

#### Scenario: The right column is switched

- **WHEN** the queue holds a new row, a partly played row, a watched row, and the now-playing row
- **THEN** each row's right column shows that item's duration
- **AND** the header shows no right-column switch, and no row shows a time left or an end time
- **AND** no GUI key switches the right column

#### Scenario: The now-playing ring follows the playhead

- **WHEN** the now-playing item plays on
- **THEN** its row's ring advances with the playhead, and its right column keeps the item's duration

#### Scenario: A music row shows no played mark

- **WHEN** the queue holds a music item that is not playing, whether the item carries a played flag or not
- **THEN** its row shows no played mark, no unplayed mark, and no progress ring, and its right column keeps the item's duration

#### Scenario: A playing music row shows the progress ring

- **WHEN** the queue's now-playing item is music
- **THEN** its row shows a progress ring that follows the playhead, and its right column keeps the item's duration

#### Scenario: The queue header counts the queue

- **WHEN** the queue header paints
- **THEN** it shows no remaining count and no queue finish clock

#### Scenario: A stopped queue marks its start slot

- **GIVEN** the shown queue is stopped with its third slot as its start slot
- **WHEN** the queue rows paint
- **THEN** no row carries a start mark, and no row is the now-playing row

#### Scenario: A peer queue marks its playing row

- **GIVEN** the GUI Client shows a peer that reports no start slot and plays its second slot
- **WHEN** the queue rows paint
- **THEN** the second row is the now-playing row, and no row carries a start mark

#### Scenario: Play turns the start mark into the playing mark

- **GIVEN** the shown queue is stopped with its third slot as its start slot
- **WHEN** the user presses Play
- **THEN** the third row becomes the now-playing row, and no row carries a start mark

#### Scenario: A row is hovered

- **WHEN** the pointer is over a queue row
- **THEN** the row paints the canvas's hovered row: it keeps its ordinal, and the hover Play control takes the place of the duration and the played or unplayed mark at the row's trailing end

#### Scenario: The row menu opens

- **WHEN** the user right-clicks the row or its hover Play control
- **THEN** the menu opens with Play now (`⏎`), Mark watched (`w`), Go to episode (`g`), Shuffle, Remove from queue (`dd`), and Clear queue (`c`)
- **AND** the menu shows no Play next entry

#### Scenario: The destructive entry is distinct

- **WHEN** the row menu paints
- **THEN** Remove from queue paints in the canvas's destructive colour, separated from the other entries by the menu divider

#### Scenario: A row is removed from the menu

- **WHEN** the user chooses Remove from queue
- **THEN** the Player owner of the shown queue removes that slot from it

#### Scenario: A row is dragged

- **WHEN** the user drags a row to a new position and releases it over the Queue's list
- **THEN** the drag follows the rules of the `gui-drag-and-drop` capability
- **AND** the Player owner of the shown queue moves the slot to the new position

#### Scenario: A row is moved by key

- **WHEN** the user presses `Alt+J` on a row
- **THEN** the row moves one place down, as the drag would do

### Requirement: One drag gesture serves every drag

The list row drags, the scrubber seek drag, and the two divider drags SHALL follow the pointer anywhere, also outside the window. The scrubber and divider drags SHALL end on the release, also outside the window. The list row drags and the scrubber SHALL share one gesture that starts on pointer motion after a press. A list row drag SHALL take effect only on a release over its drop target (`gui-drag-and-drop`) and SHALL cancel on any other release.

#### Scenario: A Queue row drag moves the slot

- **GIVEN** the Queue holds slots
- **WHEN** the user presses anywhere on a queue row, moves the pointer, and releases over another position in the Queue's list
- **THEN** the drag preview and the insertion position follow the pointer, and the release moves the slot to the insertion position

#### Scenario: A drag leaves the list

- **WHEN** the user drags a queue row and moves the pointer outside the list, but inside the window
- **THEN** the drag continues to follow the pointer, and the Queue shows no insertion position

#### Scenario: A scrubber drag leaves the bar

- **WHEN** the user drags on the scrubber and moves the pointer off the bar
- **THEN** the seeks made so far stand, and no further seek happens until the release

#### Scenario: A Queue row drag ends outside the window

- **GIVEN** the user drags a queue row, and the insertion position shows
- **WHEN** the user moves the pointer outside the window and releases there
- **THEN** the drag ends with no move

#### Scenario: A drag returns to the window

- **WHEN** the user drags a queue row outside the window and back over the Queue's list without a release
- **THEN** the drag continues, and the preview and the insertion position follow the pointer again

#### Scenario: A divider drag leaves the window

- **WHEN** the user drags a divider and moves the pointer outside the window
- **THEN** the column width keeps following the pointer inside its allowed range, and the release ends the drag and saves the width

#### Scenario: The pointer leaves the window during a drag

- **WHEN** the pointer leaves the window while a drag is armed
- **THEN** the drag continues to follow the pointer, and the release ends it

#### Scenario: A new press cancels an armed drag

- **WHEN** a drag is armed and the user presses again
- **THEN** the armed drag cancels with no effect

#### Scenario: A scrubber press seeks

- **WHEN** the user presses on the scrubber bar
- **THEN** the player seeks to that position

#### Scenario: A scrubber drag seeks while over the bar

- **WHEN** the user drags on the scrubber with the pointer over the bar
- **THEN** the seek follows the pointer continuously, throttled

#### Scenario: Esc cancels a Queue drag

- **WHEN** the user presses Esc while a Queue row drag is armed
- **THEN** the drag ends with no move, and the key does nothing else

#### Scenario: A Library row drag ends over the Queue

- **WHEN** the user drags a Library row that offers Enqueue and releases it over the Queue's list
- **THEN** the row's items are inserted at the insertion position

### Requirement: The GUI Client offers no Play next

The GUI Client SHALL offer no button, menu entry, hover control, or key that admits an item directly after the active slot, and none that moves a queued slot to play next. A drag or a move key moves a queued slot. A drop of a Library or Workspace row SHALL insert at the insertion position the user chose, also when that position is directly after the active slot.

#### Scenario: No Play next in the Hero or the row menus

- **WHEN** the Hero, a Library right-click menu, or the queue row menu shows
- **THEN** it shows no Play next action

#### Scenario: `n` over the Library is not a Library key

- **GIVEN** the pointer rests on a Library row
- **WHEN** the user presses `n`
- **THEN** the queue does not change, and the key goes to the Client core's keyboard router

#### Scenario: A drop directly after the active row

- **GIVEN** the second slot of the shown queue plays
- **WHEN** the user drops a Library track row at the position directly below the second row
- **THEN** the track is inserted as the third item

### Requirement: The Client core holds the player panel's interaction state

The interaction state of the player panel and the Status bar (the Queue's active row, selection, marks, prefix mode, the collapse and queue-fold toggles, and the open menu or popover) SHALL live in the Client core, not in the window content. For these surfaces the window content SHALL paint what the Client core projects and SHALL send the Client core each act the user takes on a painted target (a press, an activation, a menu request, a drag's drop, a seek) and each key with its pointer target. The Queue's viewport, hover, and drag gesture are window content state (the requirement "The window content holds the Library panel's interaction state"). The GUI Client SHALL have no Panel focus.

#### Scenario: A key arrives in the window content

- **GIVEN** the Library panel does not take the key
- **WHEN** the user presses a key while the GUI window has focus
- **THEN** the Client core resolves the chord through the one keyboard router, against the key's pointer target

#### Scenario: A queue drag drops

- **WHEN** the user drops a dragged queue row
- **THEN** the window content sends the Client core one move act that names every row the drag carries and the insertion position
- **AND** the Client core sends the move request and keeps the queue's order authority

#### Scenario: A Library drag drops

- **WHEN** the user drops a dragged Library row on the Queue
- **THEN** the window content sends the Client core one drop act that names the dragged row, the Queue's list, and the insertion position
- **AND** the Client core resolves the row's items and sends the insertion request
