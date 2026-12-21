# Spec Delta

## MODIFIED Requirements

### Requirement: The sidebar lists the sections in a fixed order

The Settings sidebar SHALL list these entries in this order: the Services group heading, the six Service pages (Emby, Audiobookshelf, Subsonic, Filesystem, Feeds, Snapcast) beneath it, Playback, Display, Panel, Session, Library, Queue, Mpv, Actions, and Keys. The Services heading SHALL NOT be selectable: it takes no press, carries no cursor, and is never the shown section. A section whose every entry the GUI hides SHALL NOT be listed. Selecting a sidebar entry SHALL show that entry's content.

#### Scenario: Selecting a section

- **GIVEN** the Settings screen shows Emby
- **WHEN** the user selects Keys in the sidebar
- **THEN** the content shows the Keys section

#### Scenario: The Services heading takes no press

- **GIVEN** the Settings sidebar shows the Services heading
- **WHEN** the user presses the heading
- **THEN** the shown section SHALL NOT change

#### Scenario: The Panel section follows Display

- **WHEN** the user opens the Settings screen
- **THEN** the sidebar lists Panel directly after Display

### Requirement: The screen opens at Services when nothing is set up

At start, when no enabled Remote Service is configured, the Feeds Service is disabled or has no subscriptions, and the Filesystem Service is disabled or has no folder, the GUI Client SHALL open the Settings screen at the Services group's first page (Emby).

#### Scenario: First start

- **GIVEN** no enabled Remote Service is configured, Feeds has no subscriptions, and Filesystem has no folder
- **WHEN** the GUI Client attaches to the Owner process
- **THEN** the Settings screen is open at the Emby Service's page


### Requirement: Services shows each Service on its own page

The Sources section SHALL show the Emby, Audiobookshelf, Subsonic, Filesystem, Feeds, and Snapcast Services, each with its Service state and an Enable toggle, and SHALL show no connection or subscription form. Each Service entry SHALL lead to that Service's own page. Emby and Audiobookshelf setup SHALL collect the server URL and credential on their own pages, and Subsonic setup SHALL collect the server URL, username, and password on its own page. Setup SHALL validate; the attempt's progress and its result SHALL show as toasts (`gui-toasts`), and the Service's page SHALL show neither.

#### Scenario: Emby setup succeeds

- **GIVEN** Emby is Not configured
- **WHEN** the user submits a valid server URL, username, and password on the Emby page
- **THEN** a progress toast shows, and then Emby shows as Ready

#### Scenario: Audiobookshelf setup fails

- **WHEN** the user submits an Audiobookshelf API key that the server rejects on the Audiobookshelf page
- **THEN** a failure toast shows and the previous Audiobookshelf setup is unchanged

#### Scenario: Subsonic setup succeeds

- **GIVEN** Subsonic is Not configured
- **WHEN** the user submits a server URL, username, and password that the server accepts on the Subsonic page
- **THEN** a progress toast shows, and then Subsonic shows as Ready

#### Scenario: Subsonic setup fails

- **WHEN** the user submits a Subsonic password that the server rejects on the Subsonic page
- **THEN** a failure toast shows and the previous Subsonic setup is unchanged, and the frame carries no password

#### Scenario: Managing feeds from Services

- **WHEN** the user runs the Manage feeds action in the Sources section
- **THEN** the screen shows the Feeds Service's page

#### Scenario: Filesystem shows its state

- **GIVEN** one Filesystem folder is added and it can be read
- **WHEN** the user opens the Sources section
- **THEN** Filesystem shows as Ready with its Enable toggle

### Requirement: The sidebar groups the Service pages under Services

Sources SHALL be listed as a group with the six Service pages — Emby, Audiobookshelf, Subsonic, Filesystem, Feeds, and Snapcast, in this order — as child entries underneath it; the Feeds and Snapcast pages SHALL NOT also appear as top-level entries. Selecting a Service child entry SHALL show that Service's page.

#### Scenario: Selecting a Service page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Subsonic underneath Sources in the sidebar
- **THEN** the content shows the Subsonic Service's page


### Requirement: Each Service has its own page under Services

The Settings screen SHALL provide one page per Service underneath the Sources group: Emby, Audiobookshelf, and Subsonic pages SHALL carry the connection settings (server URL and credential form with Save, Test, and Remove), and the Emby and Subsonic forms SHALL also carry the Library layout pick. The Filesystem page SHALL carry the folder list with Add and Remove and the Library layout pick, and no connection form. The Feeds page SHALL carry the feed subscription management, and the Snapcast page SHALL carry one form with the Snapcast setup and the Snapclient settings, and the play-here preference.

#### Scenario: Opening the Emby page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Emby in the sidebar
- **THEN** the content shows the Emby page with its connection form and its Library layout pick
- **THEN** no other Service's form is shown

#### Scenario: Opening the Subsonic page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Subsonic in the sidebar
- **THEN** the content shows the Subsonic page with its URL, username, and password form and its Library layout pick
- **THEN** no other Service's form is shown

#### Scenario: The Feeds page manages subscriptions

- **GIVEN** the Settings screen shows the Feeds Service's page
- **WHEN** the user adds a feed URL that serves valid entries
- **THEN** the page shows the add in progress, and then the new subscription in the list

#### Scenario: The Snapcast page shows the Snapcast settings

- **GIVEN** Snapcast has a saved setup
- **WHEN** the user selects Snapcast under Sources in the sidebar
- **THEN** the content shows the Snapcast page with the saved host and port

#### Scenario: Opening the Filesystem page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Filesystem in the sidebar
- **THEN** the content shows the Filesystem page with its folder list, its Add action, and its Library layout pick
- **THEN** no connection form is shown
