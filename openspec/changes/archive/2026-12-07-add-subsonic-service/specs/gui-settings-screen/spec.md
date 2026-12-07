# Spec Delta

## MODIFIED Requirements

### Requirement: Services shows each Service on its own page

The Sources section SHALL show the Emby, Audiobookshelf, Subsonic, Feeds, and Snapcast Services, each with its Service state and an Enable toggle, and SHALL show no connection or subscription form. Each Service entry SHALL lead to that Service's own page. Emby and Audiobookshelf setup SHALL collect the server URL and credential on their own pages, and Subsonic setup SHALL collect the server URL, username, and password on its own page. Setup SHALL validate and SHALL show progress and error on the Service's page.

#### Scenario: Emby setup succeeds

- **GIVEN** Emby is Not configured
- **WHEN** the user submits a valid server URL, username, and password on the Emby page
- **THEN** the page shows the validation in progress, and then Emby as Ready

#### Scenario: Audiobookshelf setup fails

- **WHEN** the user submits an Audiobookshelf API key that the server rejects on the Audiobookshelf page
- **THEN** the page shows the setup error and the previous Audiobookshelf setup is unchanged

#### Scenario: Subsonic setup succeeds

- **GIVEN** Subsonic is Not configured
- **WHEN** the user submits a server URL, username, and password that the server accepts on the Subsonic page
- **THEN** the page shows the validation in progress, and then Subsonic as Ready

#### Scenario: Subsonic setup fails

- **WHEN** the user submits a Subsonic password that the server rejects on the Subsonic page
- **THEN** the page shows the setup error and the previous Subsonic setup is unchanged, and the frame carries no password

#### Scenario: Managing feeds from Services

- **WHEN** the user runs the Manage feeds action in the Sources section
- **THEN** the screen shows the Feeds Service's page

### Requirement: The sidebar groups the Service pages under Services

Sources SHALL be listed as a group with the five Service pages — Emby, Audiobookshelf, Subsonic, Feeds, and Snapcast, in this order — as child entries underneath it; the Feeds and Snapcast pages SHALL NOT also appear as top-level entries. Selecting a Service child entry SHALL show that Service's page.

#### Scenario: Selecting a Service page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Subsonic underneath Sources in the sidebar
- **THEN** the content shows the Subsonic Service's page

### Requirement: Each Service has its own page under Services

The Settings screen SHALL provide one page per Service underneath the Sources group: Emby, Audiobookshelf, and Subsonic pages SHALL carry only the connection settings (server URL and credential form with Save, Cancel, Test, and Clear) for now, the Feeds page SHALL carry the feed subscription management, and the Snapcast page SHALL carry the Snapcast setup, play-here preference, and Snapclient settings.

#### Scenario: Opening the Emby page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Emby in the sidebar
- **THEN** the content shows the Emby page with its connection form
- **THEN** no other Service's form is shown

#### Scenario: Opening the Subsonic page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Subsonic in the sidebar
- **THEN** the content shows the Subsonic page with its URL, username, and password form
- **THEN** no other Service's form is shown

#### Scenario: The Feeds page manages subscriptions

- **GIVEN** the Settings screen shows the Feeds Service's page
- **WHEN** the user adds a feed URL that serves valid entries
- **THEN** the page shows the add in progress, and then the new subscription in the list

#### Scenario: The Snapcast page shows the Snapcast settings

- **GIVEN** Snapcast has a saved setup
- **WHEN** the user selects Snapcast under Sources in the sidebar
- **THEN** the content shows the Snapcast page with the saved host and port
