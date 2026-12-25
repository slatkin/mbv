# Spec Delta

## MODIFIED Requirements

### Requirement: The active tab closes the Full view

In the Full view, a press on the active destination in the Library sidebar or the right-edge Navigation rail SHALL close the Full view, and a press on another destination SHALL make it active and keep the Full view.

#### Scenario: The active tab closes the Full view

- **GIVEN** the pinned window shows the Full view with Shows active
- **WHEN** the user presses Shows in the Library sidebar or the right-edge Navigation rail
- **THEN** the window returns to the Queue view

#### Scenario: Another tab keeps the Full view

- **GIVEN** the pinned window shows the Full view with Shows active
- **WHEN** the user presses Music in the Library sidebar or the right-edge Navigation rail
- **THEN** Music becomes active and the Full view stays
