## MODIFIED Requirements

### Requirement: One drag gesture serves every drag

The Queue row drag, the scrubber seek drag, and the two divider drags SHALL follow the pointer anywhere, also outside the window, and end on the release, also outside the window. The Queue row drag and the scrubber SHALL share one gesture that starts on pointer motion after a press. The Queue row drag SHALL move the slot only on the release.

#### Scenario: A Queue row drag moves the slot

- **GIVEN** the Queue holds slots
- **WHEN** the user presses anywhere on a queue row, moves the pointer, and releases over another position
- **THEN** the drag ghost and the insertion line follow the pointer, and the release moves the slot to the insertion point

#### Scenario: A drag leaves the list

- **WHEN** the user drags a queue row and moves the pointer outside the list, but inside the window
- **THEN** the drag continues to follow the pointer

#### Scenario: A scrubber drag leaves the bar

- **WHEN** the user drags on the scrubber and moves the pointer off the bar
- **THEN** the seeks made so far stand, and no further seek happens until the release

#### Scenario: A Queue row drag ends outside the window

- **GIVEN** the user drags a queue row, and the insertion line shows at a position
- **WHEN** the user moves the pointer outside the window and releases there
- **THEN** the slot moves to the last insertion point the drag showed

#### Scenario: A drag returns to the window

- **WHEN** the user drags a queue row outside the window and back inside without a release
- **THEN** the drag continues, and the ghost and the insertion line follow the pointer again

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

### Requirement: The window content follows a resize

When the surface size of the GUI Client window changes, the next presented frame SHALL lay out the window content at the new size. No later event SHALL be needed for the layout to change. When a measured box changes size for any cause (a window resize, a divider drag, a panel state change, or a content change), the layout that the window picks from that box's size SHALL follow it in the frame after the change, with no wait for a later presented frame.

#### Scenario: The user drags a window edge

- **WHEN** the user drags a window edge
- **THEN** each presented frame lays out the content at that frame's surface size

#### Scenario: A divider drag re-lays out the panel

- **WHEN** the user drags the Queue divider so the Queue panel crosses one of its state thresholds
- **THEN** the panel paints its new state in the frame after the one where its width changed

#### Scenario: A narrower column re-cuts its text

- **WHEN** a column narrows so that a title no longer fits
- **THEN** the title is cut to the new width in the frame after the one where the column narrowed
