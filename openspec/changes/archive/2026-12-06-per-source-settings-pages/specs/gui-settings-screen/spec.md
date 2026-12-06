# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Services shows each Service and its setup`
- TO: `### Requirement: Services shows each Service on its own page`

## MODIFIED Requirements

### Requirement: The sidebar lists the sections in a fixed order

The Settings sidebar SHALL list these entries in this order: the Services group heading, the four Service pages (Emby, Audiobookshelf, Feeds, Snapcast) beneath it, Playback, Display, Session, Library, Queue, Mpv, Actions, and Keys. The Services heading SHALL NOT be selectable: it takes no press, carries no cursor, and is never the shown section. Selecting a sidebar entry SHALL show that entry's content.

#### Scenario: Selecting a section

- **GIVEN** the Settings screen shows Emby
- **WHEN** the user selects Keys in the sidebar
- **THEN** the content shows the Keys section

#### Scenario: The Services heading takes no press

- **GIVEN** the Settings sidebar shows the Services heading
- **WHEN** the user presses the heading
- **THEN** the shown section SHALL NOT change

### Requirement: The open actions open the screen at their section

The `settings_open` action SHALL open the Settings screen at the Services group's first page (Emby), through the user's configured chord, and SHALL close the screen while it shows. The `playlists_open` action SHALL toggle the Playlists screen, which is its own screen and not a Settings section; opening it SHALL close the Settings screen. The `sessions_open` action SHALL open no Settings section: the header's playback-target chooser lists and selects the playback targets.

#### Scenario: F3 opens no Settings section

- **GIVEN** default bindings and the Settings screen is closed
- **WHEN** the user presses F3
- **THEN** the Settings screen stays closed

#### Scenario: The same action closes the screen

- **GIVEN** the Settings screen shows the Keys section
- **WHEN** the user runs `settings_open`
- **THEN** the Settings screen closes

#### Scenario: The Playlists action replaces the Settings screen

- **GIVEN** the Settings screen shows the Emby page
- **WHEN** the user runs `playlists_open`
- **THEN** the Settings screen closes and the Playlists screen shows

#### Scenario: A rebound action opens the screen

- **GIVEN** `settings_open` is bound to another chord in `[keys]`
- **WHEN** the user presses that chord
- **THEN** the Settings screen opens at the Emby page

### Requirement: Services shows each Service on its own page

The Settings screen SHALL show the Emby, Audiobookshelf, Feeds, and Snapcast Services on their own pages, one page per Service under the Services heading. Each Service's page SHALL show the Service's state, an Enable toggle, and that Service's settings, and SHALL show no other Service's settings. Emby and Audiobookshelf setup SHALL collect the server URL and credential on their own pages, and SHALL validate and SHALL show progress and error there.

#### Scenario: Emby setup succeeds

- **GIVEN** Emby is Not configured
- **WHEN** the user submits a valid server URL, username, and password on the Emby page
- **THEN** the page shows the validation in progress, and then Emby as Ready

#### Scenario: Audiobookshelf setup fails

- **WHEN** the user submits an Audiobookshelf API key that the server rejects on the Audiobookshelf page
- **THEN** the page shows the setup error and the previous Audiobookshelf setup is unchanged

### Requirement: The screen opens at Services when nothing is set up

At start, when no enabled Remote Service is configured and the Feeds Service is disabled or has no subscriptions, the GUI Client SHALL open the Settings screen at the Services group's first page (Emby).

#### Scenario: First start

- **GIVEN** no enabled Remote Service is configured and Feeds has no subscriptions
- **WHEN** the GUI Client attaches to the Owner process
- **THEN** the Settings screen is open at the Emby Service's page

### Requirement: Feeds manages the feed subscriptions

The Feeds page SHALL list the feed subscriptions and SHALL let the user add, edit, and remove one. An add SHALL fetch and validate the feed before it saves, and SHALL show that it is in progress. An add that holds no name SHALL take the feed's own title. An edit SHALL change only the name and the kind. A remove SHALL ask for confirmation.

#### Scenario: Adding a feed

- **WHEN** the user adds a feed URL that serves valid entries
- **THEN** the page shows the add in progress, and then the new subscription in the list

#### Scenario: Adding an invalid feed

- **WHEN** the user adds a URL that serves no valid entries
- **THEN** no subscription is saved and the GUI shows the TUI's add-failure notice

