# Spec Delta

## MODIFIED Requirements

### Requirement: The Full view closes when the keyboard leaves the window

While the pinned window shows the Full view, a loss of the window's keyboard focus SHALL return it to the Queue view. A focus loss in the Queue view, in the Mini browse, or in the rail SHALL change nothing. A focus change that the GUI's own re-dock causes SHALL change no view. The Settings window's focus when it opens SHALL count as a focus loss.

#### Scenario: A click on a tiled window

- **GIVEN** the pinned window shows the Full view over a tiled window
- **WHEN** the user clicks the part of the tiled window that shows beside the panel
- **THEN** the pinned window returns to the Queue view

#### Scenario: A focus loss in the Queue view

- **GIVEN** the pinned window shows the Queue view
- **WHEN** the user clicks a tiled window
- **THEN** the pinned window keeps the Queue view

#### Scenario: A focus loss in the Mini browse

- **GIVEN** the Mini browse shows Shows
- **WHEN** the user clicks a tiled window
- **THEN** the Shows list stays in the Mini browse

#### Scenario: Settings opens from the Full view

- **GIVEN** the pinned window shows the Full view
- **WHEN** the user opens the Settings screen and the Settings window takes the keyboard focus
- **THEN** the pinned window returns to the Queue view

## ADDED Requirements

### Requirement: The toggle changes nothing while Settings is open

While the pinned GUI window's Settings window is open, a toggle from `mbv --toggle` or a Tray left click SHALL change nothing. `mbv --toggle` SHALL exit with status 0 and report nothing.

#### Scenario: Toggle while Settings is open

- **GIVEN** the pinned GUI window is the newest pinned surface and its Settings window is open
- **WHEN** the user runs `mbv --toggle` or left-clicks the Tray icon
- **THEN** the pinned window and the Settings window do not change
- **AND** `mbv --toggle` exits with status 0 and reports nothing
