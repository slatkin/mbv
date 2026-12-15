# mpv-process-isolation Specification

## Purpose

Keeps mpv in a child process of the Player owner, so a fault in mpv ends one playback run and not the Owner process, and memory that mpv holds returns to the operating system when the run ends.

## Related

- [ADR 0032: mpv runs in a child process](../../../docs/adr/0032-mpv-runs-in-a-child-process.md)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Playback run](../../../CONTEXT.md#playback-run)
- [Owner process](../../../CONTEXT.md#owner-process)
- [mpv child process](../../../CONTEXT.md#mpv-child-process)
- [Client](../../../CONTEXT.md#client)
- [playback-run-lifecycle](../playback-run-lifecycle/spec.md)
- [22 mpv child never outlives the Owner](../../../docs/invariants/22-mpv-child-never-outlives-the-owner.md)
- [35 mpv playlist drift resubmits the canonical queue](../../../docs/invariants/35-mpv-playlist-drift-resubmits-the-canonical-queue.md)

## Requirements

### Requirement: mpv SHALL run in a child process of the Player owner

On desktop and Linux server hosts, the Player owner SHALL run mpv as a child process over its IPC socket and SHALL NOT load `libmpv` in-process. On Android hosts, the Player owner SHALL connect over the same IPC socket to the in-process `libmpv` owned by the foreground service and stop playback without quitting that host when a run ends.

#### Scenario: Playback run starts

- **WHEN** the Player owner starts a playback run on a desktop or Linux server host
- **THEN** one `mpv` child process SHALL serve that run, and the run SHALL control it through the IPC socket

#### Scenario: Playback run ends

- **WHEN** a playback run ends, for any reason, on a desktop or Linux server host
- **THEN** its `mpv` child process SHALL exit, and the Player owner SHALL NOT leave it running

#### Scenario: Owner process exits

- **WHEN** the Owner process exits while a playback run is active on a desktop or Linux server host
- **THEN** its `mpv` child process SHALL NOT outlive the Owner process

#### Scenario: Playback run starts on Android

- **WHEN** the Player owner starts a playback run on an Android host
- **THEN** it SHALL connect to the IPC socket served by the Android foreground service's in-process `libmpv` instance without spawning a child process

#### Scenario: Playback run ends on Android

- **WHEN** a playback run ends on an Android host
- **THEN** the Player owner SHALL send `stop` over the IPC socket and close its IPC connection
- **AND** it SHALL NOT send `quit` to the in-process `libmpv` host, so later playback runs can reconnect to the same instance

### Requirement: An mpv fault SHALL end only the run that it belongs to

When the `mpv` child process exits or crashes during a run, and the Player owner did not request the exit, the Player owner SHALL end that run with an error. The Owner process, the canonical queue, and every connected Client SHALL stay up.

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

### Requirement: A missing mpv program SHALL be reported as a start error

When the `mpv` program cannot be started, the Player owner SHALL fail the run that needs it with an error that names the missing program. It SHALL NOT stop the Owner process.

#### Scenario: mpv is not installed

- **WHEN** playback starts on a host with no `mpv` program on the search path
- **THEN** the run SHALL fail with an error that says the `mpv` program was not found
- **AND** the Owner process SHALL keep running

### Requirement: Playback behavior SHALL NOT depend on the order of property-change events

The Player owner SHALL give the same playback outcome whether an observed property change arrives before or after a nearby non-property event.

#### Scenario: Property change lands on either side of a reconfiguration

- **WHEN** mpv delivers a property change before an event in one run and after it in another run, with the same media and commands
- **THEN** the playback state, the queue position, and the reports that the Player owner sends SHALL be the same in both runs

### Requirement: Shutdown SHALL be detected when mpv delivers no shutdown event

mpv does not send a shutdown event on its IPC socket when it quits. The Player owner SHALL treat the close of the IPC socket and the exit of the child process as shutdown, including a quit during a pending load.

#### Scenario: Quit while a load is pending

- **WHEN** the Player owner asks mpv to quit while a file load is pending, and mpv closes the socket with no end-file event
- **THEN** the run SHALL end as a normal stop and report the last known position
