# pin-swap Specification

## Purpose
Lets the user pin the GUI window, unpin it, or open one from the Tray or `mbv-tui --swap-panel`,
while the Owner process keeps playing. A pinned window docks at a screen edge (gui-pin-window); no Client is
replaced by a Pin or an Unpin.

## Related

- [ADR 0004: Tray Observer And Non-Takeover Commands](../../../docs/adr/0004-tray-observer-and-non-takeover-commands.md)
- [ADR 0044: The Owner Runs From Its Own Program](../../../docs/adr/0044-the-owner-runs-from-its-own-program.md)
- [Stay-alive](../../../CONTEXT.md#stay-alive)
- [Owner program](../../../CONTEXT.md#owner-program)
- [Owner process](../../../CONTEXT.md#owner-process)
- [Client](../../../CONTEXT.md#client)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Tray](../../../CONTEXT.md#tray)
- [Owner action](../../../CONTEXT.md#owner-action)
- [Attach](../../../CONTEXT.md#attach)
- [Pinned window](../../../CONTEXT.md#pinned-window)
- [Pinned surface](../../../CONTEXT.md#pinned-surface)
- [gui-pin-window](../gui-pin-window/spec.md)
- [local-daemon-tray](../local-daemon-tray/spec.md)
- [pinned-launch](../pinned-launch/spec.md)

## Requirements

### Requirement: Pin pins the GUI window or opens one pinned

Choosing **Pin** SHALL pin the most recently attached unpinned GUI window, by one request on its Owner
connection. With no unpinned GUI window attached, **Pin** SHALL start a GUI window that opens pinned
(`mbv --pin`). Choosing **Pin** SHALL end no Client and SHALL start no `mbv-tui` process.

#### Scenario: Unpinned GUI window attached

- **WHEN** an unpinned GUI window and a terminal TUI Client are attached and the user chooses **Pin**
- **THEN** the GUI window SHALL pin
- **THEN** the terminal TUI Client SHALL stay attached

#### Scenario: A pinned TUI panel is attached

- **WHEN** a TUI in a pinned panel is attached with no GUI window and the user chooses **Pin**
- **THEN** a GUI window SHALL start pinned
- **THEN** the pinned TUI panel SHALL stay attached and receive no request

#### Scenario: No Client attached

- **WHEN** Stay-alive keeps the Owner process running with no Client attached and the user chooses
  **Pin**
- **THEN** a GUI window SHALL start pinned and nothing else SHALL change

### Requirement: The Tray offers one Pin swap action

The Tray SHALL show exactly one Pin swap item: **Unpin** while a pinned GUI window is attached to the
Owner process, otherwise **Pin**. A pinned GUI window is a window that reported itself pinned
(`pinned-window`, add-gui-pin-window design D13). A pinned TUI panel does not change this label;
it shows the Show/Hide item instead (local-daemon-tray). The label
SHALL reflect the attached Clients each time the menu opens. Only Clients attached over the local
transport SHALL count.

#### Scenario: Pinned GUI window attached

- **WHEN** the user opens the Tray menu while a GUI window that reported itself pinned is attached
- **THEN** the menu SHALL show **Unpin** and no **Pin** item

#### Scenario: Pinned TUI panel attached

- **WHEN** the user opens the Tray menu while only a TUI in a pinned panel is attached
- **THEN** the menu SHALL show **Pin** and no **Unpin** item

#### Scenario: No pinned GUI window attached

- **WHEN** the user opens the Tray menu while no pinned GUI window is attached
- **THEN** the menu SHALL show **Pin** and no **Unpin** item

### Requirement: `mbv-tui --swap-panel` runs the Pin swap

`mbv-tui --swap-panel` SHALL run the same action the Tray item runs at that moment: **Unpin** while a
pinned GUI window is attached, otherwise **Pin**. It SHALL work whether or not the Tray is shown. When
the Owner process refuses the request, the CLI SHALL report the reason and exit 1.

#### Scenario: Pin from a shell

- **WHEN** one unpinned GUI window is attached and the user runs `mbv-tui --swap-panel` in another
  terminal
- **THEN** the GUI window SHALL pin, and no `mbv-tui` process SHALL start
- **THEN** the CLI SHALL exit 0

#### Scenario: Launch already running

- **WHEN** a GUI window launch is in progress and the user runs `mbv-tui --swap-panel` with no GUI
  window attached
- **THEN** no second process SHALL start
- **THEN** the CLI SHALL say mbv is already opening and exit 1

### Requirement: Open starts a GUI Client

Choosing **Open** SHALL start the `mbv` program, the GUI Client, as a new Client window when no GUI window is attached. When a GUI window is attached, Open SHALL bring it forward and SHALL start no program. Open SHALL use no terminal: `[panel] terminal` and `TERMINAL` SHALL have no effect on it. Open SHALL end no Client. The GUI Client SHALL present the launch token in its Hello, so its attach completes the Open launch.

#### Scenario: Open with no Client attached

- **WHEN** no Client is attached and the user chooses **Open**
- **THEN** mbv SHALL start the `mbv` program with no terminal
- **THEN** the new GUI Client SHALL attach, playback SHALL be unaffected, and no timeout
  notification SHALL be sent

#### Scenario: Open while a Client is attached

- **WHEN** one unpinned Client that is not a GUI window is attached and the user runs `mbv-tui --open`
- **THEN** a GUI Client window SHALL start
- **THEN** the first Client SHALL stay attached

#### Scenario: Open while a GUI window is attached

- **WHEN** a GUI window is attached and Open runs
- **THEN** that window SHALL come forward
- **THEN** no `mbv` program SHALL start

#### Scenario: Pin after Open with no GUI window

- **WHEN** Open started a GUI Client, that window is no longer attached, and the user chooses **Pin**
- **THEN** mbv SHALL start `mbv --pin` and SHALL end no Client

### Requirement: Open shares the Pin swap launch rules

Open and the GUI window launch for **Pin** SHALL share one launch slot: only one of them SHALL run at
a time. If the new Client cannot be started, exits with a failure before it attaches, or does not
attach within 10 seconds, the Owner process SHALL send a desktop notification that names the reason.

#### Scenario: Open while a launch runs

- **WHEN** a window launch is in progress and the user chooses **Open**
- **THEN** no second process SHALL start

#### Scenario: Open never attaches

- **WHEN** the started GUI Client does not attach within 10 seconds
- **THEN** a desktop notification SHALL say that opening mbv timed out

### Requirement: Launches start the Owner's own build after its binary file changes

Open and the GUI window launch for **Pin** SHALL start the `mbv` program of the build that the Owner
process itself runs, even after the installed `mbv` file or the installed `mbv-owner` file is replaced
or removed. The Owner process SHALL keep hold of the `mbv` program file that sat beside `mbv-owner`
when the Owner started, and SHALL launch that build.

#### Scenario: Binary file replaced while the Owner runs

- **WHEN** the Owner was started from `/usr/bin/mbv-owner`, `/usr/bin/mbv` is replaced by a newer
  build, and the user chooses **Pin** with no GUI window attached
- **THEN** mbv SHALL start a pinned GUI Client from the build the Owner runs
- **THEN** no "could not start" notification SHALL be sent

#### Scenario: Binary file removed while the Owner runs

- **WHEN** `/usr/bin/mbv` is deleted after the Owner started, nothing replaces it, and the user chooses
  **Open**
- **THEN** mbv SHALL start a GUI Client that runs the same build as the Owner process

#### Scenario: No GUI program beside the Owner program

- **WHEN** no `mbv` program sat beside `mbv-owner` when the Owner started, and the user chooses **Pin**
  with no GUI window attached or **Open**
- **THEN** the Owner SHALL start no Client, SHALL leave any attached Client in place, and SHALL send a
  desktop notification that names the missing program

### Requirement: The Tray offers Open while no Client is attached

The Tray SHALL show an **Open** item only while no local Client is attached to the Owner process.
Owner-action and admin connections and Clients attached over TCP SHALL NOT count as attached
Clients. The item SHALL reflect the attached Clients each time the menu opens. With no Client
attached, the menu SHALL list **Open** directly above **Pin**.

#### Scenario: No Client attached

- **WHEN** Stay-alive keeps the Owner process running with no Client attached and the user opens
  the Tray menu
- **THEN** the menu SHALL show **Open** directly above **Pin**, and no **Unpin** item

#### Scenario: A terminal Client is attached

- **WHEN** one unpinned Client is attached and the user opens the Tray menu
- **THEN** the menu SHALL NOT show **Open**

#### Scenario: A pinned Client is attached

- **WHEN** one pinned Client is attached and the user opens the Tray menu
- **THEN** the menu SHALL NOT show **Open**

#### Scenario: Only a TCP Client is attached

- **WHEN** a Client is attached over TCP only and the user opens the Tray menu
- **THEN** the menu SHALL show **Open**
