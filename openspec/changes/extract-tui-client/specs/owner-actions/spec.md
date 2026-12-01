## ADDED Requirements

### Requirement: The Tray offers Open while no Client is attached

The Tray SHALL show an **Open** item only while no local Client is attached to the Owner process. Owner-action and admin connections and Clients attached over TCP SHALL NOT count as attached Clients. The item SHALL reflect the attached Clients each time the menu opens.

#### Scenario: No Client attached

- **WHEN** Stay-alive keeps the Owner process running with no Client attached and the user opens the Tray menu
- **THEN** the menu SHALL show **Open**

#### Scenario: A Client is attached

- **WHEN** one local Client is attached and the user opens the Tray menu
- **THEN** the menu SHALL NOT show **Open**

#### Scenario: Only a TCP Client is attached

- **WHEN** a Client is attached over TCP only and the user opens the Tray menu
- **THEN** the menu SHALL show **Open**

### Requirement: Open starts a GUI Client

Choosing **Open** SHALL start the `mbv` program, the GUI Client, as a new Client window with no terminal. Open SHALL end no Client. The Owner process SHALL run Open also when a Client is attached. The GUI Client SHALL present the launch token in its Hello, so its attach completes the Open launch.

#### Scenario: Open with no Client attached

- **WHEN** no Client is attached and the user chooses **Open**
- **THEN** mbv SHALL start the `mbv` program with no terminal
- **THEN** the new GUI Client SHALL attach, playback SHALL be unaffected, and no timeout notification SHALL be sent

#### Scenario: Open while a Client is attached

- **WHEN** one Client is attached and an Owner action asks the Owner process to open
- **THEN** a GUI Client window SHALL start
- **THEN** the first Client SHALL stay attached

### Requirement: Open runs one at a time and reports failure

Only one Open SHALL run at a time. If the new Client cannot be started, exits with a failure before it attaches, or does not attach within 10 seconds, the Owner process SHALL send a desktop notification that names the reason.

#### Scenario: Open while an Open runs

- **WHEN** an Open is in progress and the user chooses **Open**
- **THEN** no second process SHALL start

#### Scenario: Open never attaches

- **WHEN** the started GUI Client does not attach within 10 seconds
- **THEN** a desktop notification SHALL say that opening mbv timed out

### Requirement: Open starts the Owner's own build after its binary file changes

Open SHALL start the `mbv` program of the build that the Owner process itself runs, even after the installed `mbv` file or the installed `mbv-owner` file is replaced or removed. The Owner process SHALL keep hold of the `mbv` program file that sat beside `mbv-owner` when the Owner started, and SHALL launch the Client from that held file. A Client attaches only to an Owner of the same build, so a launch SHALL NOT start a different build.

#### Scenario: Binary file replaced while the Owner runs

- **WHEN** the Owner was started from `/usr/bin/mbv-owner`, `/usr/bin/mbv` is replaced by a newer build, and the user chooses **Open**
- **THEN** mbv SHALL start a GUI Client from the build the Owner runs
- **THEN** no "could not start" notification SHALL be sent

#### Scenario: Binary file removed while the Owner runs

- **WHEN** `/usr/bin/mbv` is deleted after the Owner started, nothing replaces it, and the user chooses **Open**
- **THEN** mbv SHALL start a GUI Client that runs the same build as the Owner process

#### Scenario: No Client program beside the Owner program

- **WHEN** no `mbv` program sat beside `mbv-owner` when the Owner started and the user chooses **Open**
- **THEN** the Owner SHALL start no Client, SHALL leave any attached Client in place, and SHALL send a desktop notification that names the missing program

## MODIFIED Requirements

### Requirement: An Owner action request is not a Client

The connection that carries an Owner action SHALL NOT count as a Client. It SHALL be admitted while Stay-alive is off and a Client is attached. It SHALL NOT keep the Owner process running, and SHALL carry no command other than the Owner action. It SHALL be accepted only from this machine and never over TCP. The Owner actions are Open, the Tray's Pin and Unpin of the GUI window (`swap-panel`), and the pinned-window toggle (`toggle-panel`) that `mbv --toggle` sends.

#### Scenario: Stay-alive off with a Client attached

- **WHEN** `stay_alive` is false, one Client is attached, and a local peer asks the Owner process to open
- **THEN** the Owner process SHALL accept the action
- **THEN** the attached Client SHALL NOT be refused or disconnected by the request itself

#### Scenario: Over TCP

- **WHEN** a peer connects over TCP and asks to run an Owner action
- **THEN** the Owner process SHALL refuse the connection and run nothing

## REMOVED Requirements

### Requirement: Each Owner action has exactly one CLI flag
**Reason**: The `mbv-tui` CLI, whose flags the `cli_flag`, `help`, `from_cli_flag`, and `ALL` helpers served, leaves this repository. `mbv` parses its own `--toggle` and `--pin` directly and uses no `OwnerAction` helper, so the helpers have no reader here.
**Migration**: None here. The TUI repository owns its flags and sends the action over the ctrl connection this capability still admits.

### Requirement: The CLI asks the running Owner process and reports acceptance
**Reason**: It describes the `mbv-tui` CLI, which leaves with the TUI.
**Migration**: None here. The TUI repository keeps its own CLI behavior at its pinned revision.

### Requirement: The Tray and the CLI run the same Owner action
**Reason**: This repository has no CLI. The Tray runs Open in the Owner process.
**Migration**: *Open starts a GUI Client* states the Tray's behavior.
