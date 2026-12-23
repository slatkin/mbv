# Spec Delta: gui-client

## ADDED Requirements

### Requirement: The Library panel slot hosts the Ebook Reader screen with an optional Focus mode
When an ebook opens for reading, the Ebook Reader screen SHALL occupy the Library panel slot with the Queue panel visible beside it by default. Activating Focus mode SHALL hide the Queue column so the reader spans the window; deactivating Focus or closing the reader SHALL restore the Queue column and prior Library state. Opening Settings, Playlists, or Snapcast SHALL supersede the reader without losing progress.

#### Scenario: Ebook Reader shares the window with Queue by default
- **GIVEN** the window presents the Queue column and the Library panel
- **WHEN** the user opens a book in the reader
- **THEN** the Ebook Reader takes the Library panel slot and the Queue column stays visible at its left

#### Scenario: Focus mode collapses Queue while reading
- **GIVEN** the Ebook Reader is open beside the Queue column
- **WHEN** the user enables Focus mode in the reader
- **THEN** the Queue column is hidden and the Ebook Reader spans the full window width

#### Scenario: Opening Settings while reading in Focus mode
- **GIVEN** the Ebook Reader is open in Focus mode
- **WHEN** the user opens the Settings screen and later closes Settings
- **THEN** reading progress is preserved and the window returns cleanly without leaving the Queue column permanently lost
