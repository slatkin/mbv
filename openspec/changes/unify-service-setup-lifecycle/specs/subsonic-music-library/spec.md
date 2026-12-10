# Spec Delta

## ADDED Requirements

### Requirement: The Subsonic page sets the library layout

The Subsonic Service's page SHALL carry a Library layout pick with two choices: groups, then albums (`levels` `["group", "album"]`), and albums only (`levels` `["album"]`). The pick SHALL show the layout in force and SHALL save a new choice to `[subsonic.music]` at once. The Subsonic Music libraries SHALL show the new layout with no restart. A disabled Subsonic page SHALL show the layout as a read-only value.

#### Scenario: Choosing the group layout

- **GIVEN** Subsonic is Ready and the layout is albums only
- **WHEN** the user picks groups, then albums on the Subsonic page
- **THEN** `[subsonic.music]` sets `levels` to `["group", "album"]`
- **THEN** each Subsonic Music library shows its groups as collection rows with no restart

#### Scenario: The pick shows the saved layout

- **GIVEN** `[subsonic.music]` sets `levels` to `["group", "album"]`
- **WHEN** the user opens the Subsonic page
- **THEN** the Library layout pick shows groups, then albums
