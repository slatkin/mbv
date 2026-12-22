# Spec Delta

## ADDED Requirements

### Requirement: Library icons are edited in the Library section

The Library section SHALL list each presented library with its current icon. A press on a library SHALL list the icon choices in the section, with Automatic first and the current choice marked, and a second press SHALL close the list. Picking a choice SHALL apply and save it as `gui-library-icons` "The user can override a library's icon" states. An aggregate destination SHALL show as one library. Queue, Playlists, and Feeds SHALL NOT be listed.

#### Scenario: Choosing an icon

- **GIVEN** the Library section shows the libraries
- **WHEN** the user presses a library and then picks an icon
- **THEN** the library's row shows that icon and the choice is saved

#### Scenario: By keyboard

- **GIVEN** the keyboard position is on a library's row
- **WHEN** the user presses Enter, moves to a choice, and presses Enter
- **THEN** the choice applies as a press on it does
