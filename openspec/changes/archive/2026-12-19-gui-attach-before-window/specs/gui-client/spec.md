# Spec Delta

## ADDED Requirements

### Requirement: The GUI Client opens its window only after the attach completes

The GUI Client SHALL complete the Owner attach before it opens a window. When the attach cannot complete, the GUI Client SHALL open no window, SHALL report the reason, and SHALL exit with a failure status.

#### Scenario: The window opens after the attach

- **WHEN** the GUI Client starts and the attach completes
- **THEN** the window opens after the attach, not before it

#### Scenario: The configuration does not load

- **GIVEN** the configuration file does not parse
- **WHEN** the GUI Client starts
- **THEN** the GUI Client opens no window, starts no Owner process, and exits with a failure status
- **AND** it reports the parse error

#### Scenario: The Owner process does not start

- **GIVEN** no Owner process is running and the `mbv-owner` program does not start
- **WHEN** the GUI Client starts
- **THEN** the GUI Client opens no window and exits with a failure status
- **AND** it reports why the Owner process did not start

#### Scenario: The Owner process refuses connections

- **GIVEN** an Owner process holds the owner lock and accepts no connections
- **WHEN** the GUI Client starts
- **THEN** the GUI Client opens no window and exits with a failure status
- **AND** it reports the Owner process's PID and how to stop it

#### Scenario: The Owner process is shutting down

- **GIVEN** the running Owner process is shutting down
- **WHEN** the GUI Client starts
- **THEN** the GUI Client opens no window while it waits for that Owner process to exit
- **AND** when it exits within the wait, the GUI Client starts a new Owner process, attaches, and then opens the window
- **AND** when it is still running at the end of the wait, the GUI Client opens no window, reports that the Owner process is still shutting down, and exits with a failure status

#### Scenario: A failure is reported where the user can see it

- **WHEN** the attach fails and the GUI Client was started from a terminal
- **THEN** the reason goes to standard error
- **AND** when the GUI Client was started with no terminal, the reason goes to a desktop notification

## MODIFIED Requirements

### Requirement: The GUI Client attaches to the Owner process as a Client

The GUI Client SHALL be a Client of the Owner process under the same rules as a TUI Client. It SHALL find, start, and attach to the Owner process as a TUI Client does. It SHALL NOT hold the owner lock. It SHALL NOT become a Player owner. When the Owner process exits, the GUI Client SHALL follow `daemon-disconnect-handling`: an announced shutdown SHALL end the run, and an unannounced connection loss SHALL present the recovery dialog.

#### Scenario: No Owner process is running

- **WHEN** the GUI Client starts and no Owner process is running
- **THEN** the GUI Client starts the Owner process from the `mbv-owner` program and attaches to it

#### Scenario: A TUI Client and a GUI Client are attached at once

- **GIVEN** Stay-alive is enabled and a TUI Client is attached
- **WHEN** the GUI Client starts
- **THEN** it attaches alongside the TUI Client without displacing it
- **AND** both show the same Bound queue and playback state

#### Scenario: Stay-alive is disabled and a Client is attached

- **GIVEN** Stay-alive is disabled and a TUI Client is attached
- **WHEN** the GUI Client starts
- **THEN** the GUI Client opens no window and exits with a failure status
- **AND** it reports the same explanation a second TUI Client gets

#### Scenario: The Owner process is from a different build

- **GIVEN** a running Owner process whose wire identity differs from the GUI Client's
- **WHEN** the GUI Client starts
- **THEN** the GUI Client opens no window, leaves that Owner process running, and exits with a failure status
- **AND** it reports the attach failure

#### Scenario: Unannounced Owner loss presents the recovery dialog

- **GIVEN** the GUI Client is attached to the Owner process
- **WHEN** the connection closes with no announced shutdown
- **THEN** the window shows the recovery dialog with the last playing title, the daemon log path, and the Restart and resume, Restart, don't resume, and Quit choices, each on its key
- **AND** no other key and no press outside the dialog answers it, and the GUI Client does not exit on its own

### Requirement: A window that opens receives every section

When the window content mounts, it SHALL ask the Client core for its sections. The Client core SHALL answer with one update that carries every section that is present. Until that update arrives, the window SHALL paint no content.

#### Scenario: The window opens on an attached Owner

- **GIVEN** the Owner holds queue slots and the GUI launch location names a picked album
- **WHEN** the GUI Client window opens
- **THEN** the window asks for its sections once when it mounts
- **AND** the window paints the theme, the queue, the playback panel, the Library list, and the Hero as the core holds them

#### Scenario: The window mounts during the attach

- **GIVEN** the Owner attach waits for an Owner that shuts down
- **WHEN** the GUI Client starts
- **THEN** no window content mounts until the attach completes
- **AND** once it mounts, the window paints no content until its first update arrives

#### Scenario: A layout report changes nothing

- **WHEN** the window reports a layout that moves no list capacity and no region a section reads
- **THEN** the window receives no update
