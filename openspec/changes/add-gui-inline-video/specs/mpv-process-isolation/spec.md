# Spec Delta

## MODIFIED Requirements

### Requirement: mpv SHALL run in a child process of the Player owner

The Player owner SHALL run mpv as a child process and control it over mpv's IPC socket. The Player owner SHALL NOT load the mpv library into its own address space. A Playback run on the window video route is the one exception to the child process: an mpv core in the route's GUI process serves it, and the Player owner controls that core over its IPC socket in the same way.

#### Scenario: Playback run starts

- **WHEN** the Player owner starts a playback run that is not on the window video route
- **THEN** one `mpv` child process SHALL serve that run, and the run SHALL control it through the IPC socket

#### Scenario: Playback run starts on the window video route

- **WHEN** the Player owner starts a playback run on the window video route
- **THEN** one new mpv core in the route's GUI process SHALL serve that run, the run SHALL control it through that core's IPC socket, and no `mpv` child process SHALL start

#### Scenario: Playback run ends

- **WHEN** a playback run ends, for any reason
- **THEN** its `mpv` child process SHALL exit, or its mpv core in the GUI process SHALL end, and the Player owner SHALL NOT leave it running

#### Scenario: Owner process exits

- **WHEN** the Owner process exits while a playback run is active
- **THEN** its `mpv` child process SHALL NOT outlive the Owner process

#### Scenario: The Owner process never loads mpv

- **WHEN** the Player owner runs on the window video route
- **THEN** the mpv library SHALL be loaded only into the GUI process, never into the Owner process

### Requirement: An mpv fault SHALL end only the run that it belongs to

When the `mpv` child process exits or crashes during a run, and the Player owner did not request the exit, the Player owner SHALL end that run with an error. The Owner process, the canonical queue, and every connected Client SHALL stay up. When the IPC socket of a run on the window video route closes and the Player owner did not request it, the Player owner SHALL end that run as a stop with the last observed position, and SHALL NOT report an error.

#### Scenario: mpv crashes during playback

- **WHEN** the `mpv` child process crashes while a run plays an item
- **THEN** the run SHALL stop and report an error, with the position that the Player owner last observed
- **AND** the Owner process and its Clients SHALL keep running

#### Scenario: The next run after a crash

- **WHEN** a run ended because its `mpv` child process crashed, and the user starts playback again
- **THEN** the Player owner SHALL start a new `mpv` child process and play normally

#### Scenario: Stop requested by the Player owner

- **WHEN** the Player owner asks mpv to quit and the child process exits
- **THEN** the run SHALL end as a normal stop, not as an mpv fault

#### Scenario: The route's window goes away during a run

- **WHEN** the IPC socket of a run on the window video route closes with no quit from the Player owner
- **THEN** the run SHALL end as a stop with the position that the Player owner last observed, with no error and no advance
- **AND** the Owner process and its Clients SHALL keep running
