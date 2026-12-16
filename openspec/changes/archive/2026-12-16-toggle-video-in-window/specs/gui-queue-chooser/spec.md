# gui-queue-chooser Spec Delta

## MODIFIED Requirements

### Requirement: The queue header holds the chooser and its controls

The GUI queue header SHALL show, in this order from its leading edge: the playback target control, the Queue chooser, the control that makes a new queue, the control that closes the shown entry, and the rename control. The header's trailing edge SHALL hold the Queue filter control, the video-in-window toggle (when the compositor supports the window video route), and the Speaker control. The Queue chooser SHALL be a dropdown list, not a row of tabs. The chooser SHALL show at all times, also while the list holds exactly one entry. It SHALL show the name of the shown entry, or `Queue` while that name is empty, and the shown entry's slot count. The header SHALL show nothing else.

#### Scenario: One queue and no peer

- **GIVEN** the local Owner holds only `Default` with 26 slots, the GUI Client is connected to no peer, and the compositor supports the window video route
- **WHEN** the queue header paints
- **THEN** it shows the playback target control, the chooser with `Default` and the count 26, the new-queue control, the disabled close control, the rename control, and at the trailing edge the Queue filter control, the video-in-window toggle, and the Speaker control
- **AND** a press on the chooser opens the dropdown with the one entry

#### Scenario: Several entries

- **GIVEN** the local Owner holds `Default` and `Kids`, and `Kids` is shown
- **WHEN** the queue header paints
- **THEN** it shows the chooser with `Kids` and its slot count, the enabled close control, and the trailing edge controls

#### Scenario: The filter narrows the rows

- **GIVEN** the Queue filter narrows the shown queue
- **WHEN** the queue header paints
- **THEN** the chooser's count still counts every slot of the shown queue
