# Spec Delta

## ADDED Requirements

### Requirement: The Subsonic page sets the library layout

The Subsonic setup form SHALL carry a Library layout pick with two choices: groups, then albums (`levels` `["group", "album"]`), and albums only (`levels` `["album"]`). The pick SHALL show the layout in force. A new choice SHALL change only the form, and a successful Save of the form SHALL write it to `[subsonic.music]`. The Subsonic Music libraries SHALL show the new layout with no restart. A disabled Subsonic page SHALL show the layout as a read-only value.

#### Scenario: Choosing the group layout

- **GIVEN** Subsonic is Ready and the layout is albums only
- **WHEN** the user picks groups, then albums on the Subsonic page and presses Save
- **THEN** `[subsonic.music]` sets `levels` to `["group", "album"]`
- **THEN** each Subsonic Music library shows its groups as collection rows with no restart

#### Scenario: The pick shows the saved layout

- **GIVEN** `[subsonic.music]` sets `levels` to `["group", "album"]`
- **WHEN** the user opens the Subsonic page
- **THEN** the Library layout pick shows groups, then albums

#### Scenario: A first setup carries the layout

- **GIVEN** Subsonic is Not configured
- **WHEN** the user types a server URL, username, and password, picks groups, then albums, and presses Save, and the check succeeds
- **THEN** the setup is saved and `[subsonic.music]` sets `levels` to `["group", "album"]`
