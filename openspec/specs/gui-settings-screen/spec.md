# gui-settings-screen Specification

## Purpose

The GUI Client's one Settings screen: the window arrangement that replaces the player and Library panels while it is open, its sidebar sections, and the settings, per-Service pages, feed subscriptions, and key bindings it presents, and the Playlists screen it shares its window slot with.

## Related

- [ADR 0037: The GUI Settings Screen Owns Its Interaction State](../../../docs/adr/0037-gui-settings-screen-owns-its-interaction-state.md)
- [ADR 0038: The GUI Window Receives Change-Driven Sections](../../../docs/adr/0038-gui-window-receives-change-driven-sections.md)
- [ADR 0039: The GUI Client Renders With Dioxus Native on Blitz](../../../docs/adr/0039-gui-client-renders-with-dioxus-native-on-blitz.md)
- [ADR 0052: The Owner Holds the Output Worker](../../../docs/adr/0052-the-owner-holds-the-output-worker.md)
- [Service](../../../CONTEXT.md#service)
- [Remote Service](../../../CONTEXT.md#remote-service)
- [Subsonic Service](../../../CONTEXT.md#subsonic-service)
- [Library layout](../../../CONTEXT.md#library-layout)
- [Snapcast Service](../../../CONTEXT.md#snapcast-service)
- [Service setup](../../../CONTEXT.md#service-setup)
- [Services view](../../../CONTEXT.md#services-view)
- [Service state](../../../CONTEXT.md#service-state)
- [Service credential](../../../CONTEXT.md#service-credential)
- [Snapcast screen](../../../CONTEXT.md#snapcast-screen)
- [Snapclient](../../../CONTEXT.md#snapclient)
- [Play here](../../../CONTEXT.md#play-here)
- [Snapclient player](../../../CONTEXT.md#snapclient-player)
- [Owner process](../../../CONTEXT.md#owner-process)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Client core](../../../CONTEXT.md#client-core)
- [Attach](../../../CONTEXT.md#attach)
- [Breakpoint class](../../../CONTEXT.md#breakpoint-class)
- [Panel](../../../CONTEXT.md#panel)
- [Pinned window](../../../CONTEXT.md#pinned-window)
- [Library panel](../../../CONTEXT.md#library-panel)
- [Aggregate destination](../../../CONTEXT.md#aggregate-destination)
- [Settings screen](../../../CONTEXT.md#settings-screen)
- [Output priority](../../../CONTEXT.md#output-priority)
- [List drag](../../../CONTEXT.md#list-drag)
- [Insertion position](../../../CONTEXT.md#insertion-position)
- [Status bar panel](../../../CONTEXT.md#status-bar-panel)
- [Keyboard Router](../../../CONTEXT.md#keyboard-router)
- [Global chord](../../../CONTEXT.md#global-chord)
- [FeedSubscription](../../../CONTEXT.md#feedsubscription)
- [FeedKind](../../../CONTEXT.md#feedkind)
- [Consume](../../../CONTEXT.md#consume)
- [Filesystem Service](../../../CONTEXT.md#filesystem-service)
- [configurable-keybinds](../configurable-keybinds/spec.md)
- [feed-subscriptions](../feed-subscriptions/spec.md)
- [gui-library-icons](../gui-library-icons/spec.md)
- [gui-pin-window](../gui-pin-window/spec.md)
- [gui-snapcast-screen](../gui-snapcast-screen/spec.md)
- [gui-toasts](../gui-toasts/spec.md)
- [service-enablement](../service-enablement/spec.md)
- [service-management](../service-management/spec.md)
- [snapcast-snapclient](../snapcast-snapclient/spec.md)
- [subsonic-music-library](../subsonic-music-library/spec.md)
- [window-video-route](../window-video-route/spec.md)
- [output-priority](../output-priority/spec.md)
- [38 A repeated GUI shape has one mechanics owner](../../../docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md)
- [opds-service](../opds-service/spec.md)
- [filesystem-service](../filesystem-service/spec.md)

## Requirements

### Requirement: The Settings screen replaces the two panels while it is open

While the Settings screen is open, the GUI Client SHALL show the Settings sidebar at the left window edge and the selected section's content to the right of the sidebar. The player panel, the queue, and the Library panel SHALL NOT show. Playback SHALL continue, and closing the screen SHALL show the two panels as they were before it opened.

#### Scenario: Opening hides the player and the Library

- **GIVEN** the window shows the Queue panel beside the Library panel and an item plays
- **WHEN** the user opens the Settings screen
- **THEN** the window shows the Settings sidebar and the section content, and no player panel, queue, or Library panel
- **AND** the item keeps playing

#### Scenario: The sidebar stays at the left window edge

- **GIVEN** the window shows the Queue panel at the left window edge
- **WHEN** the user opens the Settings screen
- **THEN** the Settings sidebar starts at the left window edge
- **AND** the section content is to the right of the sidebar

#### Scenario: Closing restores the panels

- **GIVEN** the Library showed a destination with a picked item and the Queue panel had Panel focus before the Settings screen opened
- **WHEN** the user closes the Settings screen
- **THEN** the Library shows the same destination and picked item, and the Queue panel has Panel focus

### Requirement: The Settings screen fills the window

While the Settings screen is open, the sidebar SHALL take one fixed width that does not follow the Queue column's width, and the section content SHALL take the rest of the window's width and height. Outside Mini, no part of the window SHALL stay empty beside the content.

#### Scenario: A dragged Queue width does not move the sidebar

- **GIVEN** the user dragged the Queue column wider
- **WHEN** the Settings screen opens
- **THEN** the sidebar has the same width it has with the default Queue column

#### Scenario: The content takes the remaining width

- **GIVEN** a window wider than the Mini threshold
- **WHEN** the Settings screen opens
- **THEN** the content spans from the sidebar's edge to the window's right edge

### Requirement: Every Settings request reaches the Client core

Every request that the Settings screen sends SHALL reach the Client core. No permission layer SHALL stand between the window and the Client core, so no Settings action is refused before the core sees it.

#### Scenario: A sidebar press reaches the core

- **WHEN** the user presses a sidebar entry
- **THEN** the core receives the section request, and the next frame shows that section

### Requirement: Every Settings control works by pointer

A pointer press on any Settings control (sidebar entries, rows, marks, routes, Service and form controls, feed, playlist, Keys, and target controls) SHALL have the same effect as the keyboard path to it, and SHALL move the keyboard position to it. A control that can act SHALL show hover feedback. A control that cannot act SHALL show as unavailable, and a press on it SHALL do nothing.

#### Scenario: A press on a toggle

- **WHEN** the user presses the Consume audio row in the Queue section
- **THEN** the setting changes as Enter on that row changes it, and the content cursor rests on the row

#### Scenario: A press starts a capture

- **WHEN** the user presses an action's chord in Keys
- **THEN** a capture starts for that action, as the keyboard path starts it

#### Scenario: A press on an unavailable control

- **WHEN** the user presses a control that shows as unavailable
- **THEN** nothing is sent and nothing changes

#### Scenario: A press does not act behind the screen

- **GIVEN** the Settings screen is open
- **WHEN** the user presses where a queue row painted before the screen opened
- **THEN** no queue action runs

### Requirement: The Settings screen shows the toasts

While the Settings screen is open, its status line SHALL NOT show the prefix-armed state. The Settings screen's status line SHALL show no toast: toasts show as floating cards over the screen (`gui-toasts`).

#### Scenario: A refusal notice shows on the screen

- **GIVEN** the Settings screen is open
- **WHEN** a setting change is refused with a notice
- **THEN** the notice shows as a floating card over the Settings screen
- **AND** the Settings screen's status line does not show it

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

### Requirement: A Settings control in the top bar opens the screen

The Library top bar SHALL show a Settings control to the right of the Search field. A press on it SHALL open the Settings screen at Services, as the `settings_open` action does.

#### Scenario: The cog opens Settings

- **GIVEN** the Library panel shows and the Settings screen is closed
- **WHEN** the user presses the Settings control in the top bar
- **THEN** the Settings screen opens at Services

### Requirement: A Back control in the sidebar closes the screen

The Settings sidebar SHALL show a Back control above its section list. A press on it SHALL close the Settings screen and restore the panels as they were, as Esc from the sidebar does.

#### Scenario: Back returns to the panels

- **GIVEN** the Settings screen is open
- **WHEN** the user presses Back
- **THEN** the screen closes and the Queue and Library panels show as they were before it opened

### Requirement: The pointer is the primary path

The Settings screen SHALL be fully usable by pointer alone: opening, moving between sections, every setting and action, and leaving. Every pointer path SHALL also have a key path.

#### Scenario: A round trip by pointer

- **WHEN** the user presses the top bar's Settings control, presses a section, changes a setting, and presses Back
- **THEN** each step takes effect, and no key press was needed

### Requirement: Esc closes the screen from the sidebar

Esc SHALL close the Settings screen while the sidebar holds the keyboard. While the section content holds the keyboard, Esc SHALL first cancel the open edit, capture, or Feed form, or leave a focused setup field with its typed value kept, and otherwise return the keyboard to the sidebar.

#### Scenario: Esc from the content returns to the sidebar

- **GIVEN** the Settings screen is open, the content holds the keyboard, and no edit is open
- **WHEN** the user presses Esc
- **THEN** the sidebar holds the keyboard and the screen stays open

#### Scenario: Esc from the sidebar closes the screen

- **GIVEN** the sidebar holds the keyboard
- **WHEN** the user presses Esc
- **THEN** the Settings screen closes

### Requirement: The screen opens at Services when nothing is set up

At start, when no enabled Remote Service is configured, the Feeds Service is disabled or has no subscriptions, and the Filesystem Service is disabled or has no folder, the GUI Client SHALL open the Settings screen at the Services group's first page (Emby).

#### Scenario: First start

- **GIVEN** no enabled Remote Service is configured, Feeds has no subscriptions, and Filesystem has no folder
- **WHEN** the GUI Client attaches to the Owner process
- **THEN** the Settings screen is open at the Emby Service's page

### Requirement: A narrow window shows the sidebar or the content

Below the Mini threshold the GUI Client SHALL show only one of the sidebar and the section content. Opening a section SHALL show its content, and Esc from the content SHALL show the sidebar. The section shown SHALL NOT change when the window crosses the threshold.

#### Scenario: Mini shows the content of the opened section

- **GIVEN** the window is below the Mini threshold and the sidebar shows
- **WHEN** the user opens the Playback section
- **THEN** only the Playback content shows

#### Scenario: A resize keeps the section

- **GIVEN** the window is wide and the screen shows the Queue section
- **WHEN** the window shrinks below the Mini threshold
- **THEN** the screen still has the Queue section selected

### Requirement: Settings with no effect on the GUI are hidden

The Settings screen SHALL NOT show a setting that has no effect on the GUI Client: the image protocol and mouse support. It SHALL NOT show the Log out entry. The hidden settings SHALL keep their stored values. The Panel section SHALL show Side, Reserve space, the four gutters, Accent, Accent color, and Accent width, which apply to the pinned GUI window by `gui-pin-window`. A change to one of them while the window is not pinned SHALL be saved and used at the next pin.

#### Scenario: Display shows only the settings with an effect

- **WHEN** the user opens the Display section
- **THEN** it shows the system notifications setting and no image protocol or mouse support setting

#### Scenario: The Panel section shows the pinned window settings

- **WHEN** the user opens the Panel section
- **THEN** it shows Side, Reserve space, the four gutters, Accent, Accent color, and Accent width

#### Scenario: A Panel change while not pinned

- **GIVEN** the GUI window is not pinned
- **WHEN** the user changes Side to left
- **THEN** the value is saved, the window does not change, and the next pin docks at the left edge

### Requirement: A setting change applies and is saved at once

Changing a shown setting SHALL apply it through the Client core, which owns the setting's effect, its refusal rules, and its save to the configuration. The section SHALL show the new value on the next frame.

#### Scenario: A toggle is saved

- **WHEN** the user turns on the Consume audio setting in the Queue section
- **THEN** the setting shows on and is saved to the configuration

#### Scenario: A refused toggle stays unchanged

- **GIVEN** Stay alive is on
- **WHEN** the user turns off the systray icon setting
- **THEN** the setting stays as it was and the GUI shows the Client core's refusal notice

### Requirement: Value settings are picked from their list

Subtitle mode, Subtitle language, and Audio language SHALL each show their current value and SHALL open the list of their values when pressed or activated. Picking a value SHALL set that value directly, and SHALL save it. The mode list SHALL be the subtitle modes the Client core offers. A language list SHALL be Any followed by My languages.

#### Scenario: Picking a subtitle language

- **GIVEN** My languages holds English and Chinese and the subtitle language is English
- **WHEN** the user opens Subtitle language and picks Chinese
- **THEN** the subtitle language is Chinese, the player uses it, and the setting is saved

#### Scenario: Closing the list picks nothing

- **GIVEN** the Subtitle mode list is open
- **WHEN** the user presses Esc or presses outside the list
- **THEN** the list closes and the mode is unchanged

### Requirement: The section content has a title and grouped settings

The section content SHALL show the section's name as its title and SHALL group the section's settings into one or more cards. A setting that is on or off SHALL show as a switch. Each Service SHALL have its own card, which shows the Service's state, its actions, and its setup form when that form is open.

#### Scenario: A Service's setup form opens in its card

- **GIVEN** Audiobookshelf is Not configured
- **WHEN** the user presses its setup action
- **THEN** the setup form opens inside the Audiobookshelf card

### Requirement: Choice-list settings are edited in place

The Hidden libraries, Feed view libraries, and My languages settings SHALL each show their choices as a list the user marks in the section content. Applying the marks SHALL save them and apply them at once.

#### Scenario: Hiding a library

- **WHEN** the user marks a library in Hidden libraries and applies
- **THEN** the library is saved as hidden and leaves the Library panel's destinations

### Requirement: Library routes are edited in the Library section

The Library section SHALL list the routable libraries with each one's assigned device and SHALL let the user assign one device or clear the route. A device with no direct-connect endpoint SHALL show as not routable and SHALL NOT be assignable by pointer or key. The route SHALL be saved and take effect at once.

#### Scenario: Assigning a route

- **WHEN** the user assigns a routable device to a library
- **THEN** the route is saved and playback of that library goes to the device

#### Scenario: Selecting a library lists its devices

- **GIVEN** the Library section shows the routable libraries
- **WHEN** the user selects a library in the routes list
- **THEN** the section lists that library's candidate devices

#### Scenario: A device with no endpoint

- **GIVEN** a library's candidate devices include one with no direct-connect endpoint
- **WHEN** the user presses that device or presses Enter on it
- **THEN** the device shows as not routable, no command is sent, and no route is saved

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

### Requirement: Secrets never return to the window

A typed password or API key SHALL go to the Client core only when the user submits it. No frame SHALL carry a password, an API key, or a Service credential back to the window.

#### Scenario: A failed setup does not echo the password

- **WHEN** an Emby setup fails
- **THEN** the frame carries the server URL and no password, and a failure toast reports the error

### Requirement: Feeds manages the feed subscriptions

The Feeds page SHALL list the feed subscriptions and SHALL let the user add, edit, and remove one. An add SHALL fetch and validate the feed before it saves, and SHALL show that it is in progress. An add that holds no name SHALL take the feed's own title. An edit SHALL change only the name and the kind. A remove SHALL ask for confirmation.

#### Scenario: Adding a feed

- **WHEN** the user adds a feed URL that serves valid entries
- **THEN** the page shows the add in progress, and then the new subscription in the list

#### Scenario: Adding an invalid feed

- **WHEN** the user adds a URL that serves no valid entries
- **THEN** no subscription is saved and the GUI shows the add-failure notice

#### Scenario: Removing a feed asks first

- **WHEN** the user removes a subscription
- **THEN** the confirmation modal asks before the subscription is removed

### Requirement: Keys lists the bindings that act in the GUI

The Keys section SHALL list the configurable actions that have an effect in the GUI Client, grouped by the shared section vocabulary, with each action's effective router chords and its prefix-namespace chord where one is assigned, and SHALL show the configured prefix chord. It SHALL mark each action whose binding differs from its declared default.

#### Scenario: An overridden action is marked

- **GIVEN** `[keys]` binds `toggle_play_pause` to another chord
- **WHEN** the user opens Keys
- **THEN** the action shows that chord and is marked as changed from its default

#### Scenario: An action with no effect is not listed

- **WHEN** the user opens Keys
- **THEN** no action that has no effect in the GUI Client is listed

### Requirement: Keys captures a new chord

The user SHALL be able to start a capture on an action's router chord, its prefix-namespace chord, or the prefix chord. During a capture the next key press SHALL become the candidate chord, and no other GUI or core key handling SHALL act on it. Esc SHALL cancel the capture. A key that the chord grammar cannot name SHALL be refused.

#### Scenario: Capturing a chord

- **GIVEN** a capture is active on `next_track`
- **WHEN** the user presses Ctrl+Right
- **THEN** Ctrl+Right becomes the candidate chord for `next_track`, and no next-track or other action runs

#### Scenario: Esc cancels a capture

- **GIVEN** a capture is active
- **WHEN** the user presses Esc
- **THEN** the capture ends and the binding is unchanged

### Requirement: Keys refuses a colliding or reserved chord

A candidate chord SHALL be checked against every rule that the configuration load applies. A candidate that another action already fires on, that collides with the prefix chord or a prefix-namespace chord, or that is reserved SHALL be refused, and the refusal SHALL name the rule and any other action involved. A refused candidate SHALL change nothing.

#### Scenario: A collision names the other action

- **GIVEN** `stop` fires on its default chord
- **WHEN** the user captures that chord for `toggle_mute`
- **THEN** the edit is refused, the refusal names `stop`, and both bindings are unchanged

#### Scenario: A reserved chord is refused

- **WHEN** the user captures a reserved chord for an action
- **THEN** the edit is refused as reserved and nothing changes

### Requirement: A valid key edit is saved and acts at once

A valid candidate SHALL be saved to `[keys]` at once and SHALL fire its action in the GUI Client from the next key press. The user SHALL be able to reset an action to its declared default, and to clear a prefix-namespace chord or the prefix chord.

#### Scenario: A rebind fires at once

- **WHEN** the user rebinds `toggle_play_pause` to a free chord
- **THEN** that chord plays and pauses on the next press, and `[keys]` holds it

#### Scenario: Reset to default

- **GIVEN** `seek_forward` has an override
- **WHEN** the user resets `seek_forward`
- **THEN** it fires on its declared default chords and `[keys]` holds no override for it

### Requirement: Playlists offers the playlist actions

The Playlists screen SHALL list the saved Emby playlists and SHALL let the user open a playlist to its items, play, shuffle, or add a playlist or one item, rename and delete a playlist, and refresh. A play that replaces a populated queue SHALL run without a confirmation prompt. A delete SHALL ask for confirmation.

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

### Requirement: Reset UI State resets the GUI's presentation

The Actions section SHALL offer Reset UI State. In the GUI Client it SHALL return the Library to Home with no kept collection or picked item, reset the Queue panel's cursor, marks, scroll, and collapse and fold toggles, reset the panel widths, clear the GUI's saved launch location and widths, and close the Settings screen. It SHALL NOT change media, settings, key bindings, Service setup, queue contents, or playback.

#### Scenario: Reset returns to Home

- **GIVEN** the Library showed a Music collection with a picked album and the Queue panel was collapsed
- **WHEN** the user runs Reset UI State
- **THEN** the screen closes, the Library shows Home with no pick, the Queue panel is expanded, and the queue and playback are unchanged

#### Scenario: The next launch starts from defaults

- **GIVEN** the user ran Reset UI State
- **WHEN** the GUI Client starts again before any other change
- **THEN** it starts at Home with default panel widths

### Requirement: Every Settings action is reachable from the keyboard

Every action on the Settings screen SHALL have a key path: moving through the sidebar and the content, opening a section, changing a setting, submitting and cancelling a form, and starting and cancelling a capture. No action SHALL be available only by pointer.

#### Scenario: Toggling by key

- **GIVEN** the content of the Queue section holds the keyboard
- **WHEN** the user moves to a toggle and presses its activation key
- **THEN** the toggle changes

### Requirement: Global keys keep working behind the screen

While the Settings screen is open and no text field or capture holds the keyboard, a key that the screen does not take SHALL reach the Client core's keyboard router, so playback and global actions keep their chords. A key that acts on the queue or the Library panel SHALL NOT act while the screen is open.

#### Scenario: Space pauses behind the screen

- **GIVEN** the Settings screen is open, an item plays, and the sidebar holds the keyboard
- **WHEN** the user presses Space
- **THEN** playback pauses

#### Scenario: A queue key does nothing

- **GIVEN** the Settings screen is open and the queue held Panel focus before it opened
- **WHEN** the user presses the clear-queue chord
- **THEN** no clear-queue prompt opens

### Requirement: The window content holds the screen's interaction state

The Settings screen's cursor, keyboard position, scroll, form drafts, choice marks before apply, and capture state SHALL live in the window content. The Client core SHALL hold whether the screen is open, the selected section, the section's data, and the actions. A section update from the Client core SHALL NOT reset the window content's state for that section.

#### Scenario: A section update keeps a draft

- **GIVEN** the Settings screen shows the Feeds page with a half-typed URL
- **WHEN** an update of the Feeds page arrives from the Client core
- **THEN** the screen shows the Feeds page with the half-typed URL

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

### Requirement: The setup fields show the saved values

Each connection page's fields SHALL show the saved server URL and account name. A saved password or API key SHALL paint as the mask every password field paints, a fixed run of discs over an empty value: no text SHALL say a credential is saved, no stand-in characters SHALL be its value, and the credential never leaves the core. Saving with the secret field empty SHALL keep and validate the saved credential; a changed server URL or Emby account name SHALL demand the password again.

#### Scenario: The saved values fill the Emby page

- **GIVEN** Emby has a saved setup with the account name the server reported
- **WHEN** the user opens the Emby page
- **THEN** the server URL and username fields show the saved values
- **THEN** the password field paints the mask over an empty value

#### Scenario: Typing into a field over a saved credential

- **GIVEN** the Subsonic page shows a saved credential
- **WHEN** the user clicks into the password field and types a password that starts with an asterisk
- **THEN** the field holds exactly the typed characters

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

A submit (Save, Test, or Add) with an empty required field SHALL send nothing, SHALL paint that field's error under it, and SHALL move the cursor to the first refused field. The error SHALL clear at the field's next keystroke. The Emby, Audiobookshelf, Subsonic, Snapcast setup, and Feed forms SHALL all use this one check.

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

### Requirement: The setup forms behave as one form

The Emby, Audiobookshelf, Subsonic, and Snapcast setup forms SHALL follow one set of form rules: Save, Test, Remove, the required check, the secret field, and the progress and result toasts. A form SHALL differ from another only in its fields. Save and Test SHALL read the typed values by the same rule, so a Test that passes predicts the Save of the same values.

#### Scenario: Test and Save read the same password

- **GIVEN** the Subsonic page holds a password with a space at its end
- **WHEN** the user presses Test and then Save
- **THEN** the Test and the Save send the same password value

#### Scenario: The same rule on every page

- **GIVEN** the Audiobookshelf page and the Subsonic page each hold an empty required field
- **WHEN** the user presses Save on each page
- **THEN** each page refuses the Save in the same way

### Requirement: A setup form saves only with its one Save

Every field and pick of a setup form SHALL change only the form until the user presses Save. Save SHALL send every field and check the connection with the server. A check that succeeds SHALL save every sent value, and the form SHALL then show the saved values. A check that fails SHALL save nothing, and the form SHALL keep every typed value. Save and Test SHALL be available whenever no attempt runs. A setup form SHALL have no Cancel button.

#### Scenario: A pick saves nothing by itself

- **GIVEN** the Snapcast page shows its saved setup
- **WHEN** the user picks a Snapclient mixer
- **THEN** nothing is saved

#### Scenario: One Save saves every value

- **GIVEN** the user typed a Snapclient host and picked a Snapclient mixer
- **WHEN** the user presses Save and the connection check succeeds
- **THEN** one durable save carries the new host and the new mixer

#### Scenario: A failed check saves nothing

- **GIVEN** the user picked a Snapclient mixer and the Snapserver does not answer
- **WHEN** the user presses Save
- **THEN** nothing is saved and the form still shows the picked mixer

#### Scenario: No Cancel in the footer

- **WHEN** the user opens the Emby page
- **THEN** the setup form's footer shows Remove, Test, and Save, and no Cancel

### Requirement: A typed secret is kept until the attempt answers

A Save or Test SHALL keep the typed password or API key in the form until the attempt ends. A Save that succeeds SHALL clear it. A Save or Test that fails SHALL keep it, and Save SHALL stay available, so the user can correct one field and try again without typing the secret again.

#### Scenario: A failed Save keeps the password

- **GIVEN** the user typed a server URL with a typing error and a password on the Subsonic page
- **WHEN** the user presses Save and the validation fails
- **THEN** the password field still holds the typed password
- **THEN** after the user corrects the server URL, Save is available and sends the kept password

#### Scenario: A successful Save clears the password

- **WHEN** a Save on the Emby page succeeds
- **THEN** the password field paints the mask again, over an empty value

### Requirement: Test is available before the first Save

Test SHALL be available whether or not a setup is saved, and the required check SHALL apply to it as to Save. A Test SHALL save nothing. Save SHALL never need a Test first.

#### Scenario: Testing a first setup

- **GIVEN** Subsonic is Not configured
- **WHEN** the user types a server URL, username, and password and presses Test
- **THEN** a toast shows the test result and nothing is saved

#### Scenario: Save with no Test

- **GIVEN** Subsonic is Not configured
- **WHEN** the user types a server URL, username, and password and presses Save without a Test
- **THEN** the Save runs

#### Scenario: Test with an empty required field

- **GIVEN** Subsonic is Not configured and the password field is empty
- **WHEN** the user presses Test
- **THEN** the required check refuses the Test and sends nothing

### Requirement: Setup progress and results are toasts

While a Save or Test runs, its progress SHALL show as a neutral toast. The success or failure of a Save or Test SHALL show as a toast. The form SHALL show neither a status line nor a result line.

#### Scenario: A Save in progress

- **WHEN** the user presses Save on the Subsonic page
- **THEN** a neutral toast names the attempt and the form shows no status line

#### Scenario: A Save that succeeds

- **WHEN** a Save on the Audiobookshelf page succeeds
- **THEN** a success toast shows and the form shows no result line

#### Scenario: A Save that fails

- **WHEN** a Save on the Emby page fails its validation
- **THEN** a failure toast shows and the form shows no result line

### Requirement: Esc in a setup field keeps the typed values

Esc in a setup field SHALL return the keyboard to the page and SHALL keep every typed value. The setup forms SHALL show the saved setup again when the Settings screen opens.

#### Scenario: Esc after typing

- **GIVEN** the user typed a new server URL and a password on the Emby page
- **WHEN** the user presses Esc
- **THEN** the page holds the keyboard and both fields keep the typed values

### Requirement: Remove asks before it changes the form

The setup form's destructive action SHALL remove the saved setup and SHALL be separate from Save and Test. It SHALL leave the form's fields unchanged until the user confirms the removal. A cancelled confirmation SHALL leave the form as it was.

#### Scenario: Cancelling a removal

- **GIVEN** the Subsonic page shows its saved setup
- **WHEN** the user starts the removal and cancels the confirmation
- **THEN** the fields show the saved setup and the setup is unchanged

#### Scenario: Confirming a removal

- **WHEN** the user starts the removal on the Emby page and confirms it
- **THEN** the setup is removed and the fields are empty

### Requirement: A secret field can show its typed text

Each password or API-key field SHALL have a control that shows or hides the typed text. The control SHALL have a key path, as every Settings action does. The field SHALL start hidden and SHALL return to hidden when the form shows the saved values again.

#### Scenario: Showing the typed password

- **GIVEN** the user typed a password on the Emby page
- **WHEN** the user activates the field's show control
- **THEN** the field shows the typed text, and a second activation hides it

### Requirement: Video-in-window is not shown in the Settings screen

The Settings screen's `Mpv` section SHALL NOT show a `Video in window` row. The `[mpv] video_in_window` setting SHALL remain persisted in configuration and SHALL be toggled from the Queue header bar instead.

#### Scenario: Opening the Mpv settings section

- **WHEN** the user opens the `Mpv` section of the Settings screen
- **THEN** no `Video in window` row is shown

### Requirement: The Playback section shows the Output priority card

The Playback section SHALL show the Output priority card after its other cards. The card's content and edits SHALL be the ones `output-priority` defines. A row drag in the card SHALL use the same preview, insertion position, and cancel rules as a Queue row drag.

#### Scenario: Opening the Playback section

- **WHEN** the user opens the Playback section
- **THEN** the Output priority card shows after the section's other cards

#### Scenario: Cancelling a drag in the card

- **GIVEN** the user drags the headset's row in the Output priority card
- **WHEN** the user presses Esc
- **THEN** the drag ends, and the ranking is unchanged and not saved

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
