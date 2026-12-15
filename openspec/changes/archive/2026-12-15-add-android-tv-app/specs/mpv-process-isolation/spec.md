# Spec Delta

## MODIFIED Requirements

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
