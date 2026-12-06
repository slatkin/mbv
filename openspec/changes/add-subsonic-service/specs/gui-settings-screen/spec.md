# Spec Delta

## MODIFIED Requirements

### Requirement: Services shows each Service on its own page

The Settings screen SHALL show the Emby, Audiobookshelf, Subsonic, Feeds, and Snapcast Services on their own pages, one page per Service under the Services heading. Each Service's page SHALL show the Service's state, an Enable toggle, and that Service's settings, and SHALL show no other Service's settings. Emby, Audiobookshelf, and Subsonic setup SHALL collect the server URL and credential on their own pages, and SHALL validate and SHALL show progress and error there. Subsonic setup SHALL collect the server URL, the username, and the password.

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

### Requirement: The sidebar groups the Service pages under Services

The sidebar SHALL paint Services as a non-selectable group heading over the five Service pages — Emby, Audiobookshelf, Subsonic, Feeds, and Snapcast, in this order — which SHALL paint as child entries indented beneath it; the Feeds and Snapcast pages SHALL NOT also appear as top-level entries. Selecting a Service child entry SHALL show that Service's page.

#### Scenario: Selecting a Service page

- **GIVEN** the Settings screen shows Emby
- **WHEN** the user selects Subsonic beneath the Services heading in the sidebar
- **THEN** the content shows the Subsonic Service's page

### Requirement: Each Service has its own page under Services

The Settings screen SHALL provide one page per Service underneath the Services heading: the Emby, Audiobookshelf, and Subsonic pages SHALL carry the connection settings (server URL and credential form with Save, Cancel, Test, and Clear), the Feeds page SHALL carry the feed subscription management, and the Snapcast page SHALL carry the Snapcast setup, play-here preference, and Snapclient settings. Each page SHALL carry only its own Service's settings.

#### Scenario: Opening the Emby page

- **GIVEN** the Settings screen shows Emby
- **WHEN** the user selects Emby in the sidebar
- **THEN** the content shows the Emby page with its connection form
- **THEN** no other Service's form is shown

#### Scenario: Opening the Subsonic page

- **GIVEN** the Settings screen shows Emby
- **WHEN** the user selects Subsonic in the sidebar
- **THEN** the content shows the Subsonic page with its state, its Enable toggle, and its URL, username, and password form
- **THEN** no other Service's form is shown

#### Scenario: The Feeds page manages subscriptions

- **GIVEN** the Settings screen shows the Feeds Service's page
- **WHEN** the user adds a feed URL that serves valid entries
- **THEN** the page shows the add in progress, and then the new subscription in the list

#### Scenario: The Snapcast page shows the Snapcast settings

- **GIVEN** Snapcast has a saved setup
- **WHEN** the user selects Snapcast under the Services heading in the sidebar
- **THEN** the content shows the Snapcast page with the saved host and port

### Requirement: Each Service's page toggles its enablement

Each Service's page SHALL carry an Enable toggle that SHALL show the Service's enabled state and SHALL toggle it when activated, by pointer press or keyboard Enter on the row's entry. A disabled Service's page SHALL keep its Enable toggle active while the rest of the page's settings paint inactive.

#### Scenario: Toggling a Service off

- **GIVEN** the Emby page shows Emby as enabled and Ready
- **WHEN** the user activates Emby's Enable toggle
- **THEN** the Emby Service SHALL become Disabled and its connection SHALL close
- **THEN** the page's toggle SHALL show off

#### Scenario: Turning a disabled Service back on from its page

- **GIVEN** the Snapcast page shows Snapcast as disabled
- **WHEN** the user activates the page's Enable toggle
- **THEN** the Snapcast Service SHALL become enabled and its page's settings SHALL paint active again

#### Scenario: Toggling Subsonic off from its page

- **GIVEN** the Subsonic page shows Subsonic as enabled and Ready
- **WHEN** the user activates the page's Enable toggle
- **THEN** Subsonic SHALL become Disabled and its runtime SHALL stop, with its setup kept
- **THEN** the page's toggle SHALL show off and stay active, and the connection form SHALL paint inactive
