# local-daemon-tray Specification

## Purpose
TBD - created by archiving change retire-pty-relay-for-local-daemon-stay-alive. Update Purpose after archive.

## Related

- [ADR 0004: Tray Observer And Non-Takeover Commands](../../../docs/adr/0004-tray-observer-and-non-takeover-commands.md)
- [ADR 0044: The Owner Runs From Its Own Program](../../../docs/adr/0044-the-owner-runs-from-its-own-program.md)
- [Tray](../../../CONTEXT.md#tray)
- [Owner action](../../../CONTEXT.md#owner-action)
- [Local process](../../../CONTEXT.md#local-process)
- [Pinned window](../../../CONTEXT.md#pinned-window)
- [Pinned surface](../../../CONTEXT.md#pinned-surface)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Owner process](../../../CONTEXT.md#owner-process)
- [Stay-alive](../../../CONTEXT.md#stay-alive)
- [Client](../../../CONTEXT.md#client)
- [mbvd](../../../CONTEXT.md#mbvd)
- [pin-swap](../pin-swap/spec.md)
- [gui-pin-window](../gui-pin-window/spec.md)
- [owner-actions](../owner-actions/spec.md)

## Requirements

### Requirement: The tray controls the daemon's playback
The tray SHALL show the daemon's current playback state and SHALL offer transport controls and a
quit action that act on the daemon's Player.

#### Scenario: Transport control from the tray
- **WHEN** the user selects a transport action from the tray while media is playing
- **THEN** the daemon's Player SHALL perform that action
- **THEN** every attached client SHALL reflect the resulting state

#### Scenario: Quit from the tray
- **WHEN** the user selects quit from the tray
- **THEN** the daemon SHALL perform the same graceful shutdown as `mbv -q`, persisting its state
- **THEN** attached clients SHALL be notified of the deliberate shutdown

### Requirement: The packaged system daemon has no tray
`mbvd` SHALL NOT start a tray. It runs as a system service without a user desktop session, so its
tray-ready hook SHALL remain a no-op.

#### Scenario: mbvd starts
- **WHEN** `mbvd` starts as a system service
- **THEN** it SHALL NOT attempt to register a tray icon
- **THEN** its playback behavior SHALL be unaffected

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
- **THEN** `mbv -q` SHALL stop it

### Requirement: The tray belongs to the local Owner process

The tray SHALL be owned by the local daemon, which SHALL start it through the daemon runtime's
tray hook. The tray SHALL be shown exactly while it is enabled: when stay-alive is enabled, or when
the "Show systray icon" setting is on. Stay-alive SHALL force the tray on without changing the
stored "Show systray icon" preference. When either setting changes while the daemon runs, the
daemon SHALL start or remove the tray to match, without a restart. No client SHALL start a tray.
While enabled, the tray SHALL remain present whether or not any client is attached.

#### Scenario: Daemon starts

- **WHEN** a local daemon starts with stay-alive enabled and a desktop session available
- **THEN** the daemon SHALL start the tray as part of its own startup, whatever "Show systray
  icon" is set to

#### Scenario: Daemon starts with stay-alive disabled and the tray icon enabled

- **WHEN** a local daemon starts with stay-alive disabled, "Show systray icon" on, and a desktop
  session available
- **THEN** the daemon SHALL start the tray

#### Scenario: Stay-alive disabled

- **WHEN** a local daemon starts with stay-alive disabled and "Show systray icon" off
- **THEN** no tray SHALL be started

#### Scenario: Stay-alive turned on during the session

- **WHEN** no tray is shown and the user turns stay-alive on
- **THEN** the daemon SHALL start the tray without restarting

#### Scenario: Stay-alive turned off during the session

- **WHEN** the tray is shown, "Show systray icon" is off, and the user turns stay-alive off
- **THEN** the daemon SHALL remove the tray without restarting
- **THEN** the stored "Show systray icon" preference SHALL still be off

#### Scenario: All clients exit

- **WHEN** every client exits while the local daemon keeps playing with the tray shown
- **THEN** the tray SHALL remain present and usable

#### Scenario: A client is running

- **WHEN** a client is attached to a local daemon
- **THEN** the client SHALL NOT start a tray of its own

### Requirement: The tray setting shows whether the tray is enabled

The settings overlay's "Show systray icon" row SHALL display whether the tray is enabled, not only
the stored preference. While stay-alive is enabled, the row SHALL read as on, and toggling it SHALL
change nothing and SHALL show a toast saying the tray stays on while stay-alive is on. While
stay-alive is disabled, the row SHALL show and toggle the stored preference. The setting SHALL
default to off.

#### Scenario: Row while stay-alive is on

- **WHEN** stay-alive is enabled and the stored "Show systray icon" preference is off
- **THEN** the row SHALL read as on

#### Scenario: Toggle refused while stay-alive is on

- **WHEN** stay-alive is enabled and the user toggles "Show systray icon"
- **THEN** the stored preference SHALL NOT change
- **THEN** a toast SHALL say the tray stays on while stay-alive is on

#### Scenario: Toggle while stay-alive is off

- **WHEN** stay-alive is disabled and the user toggles "Show systray icon" on
- **THEN** the stored preference SHALL become on and the daemon SHALL start the tray

#### Scenario: Fresh configuration

- **WHEN** the configuration does not set "Show systray icon"
- **THEN** the preference SHALL be off

### Requirement: The Tray icon toggles the pinned panel

A left click on the Tray icon SHALL ask the Owner process to toggle the pinned panel: hide it
when it is shown, and show it when it is hidden. The request SHALL be the same one `mbv-tui --toggle`
sends. The Owner SHALL run it only while a pinned Client is attached; with no pinned Client the
click SHALL do nothing. The Tray SHALL start no process to do this, and playback SHALL continue
across the hide and the show.

#### Scenario: Hide the panel from the Tray

- **WHEN** a pinned Client is attached, the panel is shown, and the user left-clicks the Tray icon
- **THEN** the panel hides, the TUI in it keeps running, and playback continues

#### Scenario: Show the panel from the Tray

- **WHEN** a pinned Client is attached, the panel is hidden, and the user left-clicks the Tray icon
- **THEN** the panel shows at the width it had

#### Scenario: No pinned panel

- **WHEN** no pinned Client is attached and the user left-clicks the Tray icon
- **THEN** nothing happens and no panel opens

#### Scenario: The request fails

- **WHEN** the panel request fails
- **THEN** a desktop notification names the reason

### Requirement: The Tray offers a Show/Hide item

The Tray menu SHALL show a Show/Hide item while a pinned surface is attached: a pinned GUI
window that reports itself pinned, or a TUI in a pinned panel. The item SHALL send the same panel
toggle request the Tray icon's left click sends, and no other request. The Tray SHALL start no
process for the item. With no pinned surface attached, the menu SHALL NOT show the item.

The item's label SHALL follow the pinned surface the Owner process reports. For a pinned GUI window,
the label SHALL read **Show** while the window reports its panel hidden and **Hide** while it reports
the panel shown. For a pinned TUI panel, the label SHALL read **Show/Hide**, because the Owner process
has no hidden fact for a TUI panel. The label SHALL update after each panel toggle, from any source.
A pinned GUI window's hidden state SHALL reset to shown when that window detaches, and a Pin of a
hidden panel SHALL open the new window shown.

#### Scenario: Pinned GUI window shown

- **WHEN** the user opens the Tray menu while a GUI window that reported itself pinned and shown is
  attached
- **THEN** the menu SHALL show **Hide**, and choosing it SHALL ask the Owner process to toggle the
  pinned window, as a left click does

#### Scenario: Pinned GUI window hidden

- **WHEN** the user opens the Tray menu while a GUI window that reported itself pinned and hidden is
  attached
- **THEN** the menu SHALL show **Show**, and choosing it SHALL ask the Owner process to toggle the
  pinned window, as a left click does

#### Scenario: Toggle from another source

- **WHEN** a pinned GUI window is hidden by `mbv --toggle` while the Tray menu shows **Hide**
- **THEN** the Tray SHALL show **Show** after the window reports the new state, and the item SHALL
  send the same toggle request when chosen

#### Scenario: Pinned TUI panel attached

- **WHEN** the user opens the Tray menu while only a TUI in a pinned panel is attached
- **THEN** the menu SHALL show **Show/Hide**, and choosing it SHALL ask the Owner process to toggle
  the pinned panel, as a left click does

#### Scenario: Hidden state ends with the window

- **WHEN** a pinned GUI window that reported itself hidden detaches, and a new GUI window then
  reports itself pinned
- **THEN** the menu SHALL show **Hide**, because the new window starts shown

#### Scenario: No pinned surface attached

- **WHEN** the user opens the Tray menu while no pinned surface is attached
- **THEN** the menu SHALL NOT show **Show/Hide**, **Show**, or **Hide**
