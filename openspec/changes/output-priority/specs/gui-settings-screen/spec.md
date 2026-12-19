## ADDED Requirements

### Requirement: The Playback section shows the Output priority card

The Playback section SHALL show the Output priority card after its other cards. The card's content and edits SHALL be the ones `output-priority` defines. A row drag in the card SHALL use the same preview, insertion position, and cancel rules as a Queue row drag. The card SHALL save without a TUI counterpart, because the TUI has no Output priority setting.

#### Scenario: Opening the Playback section

- **WHEN** the user opens the Playback section
- **THEN** the Output priority card shows after the section's other cards

#### Scenario: Cancelling a drag in the card

- **GIVEN** the user drags the headset's row in the Output priority card
- **WHEN** the user presses Esc
- **THEN** the drag ends, and the ranking is unchanged and not saved
