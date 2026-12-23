# owner-actions Specification

## Purpose
Lets the user run an action of the running Owner process from a CLI flag of `mbv`, through the same
path the Tray uses, and defines how the Owner process opens a GUI window for an action.

## Related

- [ADR 0004: Tray Observer And Non-Takeover Commands](../../../docs/adr/0004-tray-observer-and-non-takeover-commands.md)
- [ADR 0044: The Owner Runs From Its Own Program](../../../docs/adr/0044-the-owner-runs-from-its-own-program.md)
- [Owner action](../../../CONTEXT.md#owner-action)
- [Owner process](../../../CONTEXT.md#owner-process)
- [Local process](../../../CONTEXT.md#local-process)
- [Tray](../../../CONTEXT.md#tray)
- [Stay-alive](../../../CONTEXT.md#stay-alive)
- [Client](../../../CONTEXT.md#client)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [gui-pin-window](../gui-pin-window/spec.md)
- [local-daemon-tray](../local-daemon-tray/spec.md)

## Requirements

### Requirement: Each Owner action has exactly one CLI flag

Each Owner action SHALL have exactly one `mbv` CLI flag: `--swap-panel` for Pin and Unpin, `--open`
for Open, and `--toggle` for the hide and show of the pinned window. Starting `mbv` with an Owner
action flag SHALL run that action only: that `mbv` process SHALL open no window. Other arguments on
the same command line SHALL be ignored.

#### Scenario: An Owner action flag opens no window of its own

- **WHEN** an Owner process runs and the user runs `mbv --swap-panel`
- **THEN** that `mbv` process SHALL open no window and SHALL exit

### Requirement: The CLI asks the running Owner process and reports acceptance

`mbv` with an Owner action flag SHALL send the action to this machine's Owner process and exit 0
once the Owner accepts it. It SHALL exit 1 with a message when no Owner process runs, when the Owner
refuses the action, or when the Owner does not support Owner actions or does not support that action.
The message SHALL go to stderr when standard input is a terminal, and otherwise to a desktop
notification. It SHALL never start an Owner process and SHALL NOT wait for the action's later outcome.

#### Scenario: No Owner process

- **WHEN** no Owner process runs and the user runs `mbv --swap-panel` in a shell
- **THEN** stderr SHALL say that no mbv is running
- **THEN** mbv SHALL exit 1 and no Owner process SHALL start

#### Scenario: Owner refuses

- **WHEN** the Owner process refuses the action
- **THEN** the message SHALL give the Owner's reason and mbv SHALL exit 1

#### Scenario: Owner too old

- **WHEN** the running Owner process does not support Owner actions
- **THEN** the message SHALL tell the user to restart mbv, mbv SHALL exit 1, and the Owner SHALL
  receive no action

#### Scenario: Owner does not support this action

- **WHEN** the running Owner process supports Owner actions but predates `--open`, and the user
  runs `mbv --open`
- **THEN** the message SHALL tell the user to restart mbv, and mbv SHALL exit 1

### Requirement: An Owner action request is not a Client

The connection that carries an Owner action SHALL NOT count as a Client. It SHALL be admitted while
Stay-alive is off and a Client is attached. It SHALL never be the target of a Pin, SHALL NOT
keep the Owner process running, and SHALL carry no command other than the Owner action. It SHALL
be accepted only from this machine and never over TCP.

#### Scenario: Stay-alive off with a Client attached

- **WHEN** `stay_alive` is false, one Client is attached, and the user runs `mbv --swap-panel`
- **THEN** the Owner process SHALL accept the action
- **THEN** the attached Client SHALL NOT be refused or disconnected by the request itself

#### Scenario: Over TCP

- **WHEN** a peer connects over TCP and asks to run an Owner action
- **THEN** the Owner process SHALL refuse the connection and run nothing

### Requirement: The Tray and the CLI run the same Owner action

A Tray item that has an Owner action SHALL run it through the same Owner process path as that
action's CLI flag, with the same behavior. The Tray SHALL NOT start an `mbv` process to do so. An
Owner action flag SHALL work whether or not the Tray is shown.

#### Scenario: Pin from either trigger

- **WHEN** the same Clients are attached and the user chooses **Pin** in the Tray, or runs
  `mbv --swap-panel`
- **THEN** the Owner process SHALL pick the same direction and target window in both cases

### Requirement: Open shows a GUI window

Open SHALL bring the attached GUI window forward and start no program while one is attached. With no
GUI window attached, Open SHALL start the `mbv` program as a new Client window. Open SHALL end no
Client. The started GUI Client SHALL present the launch token in its Hello, so its attach completes
the launch.

#### Scenario: Open with no Client attached

- **WHEN** no Client is attached and the user chooses **Open**
- **THEN** the Owner process SHALL start the `mbv` program
- **THEN** the new GUI Client SHALL attach, playback SHALL be unaffected, and no timeout
  notification SHALL be sent

#### Scenario: Open while a GUI window is attached

- **WHEN** a GUI window is attached and the user runs `mbv --open`
- **THEN** the attached window SHALL come forward and no program SHALL start

### Requirement: One window launch runs at a time

Open and the GUI window launch for **Pin** SHALL share one launch slot: only one of them SHALL run at
a time, and a second request SHALL be refused with the reason that mbv is already opening. If the new
Client cannot be started, exits with a failure before it attaches, or does not attach within
10 seconds, the Owner process SHALL send a desktop notification that names the reason.

#### Scenario: A launch is already running

- **WHEN** a GUI window launch is in progress and the user runs `mbv --swap-panel` with no GUI
  window attached
- **THEN** no second process SHALL start
- **THEN** the CLI SHALL say mbv is already opening and exit 1

#### Scenario: The window never attaches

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
- **THEN** the Owner SHALL start a pinned GUI Client from the build the Owner runs
- **THEN** no "could not start" notification SHALL be sent

#### Scenario: Binary file removed while the Owner runs

- **WHEN** `/usr/bin/mbv` is deleted after the Owner started, nothing replaces it, and the user chooses
  **Open** with no GUI window attached
- **THEN** the Owner SHALL start a GUI Client that runs the same build as the Owner process

#### Scenario: No GUI program beside the Owner program

- **WHEN** no `mbv` program sat beside `mbv-owner` when the Owner started, and the user chooses **Pin**
  or **Open** with no GUI window attached
- **THEN** the Owner SHALL start no Client, SHALL leave any attached Client in place, and SHALL send a
  desktop notification that names the missing program