#### Scenario: Removing a feed asks first

- **WHEN** the user removes a subscription
- **THEN** the confirmation modal asks before the subscription is removed

### Requirement: Playlists offers the TUI's playlist actions

The Playlists screen SHALL list the saved Emby playlists and SHALL let the user open a playlist to its items, play, shuffle, or add a playlist or one item, rename and delete a playlist, and refresh, with the same effects as the TUI's Playlists sidebar. A play that replaces a populated queue SHALL ask as the TUI's does. A delete SHALL ask for confirmation.

#### Scenario: Playing a playlist

- **WHEN** the user plays a playlist
- **THEN** the queue is replaced with the playlist's playable items, without a confirmation prompt

#### Scenario: Renaming a playlist

- **WHEN** the user renames a playlist and confirms the new name
- **THEN** the playlist has the new name on the server and in the list

#### Scenario: Adding one item

- **GIVEN** a playlist is open
- **WHEN** the user adds one of its items
- **THEN** that item is appended to the queue and the screen stays open

### Requirement: Every Settings action is reachable from the keyboard

Every action on the Settings screen SHALL have a key path: moving through the sidebar and the content, opening a section, changing a setting, submitting and cancelling a form, and starting and cancelling a capture. No action SHALL be available only by pointer.

#### Scenario: Toggling by key

- **GIVEN** the content of the Queue section holds the keyboard
- **WHEN** the user moves to a toggle and presses its activation key
- **THEN** the toggle changes

## ADDED Requirements

### Requirement: The sidebar groups the Service pages under Services

The sidebar SHALL paint Services as a non-selectable group heading over the four Service pages — Emby, Audiobookshelf, Feeds, and Snapcast — which SHALL paint as child entries indented beneath it; the Feeds and Snapcast pages SHALL NOT also appear as top-level entries. Selecting a Service child entry SHALL show that Service's page.

#### Scenario: Selecting a Service page

- **GIVEN** the Settings screen shows Emby
- **WHEN** the user selects Emby beneath the Services heading in the sidebar
- **THEN** the content shows the Emby Service's page

### Requirement: Each Service has its own page under Services

The Settings screen SHALL provide one page per Service underneath the Services heading: the Emby and Audiobookshelf pages SHALL carry the connection settings (server URL and credential form with Save, Cancel, Test, and Clear), the Feeds page SHALL carry the feed subscription management, and the Snapcast page SHALL carry the Snapcast setup, play-here preference, and Snapclient settings. Each page SHALL carry only its own Service's settings.

#### Scenario: Opening the Emby page

- **GIVEN** the Settings screen shows Emby
- **WHEN** the user selects Emby in the sidebar
- **THEN** the content shows the Emby page with its connection form
- **THEN** no other Service's form is shown

#### Scenario: The Feeds page manages subscriptions

- **GIVEN** the Settings screen shows the Feeds Service's page
- **WHEN** the user adds a feed URL that serves valid entries
- **THEN** the page shows the add in progress, and then the new subscription in the list

#### Scenario: The Snapcast page shows the Snapcast settings

- **GIVEN** Snapcast has a saved setup
- **WHEN** the user selects Snapcast under the Services heading in the sidebar
- **THEN** the content shows the Snapcast page with the saved host and port

### Requirement: The setup fields show the saved values

Each connection page's fields SHALL show the saved setup: the server URL and the saved account name in their fields, and a saved password or API key as an obscured stand-in that says an empty field keeps it — the credential's value itself never leaves the core. Saving with the secret field empty SHALL keep the saved credential and validate it; saving a changed server URL or Emby account name SHALL demand the password again.

#### Scenario: The saved values fill the Emby page

- **GIVEN** Emby has a saved setup with the account name the server reported
- **WHEN** the user opens the Emby page
- **THEN** the server URL and username fields show the saved values
- **THEN** the password field shows an obscured stand-in for the saved credential and stays empty

#### Scenario: Saving keeps the saved credential

- **GIVEN** the Emby page shows its saved setup with the password field left empty
- **WHEN** the user presses Save
- **THEN** the saved credential is revalidated and kept, and the saved setup is unchanged

#### Scenario: A changed connection demands the password

- **GIVEN** the Emby page shows its saved setup
- **WHEN** the user changes the server URL and presses Save with the password field left empty
- **THEN** the password field shows its required error and nothing is saved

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

### Requirement: The Snapcast list is its own screen

