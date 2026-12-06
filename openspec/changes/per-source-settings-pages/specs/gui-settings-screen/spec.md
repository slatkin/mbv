# Spec Delta

## MODIFIED Requirements

### Requirement: The sidebar lists the sections in a fixed order

The Settings sidebar SHALL list these sections in this order: Sources, Playback, Display, Session, Library, Queue, Mpv, Actions, Keys, Sessions, and Playlists. A section whose every entry the GUI hides SHALL NOT be listed. Selecting a sidebar entry SHALL show that section's content.

#### Scenario: Selecting a section

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Keys in the sidebar
- **THEN** the content shows the Keys section

### Requirement: Services shows each Service and its setup

The Sources section SHALL show the Emby, Audiobookshelf, Feeds, and Snapcast Services, each with its Service state and an Enable toggle, and SHALL show no connection or subscription form. Each Service entry SHALL lead to that Service's own page. Emby and Audiobookshelf setup SHALL collect the server URL and credential on their own pages, and SHALL validate and SHALL show progress and error there.

#### Scenario: Emby setup succeeds

- **GIVEN** Emby is Not configured
- **WHEN** the user submits a valid server URL, username, and password on the Emby page
- **THEN** the page shows the validation in progress, and then Emby as Ready

#### Scenario: Audiobookshelf setup fails

- **WHEN** the user submits an Audiobookshelf API key that the server rejects on the Audiobookshelf page
- **THEN** the page shows the setup error and the previous Audiobookshelf setup is unchanged

#### Scenario: Managing feeds from Services

- **WHEN** the user runs the Manage feeds action in the Sources section
- **THEN** the screen shows the Feeds Service's page

### Requirement: The screen opens at Services when nothing is set up

At start, when no enabled Remote Service is configured and the Feeds Service is disabled or has no subscriptions, the GUI Client SHALL open the Settings screen at Sources.

#### Scenario: First start

- **GIVEN** no enabled Remote Service is configured and Feeds has no subscriptions
- **WHEN** the GUI Client attaches to the Owner process
- **THEN** the Settings screen is open at Sources

## ADDED Requirements

### Requirement: The sidebar groups the Service pages under Sources

Sources SHALL be listed as a group with the four Service pages — Emby, Audiobookshelf, Feeds, and Snapcast — as child entries underneath it; the Feeds and Snapcast pages SHALL NOT also appear as top-level entries. Selecting a Service child entry SHALL show that Service's page.

#### Scenario: Selecting a Service page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Emby underneath Sources in the sidebar
- **THEN** the content shows the Emby Service's page

### Requirement: Each Service has its own page under Sources

The Settings screen SHALL provide one page per Service underneath the Sources group: Emby and Audiobookshelf pages SHALL carry only the connection settings (server URL and credential form with Save, Cancel, Test, and Clear) for now, the Feeds page SHALL carry the feed subscription management, and the Snapcast page SHALL carry the Snapcast setup, play-here preference, and Snapclient settings.

#### Scenario: Opening the Emby page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Emby in the sidebar
- **THEN** the content shows the Emby page with its connection form
- **THEN** no other Service's form is shown

#### Scenario: The Feeds page manages subscriptions

- **GIVEN** the Settings screen shows the Feeds Service's page
- **WHEN** the user adds a feed URL that serves valid entries
- **THEN** the page shows the add in progress, and then the new subscription in the list

#### Scenario: The Snapcast page shows the Snapcast settings

- **GIVEN** Snapcast has a saved setup
- **WHEN** the user selects Snapcast under Sources in the sidebar
- **THEN** the content shows the Snapcast page with the saved host and port

### Requirement: The Sources overview toggles enable the Services

Each Service row on the Sources overview SHALL carry an Enable toggle that SHALL show the Service's enabled state and SHALL toggle it when activated, by pointer press or keyboard Enter on the row's entry.

#### Scenario: Toggling a Service off

- **GIVEN** the Sources overview shows Emby as enabled and Ready
- **WHEN** the user activates Emby's Enable toggle
- **THEN** the Emby Service SHALL become Disabled and its connection SHALL close
- **THEN** the row's toggle SHALL show off
