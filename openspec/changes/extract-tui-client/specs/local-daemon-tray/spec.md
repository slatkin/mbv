## ADDED Requirements

### Requirement: The Tray pins and unpins the GUI window

The Tray SHALL show exactly one Pin and Unpin item: **Unpin** while a GUI window that reported itself pinned (`pinned-window`) is attached to the Owner process, otherwise **Pin**. Only Clients attached over the local transport SHALL count, and the label SHALL reflect the attached Clients each time the menu opens. Choosing **Unpin** SHALL unpin the most recently attached pinned GUI window. Choosing **Pin** SHALL pin the most recently attached unpinned GUI window. Each SHALL be one request on that window's Owner connection. With no GUI window attached, **Pin** SHALL start a GUI window that opens pinned (`mbv --pin`), under the launch rules of `owner-actions`. The Tray SHALL end no Client for Pin or Unpin.

#### Scenario: Tray Unpin with a pinned window attached

- **GIVEN** a pinned GUI window is attached to the Owner process
- **WHEN** the user opens the Tray menu
- **THEN** the menu shows **Unpin** and no **Pin** item
- **WHEN** the user chooses **Unpin**
- **THEN** the window opens as a normal window and stays attached to the same Owner connection

#### Scenario: Tray Pin with an unpinned window attached

- **GIVEN** a GUI window is attached to the Owner process and is not pinned
- **WHEN** the user chooses **Pin** in the Tray menu
- **THEN** the same window docks at the `[panel] side` edge

#### Scenario: Tray Pin with no window attached

- **GIVEN** no GUI window is attached
- **WHEN** the user chooses **Pin** in the Tray menu
- **THEN** the Owner process starts a GUI window that opens pinned, and nothing else changes

### Requirement: The Tray icon toggles the pinned window

A left click on the Tray icon SHALL ask the Owner process for the same toggle `mbv --toggle` sends (`pinned-launch`, *`mbv --toggle` hides and shows the pinned window*). With no pinned GUI window attached, the click SHALL do nothing. The Tray SHALL start no process to do this, and playback SHALL continue across the hide and the show.

#### Scenario: Toggle from the Tray

- **WHEN** a pinned GUI window is attached and the user left-clicks the Tray icon
- **THEN** the window hides or shows as it does for `mbv --toggle`

#### Scenario: No pinned window

- **WHEN** no pinned GUI window is attached and the user left-clicks the Tray icon
- **THEN** nothing happens and no process starts

### Requirement: The Tray offers a Show/Hide item for the pinned window

The Tray menu SHALL show a Show/Hide item while a GUI window that reports itself pinned is attached. The item SHALL send the same toggle request the Tray icon's left click sends, and no other request. The Tray SHALL start no process for the item. With no pinned GUI window attached, the menu SHALL NOT show the item.

The label SHALL read **Show** while the window reports its panel hidden and **Hide** while it reports the panel shown. The label SHALL update after each toggle, from any source. A pinned window's hidden state SHALL reset to shown when that window detaches.

#### Scenario: Pinned window shown

- **WHEN** the user opens the Tray menu while a GUI window that reported itself pinned and shown is attached
- **THEN** the menu SHALL show **Hide**, and choosing it SHALL ask the Owner process to toggle the pinned window, as a left click does

#### Scenario: Pinned window hidden

- **WHEN** the user opens the Tray menu while a GUI window that reported itself pinned and hidden is attached
- **THEN** the menu SHALL show **Show**, and choosing it SHALL ask the Owner process to toggle the pinned window, as a left click does

#### Scenario: Toggle from a key

- **WHEN** a pinned GUI window is hidden by `mbv --toggle` while the Tray menu shows **Hide**
- **THEN** the Tray SHALL show **Show** after the window reports the new state

#### Scenario: Hidden state ends with the window

- **WHEN** a pinned GUI window that reported itself hidden detaches, and a new GUI window then reports itself pinned
- **THEN** the menu SHALL show **Hide**, because the new window starts shown

#### Scenario: No pinned window attached

- **WHEN** the user opens the Tray menu while no pinned GUI window is attached
- **THEN** the menu SHALL NOT show **Show** or **Hide**

## MODIFIED Requirements

### Requirement: The tray controls the daemon's playback
The tray SHALL show the daemon's current playback state and SHALL offer transport controls and a
quit action that act on the daemon's Player.

#### Scenario: Transport control from the tray
- **WHEN** the user selects a transport action from the tray while media is playing
- **THEN** the daemon's Player SHALL perform that action
- **THEN** every attached client SHALL reflect the resulting state

#### Scenario: Quit from the tray
- **WHEN** the user selects quit from the tray
- **THEN** the daemon SHALL perform a coordinated shutdown as `daemon-lifecycle` defines it,
  persisting its state
- **THEN** attached clients SHALL be notified of the deliberate shutdown

### Requirement: A missing tray is not an error

When no tray can be shown — no desktop session, no status-icon host, or the tray not enabled —
the local daemon SHALL continue running normally without it. mbv SHALL NOT warn the user on the
terminal, on either the daemon or the client side.

#### Scenario: Headless host

- **WHEN** a local daemon starts over SSH or on a bare terminal with no desktop session
- **THEN** the daemon SHALL run and play normally with no tray
- **THEN** no warning about the missing tray SHALL be printed to any terminal
- **THEN** the condition SHALL be recorded in the daemon's log only

#### Scenario: Tray icon disabled in configuration

- **WHEN** stay-alive is disabled and "Show systray icon" is off
- **THEN** the local daemon SHALL NOT attempt to start a tray and SHALL run normally

#### Scenario: Stopping a daemon with no tray

- **WHEN** the user needs to stop a local daemon that has no tray and no attached client
- **THEN** ending the `mbv-owner` process SHALL stop it, persisting its state

## REMOVED Requirements

### Requirement: The Tray icon toggles the pinned panel
**Reason**: It toggles the TUI's pinwin panel with the request `mbv-tui --toggle` sends. That panel leaves with the TUI.
**Migration**: *The Tray icon toggles the pinned window*.
