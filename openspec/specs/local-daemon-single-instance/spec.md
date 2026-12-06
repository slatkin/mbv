# local-daemon-single-instance Specification

## Purpose
TBD - created by archiving change retire-pty-relay-for-local-daemon-stay-alive. Update Purpose after archive.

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
The local daemon SHALL hold it whatever `stay_alive` is set to; no terminal UI SHALL hold it. The
lock SHALL be held for the Player owner's whole lifetime, and the Player owner SHALL write its
process ID into the lock file after acquiring it.

#### Scenario: The local daemon acquires the lock
- **WHEN** a local daemon starts
- **THEN** the daemon SHALL acquire the lock and write its process ID into the lock file
- **THEN** the terminal that started it SHALL NOT hold the lock

#### Scenario: The Player owner dies without cleanup
- **WHEN** the Player owner is killed without running any cleanup
- **THEN** the lock SHALL be released by the operating system
- **THEN** the next mbv launch SHALL be treated as a fresh start

### Requirement: Refusing a second terminal explains how to proceed
When mbv refuses to start because an exclusive local daemon already has a client, the message
SHALL identify the owning process, SHALL state that the restriction exists because only one
terminal may use playback while stay-alive is off, and SHALL give the user both remedies: close or
stop the running instance, or use stay-alive so several terminals can run at once.

#### Scenario: Refusing while an exclusive owner has a client
- **WHEN** mbv refuses to start because the local daemon refused it as an exclusive owner
- **THEN** the message SHALL report the owning process ID when it can be determined
- **THEN** the message SHALL offer stopping that instance as one remedy
- **THEN** the message SHALL offer running mbv with stay-alive for multiple terminals as the other remedy

### Requirement: `mbv -q` stops the local daemon
`mbv -q` SHALL read the process ID from the lock file and request a graceful shutdown of the
local daemon. It SHALL NOT require a terminal UI to be attached and SHALL NOT affect clients other
than by stopping the daemon they are attached to. It SHALL send the shutdown signal only while a
live process holds the owner lock; a process ID left in an unheld lock file SHALL never be
signalled.

#### Scenario: Stopping a local daemon
- **WHEN** the user runs `mbv -q` while a local daemon owns playback
- **THEN** the daemon SHALL shut down gracefully, persisting its state
- **THEN** attached clients SHALL be notified of the deliberate shutdown

#### Scenario: Nothing is running
- **WHEN** the user runs `mbv -q` and no Player owner exists
- **THEN** mbv SHALL report that no running instance was found and SHALL exit with a non-zero status

#### Scenario: A stale process ID remains after a crash or reboot
- **WHEN** the previous Player owner died without cleanup, so the lock file still holds its
  process ID but no process holds the lock
- **WHEN** the user runs `mbv -q`
- **THEN** mbv SHALL NOT send a signal to any process
- **THEN** mbv SHALL report that no running instance was found and SHALL exit with a non-zero status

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

### Requirement: A local Client never attaches to an Owner with a different version or wire

A Client attaching to the local Owner SHALL compare the application version and wire identity from the Owner's hello with its own. The build identity SHALL NOT take part. A missing Owner wire identity SHALL count as a mismatch. On a mismatch the Client SHALL stop before it sends its hello, so that no control credential leaves it, and SHALL show the mismatch prompt. The rule SHALL apply only to the local Owner, and SHALL NOT alter the `ctrl-protocol` version check.

#### Scenario: Owner and Client have the same version and wire
- **WHEN** the Owner's application version and wire identity both equal the Client's
- **THEN** the Client SHALL attach as it would without this requirement
- **THEN** no prompt SHALL be shown

#### Scenario: Same version and wire, different build identity
- **WHEN** a Client attaches to a running Owner whose application version and wire identity equal its own but whose build identity differs
- **THEN** the Client SHALL attach as it would without this requirement
- **THEN** no prompt, toast, or status text SHALL report the different build identity

#### Scenario: Application versions differ
- **WHEN** a Client attaches to a running Owner whose application version differs from its own
- **THEN** the Client SHALL NOT send its hello or control credential to that Owner
- **THEN** the Client SHALL show the mismatch prompt before any user interface starts

#### Scenario: Same version, different wire identity
- **WHEN** a Client attaches to a running Owner whose application version equals its own but whose wire identity differs
- **THEN** the Client SHALL NOT send its hello or control credential to that Owner
- **THEN** the Client SHALL show the mismatch prompt before any user interface starts

#### Scenario: The Owner's hello reports no wire identity
- **WHEN** a Client attaches to a running Owner whose hello reports no wire identity
- **THEN** the Client SHALL NOT send its hello or control credential to that Owner
- **THEN** the Client SHALL show the mismatch prompt, which names the Owner's wire identity as unknown, before any user interface starts

#### Scenario: Only the ctrl protocol version differs
- **WHEN** the application versions and wire identities are equal but the Owner reports a different ctrl protocol version
- **THEN** the Client SHALL NOT show the mismatch prompt
- **THEN** the refusal SHALL be decided by the `ctrl-protocol` capability exactly as without this requirement

#### Scenario: Explicit endpoint reports a different version
- **WHEN** a Client launched with an explicit `unix://` or `tcp://` endpoint receives a hello from a different application version or wire identity
- **THEN** the Client SHALL NOT show the mismatch prompt and SHALL NOT signal any process
- **THEN** ctrl protocol compatibility SHALL be decided by the `ctrl-protocol` capability alone

### Requirement: The mismatch prompt offers restart or quit

The mismatch prompt SHALL show the application version, build identity, and wire identity of the Owner and of this Client. It SHALL state that restarting stops playback and closes any other mbv Clients attached to the Owner. It SHALL offer exactly two choices, restart and quit. There SHALL be no choice to continue against the mismatched Owner.

#### Scenario: The prompt shows both sides
- **WHEN** the mismatch prompt is shown
- **THEN** it SHALL show the application version, build identity, and wire identity of the Owner and of this Client

#### Scenario: User chooses restart
- **WHEN** the user chooses restart at the mismatch prompt
- **THEN** mbv SHALL ask the Owner to stop the same way `mbv -q` does, so the Owner persists its state and exits
- **THEN** mbv SHALL start a fresh Owner from the `mbv-owner` program beside this Client once the old one has released the lock, and attach to it
- **THEN** mbv SHALL NOT show the prompt again for the Owner that is stopping

#### Scenario: The old Owner does not exit in time
- **WHEN** the user chose restart and the old Owner is still running after the bounded wait
- **THEN** mbv SHALL exit with a non-zero status and a message that the Owner is still shutting down, naming `mbv -q`

#### Scenario: User chooses quit
- **WHEN** the user chooses quit, presses Enter alone, enters any other input, or input reaches end of file
- **THEN** mbv SHALL exit with a non-zero status without signalling the Owner
- **THEN** the message SHALL name `mbv -q` and relaunching as the way to proceed

#### Scenario: Standard input is not a terminal
- **WHEN** a mismatch is detected and standard input is not a terminal
- **THEN** mbv SHALL NOT prompt, SHALL NOT signal the Owner, and SHALL exit with a non-zero status
- **THEN** the message SHALL state the version information of both sides and name `mbv -q`

### Requirement: Settings shows the version information of the Client and the Owner

The Session section of Settings SHALL show two read-only rows in the TUI Client and in the GUI Client. One row SHALL show this Client's application version, build identity, and wire identity. The other SHALL show the same three values from the connected Owner's hello. Both rows SHALL always show, also when the values are equal. Activating a row SHALL change nothing and save nothing.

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
