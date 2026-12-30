# Spec Delta

## MODIFIED Requirements

### Requirement: The sidebar lists the sections in a fixed order

The Settings sidebar SHALL list these entries in this order: the Services group heading, the seven Service pages (Emby, Audiobookshelf, Subsonic, Filesystem, OPDS, Feeds, Snapcast) beneath it, Playback, Display, Panel, Session, Library, Queue, Mpv, Actions, and Keys. The Services heading SHALL NOT be selectable: it takes no press, carries no cursor, and is never the shown section. A section whose every entry the GUI hides SHALL NOT be listed. Selecting a sidebar entry SHALL show that entry's content.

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

#### Scenario: OPDS appears directly after Subsonic and before Feeds

- **WHEN** the user opens the Settings screen
- **THEN** the sidebar lists OPDS under the Services heading after Subsonic (directly after Filesystem) and directly before Feeds

#### Scenario: Filesystem sits between Subsonic and OPDS

- **WHEN** the user opens the Settings screen
- **THEN** the sidebar lists Filesystem under the Services heading directly after Subsonic and directly before OPDS

### Requirement: The screen opens at Services when nothing is set up

At start, when no enabled Remote Service is configured, the Feeds Service is disabled or has no subscriptions, and the Filesystem Service is disabled or has no folder, the GUI Client SHALL open the Settings screen at the Services group's first page (Emby).

#### Scenario: First start

- **GIVEN** no enabled Remote Service is configured, Feeds has no subscriptions, and Filesystem has no folder
- **WHEN** the GUI Client attaches to the Owner process
- **THEN** the Settings screen is open at the Emby Service's page


### Requirement: Services shows each Service on its own page

The Sources section SHALL list Emby, Audiobookshelf, Subsonic, Filesystem, OPDS, Feeds, and Snapcast with each Service's state, Enable toggle, and route to its own page, without inline forms. Emby and Audiobookshelf pages SHALL collect server URL and credential; Subsonic and OPDS pages SHALL collect server URL, username, and password. Validation progress and results SHALL show only as toasts (`gui-toasts`).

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

#### Scenario: OPDS setup succeeds

- **GIVEN** OPDS is Not configured
- **WHEN** the user submits a valid OPDS server URL, username, and password on the OPDS page
- **THEN** a progress toast shows, and then OPDS shows as Ready

#### Scenario: OPDS setup fails

- **WHEN** the user submits an OPDS password that the server rejects on the OPDS page
- **THEN** a failure toast shows, the previous OPDS setup is unchanged, and the frame carries no password

#### Scenario: Filesystem shows its state

- **GIVEN** one Filesystem folder is added and it can be read
- **WHEN** the user opens the Sources section
- **THEN** Filesystem shows as Ready with its Enable toggle

### Requirement: The sidebar groups the Service pages under Services

Sources SHALL be listed as a group with the seven Service pages — Emby, Audiobookshelf, Subsonic, Filesystem, OPDS, Feeds, and Snapcast, in this order — as child entries underneath it; the OPDS, Feeds, and Snapcast pages SHALL NOT also appear as top-level entries. Selecting a Service child entry SHALL show that Service's page.

#### Scenario: Selecting a Service page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Subsonic underneath Sources in the sidebar
- **THEN** the content shows the Subsonic Service's page

#### Scenario: Selecting the OPDS Service page

- **GIVEN** the Settings screen is open
- **WHEN** the user selects OPDS underneath Services in the sidebar
- **THEN** the content shows the OPDS Service's page


### Requirement: Each Service has its own page under Services

Each Service under Sources SHALL have its own page: Emby, Audiobookshelf, Subsonic, and OPDS SHALL carry connection settings (Save, Test, Remove), with Library layout on Emby and Subsonic and detected KOSync status on OPDS while Ready. Filesystem SHALL carry the folder list with Add and Remove and the Library layout pick, and no connection form. Feeds SHALL carry subscription management, and Snapcast SHALL carry its setup, Snapclient settings, and play-here preference.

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

#### Scenario: Opening the OPDS page

- **GIVEN** OPDS is Ready on a server with KOSync enabled
- **WHEN** the user selects OPDS in the sidebar
- **THEN** the content shows the OPDS page with its Enable toggle, URL/username/password form, Save/Test/Remove controls, and KOSync available status
- **THEN** no other Service's form is shown

#### Scenario: Opening the Filesystem page

- **GIVEN** the Settings screen shows Sources
- **WHEN** the user selects Filesystem in the sidebar
- **THEN** the content shows the Filesystem page with its folder list, its Add action, and its Library layout pick
- **THEN** no connection form is shown
