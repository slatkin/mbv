# packaged-daemon-service-runtime Specification

## Purpose
Defines packaged `mbvd` as a Service-independent Player owner whose core queue, control, and Feed behavior does not depend on any Remote Service.

## Related

- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [ADR 0019: Player Owners Resolve Service-Backed Playback](../../../docs/adr/0019-player-owners-resolve-service-playback.md)
- [ADR 0048: Packaged mbvd Takes Service Credentials From Its Queue](../../../docs/adr/0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
- [mbvd](../../../CONTEXT.md#mbvd)
- [Remote Service](../../../CONTEXT.md#remote-service)
- [Service setup](../../../CONTEXT.md#service-setup)
- [Service credential](../../../CONTEXT.md#service-credential)
- [Queue credential](../../../CONTEXT.md#queue-credential)
- [Setup generation](../../../CONTEXT.md#setup-generation)
- [Bound](../../../CONTEXT.md#bound)
- [QueueItem](../../../CONTEXT.md#queueitem)
- [Unplayable item](../../../CONTEXT.md#unplayable-item)
- [Player owner](../../../CONTEXT.md#player-owner)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [packaged-queue-credentials](../packaged-queue-credentials/spec.md)
- [21 A held Owner lock is the only authority to signal a PID](../../../docs/invariants/21-signal-only-a-held-owner-lock.md)
- [39 Queue credentials stay in packaged memory](../../../docs/invariants/39-queue-credentials-stay-in-packaged-memory.md)

## Requirements

### Requirement: Packaged daemon starts without a Remote Service
Packaged `mbvd` SHALL start with zero Remote Services and SHALL make its Player owner, Bound queue, ctrl listeners, and Feed playback available without authenticating Emby, Audiobookshelf, or Subsonic. It SHALL read no Service setup or Service secret at startup; every Service credential it uses arrives later as a Queue credential.

#### Scenario: No Remote Service is configured
- **WHEN** packaged `mbvd` starts
- **THEN** it SHALL enter its ordinary running state with no Service runtime
- **THEN** ctrl clients SHALL be able to inspect and control its representable queue
- **THEN** Feed playback SHALL remain available

#### Scenario: Configured Emby is unreachable
- **WHEN** packaged `mbvd` holds an Emby Queue credential whose server is unavailable
- **THEN** its core Player-owner, ctrl, and Feed behavior SHALL remain available
- **THEN** the Emby Queue credential SHALL remain held for as long as its queue holds Emby slots

#### Scenario: Earlier Service setup is on disk
- **WHEN** packaged `mbvd` starts on a host where an earlier version stored Emby, Audiobookshelf, or Subsonic setup and secrets
- **THEN** it SHALL start with no Service runtime and SHALL NOT read that setup or those secrets

### Requirement: Emby behavior is owned by an optional runtime
Packaged `mbvd` SHALL start Emby API lookup, Emby item source preparation and reporting, Emby WebSocket handling, Emby remote commands, and Emby capability registration only while its queue holds an Emby Queue credential. Absence or loss of that runtime SHALL NOT disable unrelated Services or core daemon control.

#### Scenario: Emby setup is usable
- **WHEN** a queue edit installs an Emby Queue credential on packaged `mbvd`
- **THEN** Emby-owned lookup, playback lifecycle, WebSocket, remote-command, and capability behavior SHALL become available

#### Scenario: Emby is not configured
- **WHEN** the queue of packaged `mbvd` holds no Emby Queue credential
- **THEN** it SHALL NOT run Emby WebSocket activity or advertise Emby-owned remote behavior
- **THEN** an Emby QueueItem without a credential SHALL be rejected with a reason that names Emby and SHALL NOT enter its Bound queue

#### Scenario: Emby runtime fails after startup
- **WHEN** a runtime Emby request fails because the server is unavailable
- **THEN** the failed Emby operation SHALL be reported without stopping unrelated playback or ctrl
- **THEN** the owner SHALL keep the Emby Queue credential for a later operation or runtime retry

### Requirement: Service credentials stay inside their runtime
Packaged `mbvd` SHALL use a Queue credential only for the API and playback behavior of its own Service kind. It SHALL NOT use a Service credential to authorize ctrl clients, and SHALL NOT expose a Service credential in queue state, ctrl messages it sends, persisted state, or logs.

#### Scenario: Client attaches to packaged ctrl
- **WHEN** an `mbv` client attaches over an allowed packaged-daemon ctrl transport
- **THEN** neither peer SHALL send a Service credential as part of ctrl admission

#### Scenario: Queue credential arrives with a queue edit
- **WHEN** a Client sends a queue edit that carries a Queue credential
- **THEN** packaged `mbvd` SHALL use it only for its Service kind and SHALL NOT echo it to any peer

### Requirement: Zero-Service ctrl capability advertisement is service-neutral
Packaged `mbvd` SHALL advertise its supported protocol and ordinary queue/playback capabilities independently of configured Remote Services. A zero-Service packaged daemon SHALL omit Local-only `control-auth`; it SHALL NOT advertise a Service credential, Emby runtime availability, or Emby remote-command availability as a ctrl capability. A v9 client SHALL attach without a Service credential and SHALL treat absent optional Emby behavior as ordinary owner-side unavailability rather than a handshake failure.

#### Scenario: Zero-Service packaged daemon greets a client
- **WHEN** packaged `mbvd` starts with no usable Emby setup
- **THEN** its hello SHALL retain its service-neutral supported ctrl capabilities
- **THEN** its hello SHALL omit `control-auth` and every Service credential field

### Requirement: Audiobookshelf behavior is owned by an optional runtime
Packaged `mbvd` SHALL hold Audiobookshelf owner context (server, API key, generation, and stable device identity) only while its queue holds an Audiobookshelf Queue credential. Absence or loss of that context SHALL NOT disable unrelated Services or core daemon control.

#### Scenario: Audiobookshelf setup is usable
- **WHEN** a queue edit installs an Audiobookshelf Queue credential on packaged `mbvd`
- **THEN** the owner SHALL hold Audiobookshelf owner context
- **THEN** Audiobookshelf items covered by that credential SHALL be eligible for its Bound queue

#### Scenario: Audiobookshelf is not configured
- **WHEN** the queue of packaged `mbvd` holds no Audiobookshelf Queue credential
- **THEN** it SHALL hold no Audiobookshelf owner context
- **THEN** core queue, control, and Feed behavior SHALL remain available

#### Scenario: Audiobookshelf runtime request fails after startup
- **WHEN** a runtime Audiobookshelf request fails because the server is unavailable
- **THEN** the failure SHALL be reported without stopping unrelated playback or ctrl
- **THEN** the owner SHALL keep the Audiobookshelf Queue credential for a later operation

### Requirement: The packaged daemon holds a lock on its PID file
The packaged daemon SHALL hold an exclusive advisory lock on its PID file for its whole lifetime
and SHALL write its process ID into the file after it acquires the lock. A packaged daemon that
cannot acquire the lock because another live process holds it SHALL refuse to start. Only the
packaged daemon SHALL write this file; the local daemon SHALL NOT.

#### Scenario: A second packaged daemon starts
- **WHEN** a packaged daemon is running and `mbvd` is started again with the same paths
- **THEN** the second process SHALL exit with an error stating that a daemon is already running

#### Scenario: The packaged daemon died without cleanup
- **WHEN** the packaged daemon was killed or the host rebooted, leaving its PID file behind
- **THEN** the next `mbvd` start SHALL acquire the lock and start normally

#### Scenario: A local daemon runs for the same user
- **WHEN** a local daemon runs as a user who also runs `mbvd` without the system instance
- **THEN** the local daemon SHALL NOT create, write, or remove the packaged daemon's PID file

### Requirement: `mbvd --quit` stops only the packaged daemon
`mbvd --quit` SHALL resolve the packaged daemon's system-instance paths, as the other `mbvd`
administrative actions do. It SHALL send the shutdown signal to the process ID in the PID file
only while a live process holds that file's lock. It SHALL NOT read or signal the local daemon.

#### Scenario: Quitting a running packaged daemon
- **WHEN** the packaged daemon is running and an operator with permission to signal it runs
  `mbvd --quit`
- **THEN** the packaged daemon SHALL receive the shutdown signal and mbvd SHALL report that it
  was stopped

#### Scenario: Quitting from a desktop shell while a local daemon runs
- **WHEN** a user's local daemon is running and the user runs `mbvd --quit` without
  `MBV_SYSTEM` set
- **THEN** the local daemon SHALL NOT receive a signal

#### Scenario: Only a stale PID file remains
- **WHEN** the PID file holds a process ID but no process holds its lock
- **THEN** `mbvd --quit` SHALL NOT send a signal to any process and SHALL report that no daemon
  is running with a non-zero exit status
