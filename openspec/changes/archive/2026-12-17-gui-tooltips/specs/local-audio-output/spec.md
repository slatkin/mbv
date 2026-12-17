# Spec Delta

## REMOVED Requirements

### Requirement: The Queue header carries the Speaker control

**Reason**: Replaced below to remove the unrendered device-name tooltip requirement in favor of the unified short icon tooltip contract in `gui-tooltips`.
**Migration**: Covered by "The Queue header carries the Speaker control and dropdown" below and by `gui-tooltips`.

## ADDED Requirements

### Requirement: The Queue header carries the Speaker control and dropdown

The GUI Client SHALL paint a Speaker control (with no text) at the trailing edge of the Queue header bar, after the filter, on every window, and on no other bar. The control SHALL carry a concise short tooltip through the GUI Client's tooltip framework (`gui-tooltips`). A press on the control SHALL open its dropdown below the icon, and a second press or Esc SHALL close it.

#### Scenario: Opening the dropdown

- **GIVEN** the window shows
- **WHEN** the user presses the Speaker icon on the Queue header bar
- **THEN** the dropdown opens below the icon with its volume part and its output-device part

#### Scenario: Hovering the Speaker icon

- **GIVEN** the window shows
- **WHEN** the pointer rests on the Speaker icon for the tooltip hover delay
- **THEN** the GUI tooltip framework shows the control's short audio-output tooltip
