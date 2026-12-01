## ADDED Requirements

### Requirement: The Tray icon toggles the pinned window

A left click on the Tray icon SHALL ask the Owner process to hide a shown pinned GUI window and to
show a hidden one. The Owner SHALL run it only while a pinned GUI window is attached; with no
pinned window the click SHALL do nothing. The Tray SHALL start no process to do this, and playback
SHALL continue across the hide and the show.

#### Scenario: Hide the pinned window from the Tray

- **WHEN** a pinned GUI window is attached and shown, and the user left-clicks the Tray icon
- **THEN** the window hides and playback continues

#### Scenario: Show the pinned window from the Tray

- **WHEN** a pinned GUI window is attached and hidden, and the user left-clicks the Tray icon
- **THEN** the window shows

#### Scenario: No pinned window

- **WHEN** no pinned GUI window is attached and the user left-clicks the Tray icon
- **THEN** nothing happens and no window opens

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
**Reason**: It describes the pinwin panel toggle: the same request `mbv-tui --toggle` sent, the
pinned-TUI-Client condition, and the panel-width and failure behavior of a pinwin panel. The merged
`add-gui-pin-window` behavior — the left click hides and shows the pinned GUI window — is restated
here because no synced spec carries it.
**Migration**: *The Tray icon toggles the pinned window*.
