# Spec Delta

## ADDED Requirements

### Requirement: An event updates every section that shows its content

When a Service event, an Owner event (including a playback status update), or a reader report changes content that the window shows, the Client core SHALL wake immediately and send every section that shows that content in the update that follows. The update SHALL NOT wait for a user input and SHALL NOT wait for a fixed polling interval. An event or request that changes no shown content SHALL send no section.

#### Scenario: The Snapserver connection is lost while the Snapcast screen is open

- **GIVEN** the Snapcast screen is open and shows groups
- **WHEN** the connection to the Snapserver is lost and the user gives no input
- **THEN** the screen shows the Service state and no groups

#### Scenario: The Snapserver answers while its Settings page is open

- **GIVEN** the Settings screen shows the Snapcast Service's page
- **WHEN** the Snapserver becomes Ready and the user gives no input
- **THEN** the page shows the Ready state
- **AND** the setup form that the attempt kept open closes

#### Scenario: An Owner playback status update changes volume or playhead position

- **GIVEN** playback is active on the Owner process and the window is open
- **WHEN** the Owner process reports a playback status update whose volume changed or whose position drifted beyond the re-anchor tolerance, and the user gives no input
- **THEN** the window receives the updated playback state without waiting for a user input or a polling timer

#### Scenario: The user reads and closes a book

- **GIVEN** the Books destination shows a book's detail
- **WHEN** the user opens the book, reads further, and closes the reader
- **THEN** the detail shows the recorded progress with no further input

#### Scenario: A downloaded book opens

- **GIVEN** the user pressed Read and the book downloads
- **WHEN** the download completes and the user gives no input
- **THEN** the reader opens with the book

#### Scenario: A found item lands while the Snapcast screen is open

- **GIVEN** the Snapcast screen is open and a Find in Library request waits for its Service
- **WHEN** the Service answers
- **THEN** the Snapcast screen closes and the Library shows the item in one update
