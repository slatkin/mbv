## ADDED Requirements

### Requirement: The GUI transport row has a Stop control

The GUI Client's expanded playback panel SHALL paint a Stop control in the transport row,
immediately after the play/pause control. The control SHALL have the size of the seek controls and
the colour role of a destructive action (red). A press SHALL stop playback on the shown queue's
output, ending its session on a remote server, and SHALL NOT merely pause.

#### Scenario: Stop ends playback

- **GIVEN** the shown queue is playing or paused
- **WHEN** the user presses the Stop control
- **THEN** playback on the shown queue's output stops and its session ends
- **AND** the panel then shows the stopped state

#### Scenario: Stop differs from pause

- **GIVEN** the shown queue plays on a remote output
- **WHEN** the user presses play/pause
- **THEN** the session stays alive on the remote server
- **AND** a press on Stop is the way to end it

#### Scenario: Stop sits beside play/pause at seek-control size

- **WHEN** the expanded panel paints its transport row
- **THEN** the Stop control is the next control after play/pause
- **AND** its size equals the size of the seek controls, not the play/pause control's size

#### Scenario: Stop with nothing playing does not act

- **GIVEN** no playback is active on the shown queue
- **WHEN** the user presses the Stop control
- **THEN** no playback intent is emitted
- **AND** the control paints as unavailable
