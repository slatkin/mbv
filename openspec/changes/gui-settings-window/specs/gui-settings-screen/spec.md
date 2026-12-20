# Spec Delta

## ADDED Requirements

### Requirement: The Settings screen opens in its own window

The GUI Client SHALL show the Settings screen in its own top-level window, the Settings window, and never in the main window. This SHALL apply to a normal and a pinned main window. While the Settings window is open, the main window SHALL keep its panels as they were. Playback SHALL continue. Closing the Settings window SHALL leave the main window as it was before Settings opened.

#### Scenario: Opening leaves the main window as it was

- **GIVEN** the main window shows the Queue panel beside the Library panel and an item plays
- **WHEN** the user opens the Settings screen
- **THEN** a Settings window opens and shows the Settings sidebar and the section content
- **AND** the main window still shows the Queue panel and the Library panel
- **AND** the main window's header does not change
- **AND** the item keeps playing

#### Scenario: A pinned window opens Settings in its own window

- **GIVEN** the main window is pinned and shows the Queue view
- **WHEN** the user opens the Settings screen
- **THEN** a Settings window opens, and the pinned window keeps its width and its Queue view

#### Scenario: Closing leaves the main window as it was

- **GIVEN** the Library showed a destination with a picked item and the Queue panel had Panel focus before the Settings screen opened
- **WHEN** the user closes the Settings window
- **THEN** the Library shows the same destination and picked item, and the Queue panel has Panel focus

### Requirement: The Settings window blocks the main window

While the Settings window is open, the main window SHALL take no pointer input and no key input. A press on the main window SHALL bring the Settings window to the front and SHALL change nothing in the main window. The main window SHALL look the same as it does without Settings open.

#### Scenario: A press on the main window

- **GIVEN** the Settings window is open
- **WHEN** the user presses a queue row in the main window
- **THEN** no queue action runs, the cursor does not move, and the Settings window comes to the front

#### Scenario: A key in the main window

- **GIVEN** the Settings window is open and the main window has the keyboard focus
- **WHEN** the user presses Space
- **THEN** the main window takes no action for the key

### Requirement: Confirm dialogs show in the Settings window

While the Settings window is open, a confirm dialog or the daemon-lost dialog SHALL show in the Settings window, and the main window SHALL show none. The user SHALL be able to answer it by pointer and by key in the Settings window.

#### Scenario: Removing a feed asks in the Settings window

- **GIVEN** the Settings window shows the Feeds section
- **WHEN** the user removes a feed
- **THEN** the confirm dialog shows in the Settings window, and the main window shows no dialog
- **AND** a press on Confirm in the Settings window removes the feed

### Requirement: The Settings window has a fixed size

The Settings window SHALL open at one fixed logical size, and the user SHALL NOT be able to resize it. When the output is smaller than that size, the window SHALL open at a size that fits the output.

#### Scenario: A resize is not possible

- **GIVEN** the Settings window is open
- **WHEN** the user drags an edge of the Settings window
- **THEN** the window keeps its size

#### Scenario: A small output

- **GIVEN** an output that is smaller than the fixed size
- **WHEN** the Settings window opens on it
- **THEN** the window fits inside the output

### Requirement: The Settings window has its own app identity

The Settings window SHALL carry a Wayland app id that is different from the main window's app id. Thus a compositor rule can match the Settings window alone. It SHALL carry its own window title.

#### Scenario: A compositor rule matches only Settings

- **GIVEN** a compositor rule that matches the Settings window's app id and floats it
- **WHEN** the user opens the Settings screen
- **THEN** the rule applies to the Settings window and not to the main window

### Requirement: The Settings window closes with the main window

The compositor's close of the Settings window SHALL close the Settings screen as Back does. When the main window closes, the Settings window SHALL close with it, and the GUI Client SHALL quit.

#### Scenario: The compositor closes Settings

- **GIVEN** the Settings window is open
- **WHEN** the user closes it through the compositor
- **THEN** the Settings screen closes and the main window takes input again

#### Scenario: The main window closes

- **GIVEN** the Settings window is open
- **WHEN** the main window closes
- **THEN** the Settings window closes and the GUI Client quits

## MODIFIED Requirements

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

- **GIVEN** the Settings window is open
- **WHEN** the user presses a queue row in the main window
- **THEN** no queue action runs

### Requirement: The Settings screen shows the toasts

While the Settings screen is open, its status line SHALL NOT show the prefix-armed state. The Settings screen's status line SHALL show no toast: toasts show as floating cards in the Settings window (`gui-toasts`).

#### Scenario: A refusal notice shows on the screen

- **GIVEN** the Settings screen is open
- **WHEN** a setting change is refused with a notice
- **THEN** the notice shows as a floating card in the Settings window
- **AND** the Settings screen's status line does not show it

### Requirement: A Back control in the sidebar closes the screen

The Settings sidebar SHALL show a Back control above its section list. A press on it SHALL close the Settings window and leave the main window as it was, as Esc from the sidebar does.

#### Scenario: Back returns to the panels

- **GIVEN** the Settings screen is open
- **WHEN** the user presses Back
- **THEN** the Settings window closes, and the main window shows the Queue and Library panels as they were before Settings opened

### Requirement: Global keys keep working behind the screen

While the Settings screen is open and no text field or capture holds the keyboard, a key in the Settings window that the screen does not take SHALL reach the Client core's keyboard router, so playback and global actions keep their chords. A key that acts on the queue or the Library panel SHALL NOT act while the screen is open.

#### Scenario: Space pauses behind the screen

- **GIVEN** the Settings window is open, an item plays, and the sidebar holds the keyboard
- **WHEN** the user presses Space
- **THEN** playback pauses

#### Scenario: A queue key does nothing

- **GIVEN** the Settings screen is open and the queue held Panel focus before it opened
- **WHEN** the user presses the clear-queue chord
- **THEN** no clear-queue prompt opens

## REMOVED Requirements

### Requirement: The Settings screen replaces the two panels while it is open

**Reason**: The Settings screen no longer shows in the main window. It opens in its own window, and the main window keeps its panels.
**Migration**: See *The Settings screen opens in its own window* and *The Settings window blocks the main window*.