The Snapcast list — the Snapserver's groups, Snapclients, and streams with their controls — SHALL be its own screen, not a Settings section, and the Snapcast Service's page SHALL carry no list. The screen SHALL take the Library panel's slot, with the Queue still visible. The top bar's Snapcast icon SHALL open the screen on a right-click, and close it on a second right-click, and SHALL keep its quick connect on a left-click.

#### Scenario: Right-clicking the Snapcast icon

- **GIVEN** a Library destination shows
- **WHEN** the user right-clicks the Snapcast icon in the top bar
- **THEN** the Snapcast screen replaces the Library panel and the Queue stays visible

#### Scenario: Left-clicking the Snapcast icon

- **GIVEN** Snapcast has a saved setup and is enabled
- **WHEN** the user left-clicks the Snapcast icon in the top bar
- **THEN** this machine's Snapclient connection toggles and the Snapcast screen does not open

### Requirement: The Snapcast icon shows a tooltip

The top bar's Snapcast icon SHALL show a tooltip 300 ms after the pointer rests on it, which names the two functions: left-click connects to the Snapserver and right-click opens the Snapcast screen. The tooltip SHALL hide when the pointer leaves the icon.

#### Scenario: Hovering the icon

- **WHEN** the pointer rests on the Snapcast icon for 300 ms
- **THEN** the tooltip names both functions

### Requirement: The settings panes share one width

Every Settings section's content SHALL paint in one column of the same width, centered in the content area, whatever the section's card count.

#### Scenario: The Feeds page

- **GIVEN** the Feeds page shows one subscriptions card
- **WHEN** the page paints
- **THEN** its card has the width of the Emby page's card

### Requirement: Every Settings page paints through the shared Settings shapes

Every Settings page SHALL paint through one page container, and every Service's page SHALL paint through one Service-page card whose order is fixed: the Enable row, then the Service's settings or its disabled view, then its actions. The setup forms SHALL share one setup well, the disabled pages one disabled view, the form fields one field builder, and the pick controls one menu-entry builder. No page SHALL paint its own container, card layout, or form chrome.

#### Scenario: The Feeds page has the Emby page's card shape

- **GIVEN** Feeds and Emby are enabled
- **WHEN** the user opens the Feeds page and then the Emby page
- **THEN** each page's card paints the Enable row first and no card title

#### Scenario: A disabled page has the shared disabled view

- **GIVEN** Feeds and Snapcast are disabled
- **WHEN** the user opens each page
- **THEN** each page paints the same disabled notice over its saved values as read-only boxes

### Requirement: Required fields are marked

Each Settings form field SHALL be required or optional by one rule, and that rule SHALL drive both its mark and its check. A required field SHALL paint a required mark beside its label. A credential field that is required only while nothing is saved SHALL paint no mark while the saved credential still applies.

#### Scenario: A required field shows its mark

- **WHEN** the user opens the Emby page with Emby enabled
- **THEN** the Server URL and Username fields show the required mark

#### Scenario: A saved credential is not required

- **GIVEN** Emby has a saved setup and the page shows it unchanged
- **WHEN** the page paints
- **THEN** the Password field shows no required mark

### Requirement: A submit checks the required fields

A submit (Save, Test, or Add) with an empty required field SHALL send nothing, SHALL paint that field's error under it, and SHALL move the cursor to the first refused field. The error SHALL clear at the field's next keystroke. The Emby, Audiobookshelf, Snapcast setup, and Feed forms SHALL all use this one check.

#### Scenario: Saving with an empty required field

- **GIVEN** the Audiobookshelf page's Server URL field is empty
- **WHEN** the user presses Save
- **THEN** the Server URL field shows "Server URL is required" under it
- **THEN** nothing is sent and the cursor rests on the Server URL field

#### Scenario: Typing clears the error

- **GIVEN** the Server URL field shows its required error
- **WHEN** the user types into the Server URL field
- **THEN** the field's error clears

#### Scenario: Adding a feed with no URL

- **GIVEN** the Feeds page's add form is open with an empty URL
- **WHEN** the user presses Add
- **THEN** the URL field shows its required error and the form stays open

## REMOVED Requirements

### Requirement: Sessions lists and selects the playback targets

**Reason**: The header's playback-target chooser already lists and selects the playback targets; the Sessions section duplicated it.

**Migration**: Use the header's playback-target chooser.
