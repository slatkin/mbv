# local-daemon-single-instance Specification

## Purpose
Defines how one local Player owner per user is found, locked, joined, refused, and stopped, and which build facts a Client shows for it.

## Related

- [ADR 0006: Single-instance via flock + socket connectability](../../../docs/adr/0006-single-instance-flock-and-socket-detection.md)
- [ADR 0030: The Owner Process Is the Only Local Player Owner](../../../docs/adr/0030-owner-process-is-the-only-local-player-owner.md)
- [ADR 0044: The Owner Runs From Its Own Program](../../../docs/adr/0044-the-owner-runs-from-its-own-program.md)
- [Control credential](../../../CONTEXT.md#control-credential)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Stay-alive](../../../CONTEXT.md#stay-alive)
- [Owner program](../../../CONTEXT.md#owner-program)
- [Owner process](../../../CONTEXT.md#owner-process)
- [Client](../../../CONTEXT.md#client)
- [Attach](../../../CONTEXT.md#attach)
- [Build identity](../../../CONTEXT.md#build-identity)
- [Wire identity](../../../CONTEXT.md#wire-identity)
- [mbvd](../../../CONTEXT.md#mbvd)
- [daemon-lifecycle](../daemon-lifecycle/spec.md)
- [owner-program](../owner-program/spec.md)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [21 A held Owner lock is the only authority to signal a PID](../../../docs/invariants/21-signal-only-a-held-owner-lock.md)
- [48 The shutdown signal is blocked before the first thread](../../../docs/invariants/48-the-shutdown-signal-is-blocked-before-the-first-thread.md)

## Requirements

### Requirement: Resolution probes the control socket
When the lock is already held, mbv SHALL decide what to do by attempting to connect to the user's
control socket. Socket-file existence SHALL NOT be treated as evidence of a live daemon; only a
successful connection SHALL count. A successful connection leads to an attach attempt; the daemon
may still refuse that attach, as an exclusive owner (mbv SHALL refuse to start) or as shutting down
(mbv SHALL retry resolution for a bounded period, per the `daemon-lifecycle` capability).

#### Scenario: Lock is free
- **WHEN** the lock can be acquired
- **THEN** mbv SHALL proceed as a fresh start

#### Scenario: Lock is held and the control socket accepts a connection
- **WHEN** the lock is held and the control socket accepts a connection that the daemon admits
- **THEN** mbv SHALL attach to the local daemon as a client

#### Scenario: Lock is held by an exclusive owner
- **WHEN** the lock is held and the daemon refuses the connection because Stay Alive is off and a client is already attached
- **THEN** mbv SHALL refuse to start

#### Scenario: Lock is held and the control socket refuses a connection
- **WHEN** the lock is held and no connection to the control socket can be established
- **THEN** mbv SHALL refuse to start

#### Scenario: A stale socket file is present
- **WHEN** the lock is held and a socket file exists but does not accept connections
- **THEN** mbv SHALL refuse to start rather than report an attachable daemon

### Requirement: Attaching never displaces an existing client
The attach outcome SHALL mean joining an existing local daemon alongside any other attached
clients. It SHALL NOT disconnect, evict, or suspend a client that is already attached.

#### Scenario: Attaching while other clients are attached
- **WHEN** mbv resolves to attach and other clients are already attached to that daemon
- **THEN** all previously attached clients SHALL remain attached and usable

### Requirement: A client never holds the lock

A client SHALL NOT acquire the lock. Only the Player owner SHALL hold it.

#### Scenario: Several clients run at once

- **WHEN** several clients of the same local daemon are running
- **THEN** exactly one process — the daemon — SHALL hold the lock

### Requirement: The local daemon holds the owner lock
mbv SHALL use an advisory lock file in the user's runtime directory to identify the Player owner.
The local daemon SHALL hold it whatever `stay_alive` is set to; no Client SHALL hold it. The
lock SHALL be held for the Player owner's whole lifetime, and the Player owner SHALL write its
process ID into the lock file after acquiring it.

#### Scenario: The local daemon acquires the lock
- **WHEN** a local daemon starts
- **THEN** the daemon SHALL acquire the lock and write its process ID into the lock file
- **THEN** the Client that started it SHALL NOT hold the lock

#### Scenario: The Player owner dies without cleanup
- **WHEN** the Player owner is killed without running any cleanup
- **THEN** the lock SHALL be released by the operating system
- **THEN** the next mbv launch SHALL be treated as a fresh start

### Requirement: Refusing a second Client explains how to proceed
When mbv refuses to start because an exclusive local daemon already has a client, the message
SHALL identify the owning process, SHALL state that stay-alive is off, and SHALL give the user both
remedies: close or stop the running instance, or enable stay-alive.

#### Scenario: Refusing while an exclusive owner has a client
- **WHEN** mbv refuses to start because the local daemon refused it as an exclusive owner
- **THEN** the message SHALL report the owning process ID when it can be determined
- **THEN** the message SHALL offer both remedies

### Requirement: The local daemon stops gracefully on Tray Quit or a termination signal
The local daemon SHALL shut down gracefully when the user chooses **Quit** in the Tray or when the
daemon process receives `SIGTERM`. It SHALL need no attached Client. It SHALL persist its state
first. A process ID left in an unheld lock file SHALL never be signalled or reported as a running
Owner.

#### Scenario: Stopping a local daemon
- **WHEN** the user chooses **Quit** in the Tray while a local daemon owns playback
- **THEN** the daemon SHALL shut down gracefully, persisting its state
- **THEN** attached clients SHALL be notified of the deliberate shutdown

#### Scenario: A stale process ID remains after a crash or reboot
- **WHEN** the previous Player owner died without cleanup, so the lock file still holds its
  process ID but no process holds the lock
- **THEN** mbv SHALL send no signal to that process ID and SHALL start fresh

### Requirement: The runtime directory is private to the user
mbv's runtime files (the owner lock, the control socket, the mpv IPC socket and the mpv config
directory) SHALL live in `$XDG_RUNTIME_DIR` when it is set. Otherwise they SHALL live in a
per-user directory under `/tmp` named for the user's numeric ID, created with access for the
owner only. mbv SHALL refuse to start when that directory exists but is a symlink, is not a
directory, is owned by another user, or grants any group or other access.

#### Scenario: Two users on one machine without a runtime directory
- **WHEN** `XDG_RUNTIME_DIR` is unset for two different users on the same machine
- **WHEN** each user starts mbv
- **THEN** each user SHALL get a fresh Player owner in their own runtime directory
- **THEN** neither user SHALL block on, connect to, or remove the other user's runtime files

#### Scenario: The fallback directory does not exist
- **WHEN** `XDG_RUNTIME_DIR` is unset and the per-user directory does not exist
- **THEN** mbv SHALL create it with owner-only access and start normally

#### Scenario: Another user pre-created the fallback directory
- **WHEN** `XDG_RUNTIME_DIR` is unset and the per-user directory exists but is owned by another
  user, is a symlink, or grants group or other access
- **THEN** mbv SHALL exit with a non-zero status and an error naming the directory and the
  reason, before it takes the lock or opens any socket

### Requirement: The Owner's build identity is reported, never a reason to refuse

The Owner's hello SHALL report its application version, build identity, and wire identity. A Client SHALL keep them for display and SHALL NOT refuse an Owner because they differ from its own. Only the `ctrl-protocol` version and capability check SHALL refuse an Owner.

#### Scenario: The build identities differ
- **WHEN** a Client attaches to a running Owner whose ctrl protocol is compatible and whose build identity differs from its own
- **THEN** the Client SHALL attach, and no prompt or toast SHALL report the difference

#### Scenario: The ctrl protocol is incompatible
- **WHEN** the running Owner's ctrl protocol version is incompatible with the Client's
- **THEN** the refusal SHALL be decided by the `ctrl-protocol` capability

### Requirement: Settings shows the version information of the Client and the Owner

The Session section of Settings SHALL show two read-only rows. One row SHALL show this Client's application version, build identity, and wire identity. The other SHALL show the same three values from the connected Owner's hello. Both rows SHALL always show, also when the values are equal. Activating a row SHALL change nothing and save nothing.

#### Scenario: Settings is opened while attached
- **WHEN** the user opens the Session section of Settings while the Client is attached to an Owner
- **THEN** the Client row SHALL show this Client's application version, build identity, and wire identity
- **THEN** the Owner row SHALL show the application version, build identity, and wire identity from that Owner's hello

#### Scenario: The Owner is a different build of the same version and wire
- **WHEN** the attached Owner reports a build identity different from this Client's
- **THEN** the two rows SHALL show the two different build identities
- **THEN** no other surface SHALL report the difference

#### Scenario: The Owner predates the wire identity
- **WHEN** the attached Owner's hello reports no build identity or no wire identity
- **THEN** the Owner row SHALL show that value as unknown

#### Scenario: A version row is activated
- **WHEN** the user activates either version row
- **THEN** no setting SHALL change and no configuration save SHALL be scheduled

#### Scenario: The Client is attached through an explicit endpoint
- **WHEN** the Client is attached to a packaged mbvd or an explicit `unix://` or `tcp://` endpoint
- **THEN** the Owner row SHALL show the values from that Owner's hello
