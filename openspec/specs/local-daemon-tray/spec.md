# local-daemon-tray Specification

## Purpose
Defines the Tray of the local Owner process: when it shows, which playback and window controls it offers, and what its icon does.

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
- **THEN** the daemon SHALL perform a graceful shutdown, persisting its state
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
- **THEN** a termination signal SHALL stop it gracefully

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

### Requirement: The Tray icon toggles the pinned window

A left click on the Tray icon SHALL ask the Owner process to toggle the pinned window: hide it
when it is shown, and show it when it is hidden. The request SHALL be the same one `mbv --toggle`
sends. With no pinned window attached, the click SHALL do nothing. The Tray SHALL start no process to
do this, and playback SHALL continue across the hide and the show.

#### Scenario: Hide the window from the Tray

- **WHEN** a pinned window is attached and shown, and the user left-clicks the Tray icon
- **THEN** the window hides, its process keeps running, and playback continues

#### Scenario: Show the window from the Tray

- **WHEN** a pinned window is attached and hidden, and the user left-clicks the Tray icon
- **THEN** the window shows at the Queue view's width

#### Scenario: No pinned window

- **WHEN** no pinned window is attached and the user left-clicks the Tray icon
- **THEN** nothing happens and no window opens

### Requirement: The Tray offers a Show/Hide item

The Tray menu SHALL show a Show/Hide item while a pinned surface is attached: a GUI
window that reports itself pinned. The item SHALL send the same panel
toggle request the Tray icon's left click sends, and no other request. The Tray SHALL start no
process for the item. With no pinned surface attached, the menu SHALL NOT show the item.

The item's label SHALL follow the pinned surface the Owner process reports. For a pinned GUI window,
the label SHALL read **Show** while the window reports its panel hidden and **Hide** while it reports
the panel shown. The label SHALL update after each panel toggle, from any source.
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

#### Scenario: Hidden state ends with the window

- **WHEN** a pinned GUI window that reported itself hidden detaches, and a new GUI window then
  reports itself pinned
- **THEN** the menu SHALL show **Hide**, because the new window starts shown

#### Scenario: No pinned surface attached

- **WHEN** the user opens the Tray menu while no pinned surface is attached
- **THEN** the menu SHALL NOT show **Show** or **Hide**

### Requirement: The Tray offers one Pin or Unpin item

The Tray SHALL show exactly one pin item: **Unpin** while a GUI window that reported itself pinned is
attached to the Owner process, otherwise **Pin**. The label SHALL reflect the attached Clients each
time the menu opens. Only Clients attached over the local transport SHALL count.

#### Scenario: Pinned window attached

- **WHEN** the user opens the Tray menu while a GUI window that reported itself pinned is attached
- **THEN** the menu SHALL show **Unpin** and no **Pin** item

#### Scenario: No pinned window attached

- **WHEN** the user opens the Tray menu while no pinned GUI window is attached
- **THEN** the menu SHALL show **Pin** and no **Unpin** item

### Requirement: The Tray offers Open while no Client is attached

The Tray SHALL show an **Open** item only while no local Client is attached to the Owner process.
Owner-action and admin connections and Clients attached over TCP SHALL NOT count as attached
Clients. The item SHALL reflect the attached Clients each time the menu opens. With no Client
attached, the menu SHALL list **Open** directly above **Pin**.

#### Scenario: No Client attached

- **WHEN** Stay-alive keeps the Owner process running with no Client attached and the user opens
  the Tray menu
- **THEN** the menu SHALL show **Open** directly above **Pin**, and no **Unpin** item

#### Scenario: A Client is attached

- **WHEN** a GUI window, pinned or not, is attached and the user opens the Tray menu
- **THEN** the menu SHALL NOT show **Open**

#### Scenario: Only a TCP Client is attached

- **WHEN** a Client is attached over TCP only and the user opens the Tray menu
- **THEN** the menu SHALL show **Open**
