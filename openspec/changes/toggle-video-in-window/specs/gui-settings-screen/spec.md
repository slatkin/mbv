# gui-settings-screen Spec Delta

## ADDED Requirements

### Requirement: Video-in-window is not shown in the Settings screen

The Settings screen's `Mpv` section SHALL NOT show a `Video in window` row. The `[mpv] video_in_window` setting SHALL remain persisted in configuration and SHALL be toggled from the Queue header bar instead.

#### Scenario: Opening the Mpv settings section

- **WHEN** the user opens the `Mpv` section of the Settings screen
- **THEN** no `Video in window` row is shown
