# local-daemon-stay-alive Specification

## Purpose
TBD - created by archiving change retire-pty-relay-for-local-daemon-stay-alive. Update Purpose after archive.

## Related

- [ADR 0015: Local daemon for stay-alive](../../../docs/adr/0015-local-daemon-for-stay-alive.md)
- [ADR 0030: The Owner Process Is the Only Local Player Owner](../../../docs/adr/0030-owner-process-is-the-only-local-player-owner.md)
- [ADR 0044: The Owner Runs From Its Own Program](../../../docs/adr/0044-the-owner-runs-from-its-own-program.md)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Stay-alive](../../../CONTEXT.md#stay-alive)
- [Owner program](../../../CONTEXT.md#owner-program)
- [Owner process](../../../CONTEXT.md#owner-process)
- [Client](../../../CONTEXT.md#client)
- [daemon-lifecycle](../daemon-lifecycle/spec.md)
- [local-daemon-single-instance](../local-daemon-single-instance/spec.md)
- [local-daemon-thin-client](../local-daemon-thin-client/spec.md)

## Requirements

### Requirement: Stay-alive hosts playback in a local daemon

The Player owner for a local Client SHALL be a local daemon: a user-owned background process on the same
machine, holding no terminal, that binds the user's control socket. This SHALL hold whether stay-alive is enabled or not; stay-alive decides only the
daemon's lifetime. The local daemon SHALL run from the `mbv-owner` program, never from a Client program. The Client SHALL NOT own the Player; it SHALL run as a client of that daemon.

#### Scenario: Stay-alive is requested and no local daemon exists
- **WHEN** mbv starts with stay-alive enabled and nothing is listening on the user's control socket
- **THEN** mbv SHALL start a local daemon from the `mbv-owner` program, and that daemon owns the Player
- **THEN** mbv SHALL attach to that daemon as a client and open its window

#### Scenario: Stay-alive is disabled and no local daemon exists
- **WHEN** mbv starts with stay-alive disabled and nothing is listening on the user's control socket
- **THEN** mbv SHALL start a local daemon that owns the Player and admits only this client
- **THEN** mbv SHALL attach to that daemon as a client and open its window

#### Scenario: Stay-alive is requested and a local daemon is already running
- **WHEN** mbv starts with stay-alive enabled and a local daemon is already listening
- **THEN** mbv SHALL NOT start a second daemon
- **THEN** mbv SHALL attach to the running daemon as a client

#### Scenario: Audio window is configured
- **WHEN** `show_audio_window` is enabled and the local daemon plays audio in a desktop session
- **THEN** the local daemon SHALL show the audio window

#### Scenario: The daemon is not yet accepting connections
- **WHEN** mbv has just started a local daemon and the control socket is not yet accepting connections
- **THEN** mbv SHALL retry the connection for a bounded period before reporting failure
- **THEN** mbv SHALL report a diagnostic if the daemon never becomes connectable

### Requirement: Stay-alive is selected by configuration
mbv SHALL enable stay-alive only when the `stay_alive` configuration key is true. No command-line
flag SHALL change it.

#### Scenario: Stay-alive is on in configuration
- **WHEN** `stay_alive` is true and the user starts mbv
- **THEN** the local daemon SHALL outlive its Clients

### Requirement: Authentication precedes daemon start
A local daemon holds no window or terminal and cannot prompt. The daemon SHALL obtain its credentials
from the cached token rather than by prompting.

#### Scenario: Fresh stay-alive start
- **WHEN** mbv starts with stay-alive enabled and no local daemon is running
- **THEN** the daemon SHALL read the cached token rather than prompting for credentials

#### Scenario: Cached credentials are unusable at daemon start
- **WHEN** the local daemon cannot authenticate with the cached token
- **THEN** the daemon SHALL fail to start rather than run without a usable session
- **THEN** the failure and its reason SHALL be reported to the user who started mbv
- **THEN** mbv SHALL exit with a non-zero status rather than presenting a UI with no playback backend

### Requirement: A client exiting never stops the local daemon
While stay-alive is enabled, the local daemon's lifetime SHALL be independent of its clients.
Closing a client SHALL NOT stop the daemon or interrupt
playback, regardless of whether that client started the daemon. While stay-alive is disabled, the
daemon's lifetime SHALL end with its client, as defined by the `daemon-lifecycle` capability.

#### Scenario: The client that started the daemon exits
- **WHEN** stay-alive is enabled and the client that started the local daemon exits
- **THEN** the daemon SHALL keep running and playback SHALL continue

#### Scenario: The last client exits
- **WHEN** stay-alive is enabled and the last attached client exits while media is playing
- **THEN** the daemon SHALL keep running and playback SHALL continue

#### Scenario: A client is killed
- **WHEN** stay-alive is enabled and a client process is killed or its connection drops
- **THEN** the daemon SHALL keep running and playback SHALL continue

#### Scenario: Stay-alive disabled and the client exits
- **WHEN** stay-alive is disabled and the daemon's only client exits for any reason
- **THEN** playback SHALL stop and the daemon SHALL exit

### Requirement: Stopping the local daemon is always explicit
While stay-alive is enabled, the local daemon SHALL stop only in response to an explicit request:
the tray's quit action, or a termination signal sent to it directly. No client action
SHALL stop it implicitly. While stay-alive is disabled, quitting the client or losing it SHALL also
stop the daemon. When the daemon stops, it SHALL stop playback and allow the playing item's final
stop report to complete, within a bounded time, before the process exits. It SHALL persist its
state after playback has stopped.

#### Scenario: Explicit quit
- **WHEN** the user selects the tray's quit action
- **THEN** the daemon SHALL stop playback, persist its state, and exit

#### Scenario: Quit while an Emby video plays
- **WHEN** the daemon is stopped while an Emby video is playing at 31%
- **THEN** the stop report carrying that position SHALL be sent to Emby before the process exits, unless the shutdown time bound expires first
- **THEN** the next play of that item, on any machine, SHALL resume at that position

#### Scenario: Quitting a client
- **WHEN** stay-alive is enabled and the user quits a client from within its UI
- **THEN** the client SHALL exit
- **THEN** the daemon SHALL NOT stop and playback SHALL continue

#### Scenario: Quitting the client with stay-alive disabled
- **WHEN** stay-alive is disabled and the user quits the client from within its UI
- **THEN** the daemon SHALL stop playback, persist its state, and exit
- **THEN** the client SHALL exit

### Requirement: Audiobookshelf playback and progress synchronization continue across client exits
When a daemon owner has an Audiobookshelf episode active, playback and periodic progress synchronization SHALL continue uninterrupted after every attached client exits. Session finalization, bounded retry, and queue advancement SHALL proceed from the daemon owner without requiring a client to be present, consistent with how non-Audiobookshelf media remains active under the existing stay-alive lifecycle.

#### Scenario: Last client exits while Audiobookshelf episode is active
- **WHEN** the last attached client exits while the daemon owner is playing an Audiobookshelf episode
- **THEN** playback SHALL continue and periodic synchronization SHALL proceed on its normal interval from the daemon owner
- **THEN** no Audiobookshelf finalization or queue mutation SHALL be triggered by client exit alone

#### Scenario: A later client attaches while daemon is playing an Audiobookshelf episode
- **WHEN** a later capable client attaches to a daemon owner that is playing an Audiobookshelf episode
- **THEN** the client SHALL receive the live canonical queue, active slot, status, and last-broadcast acknowledged Audiobookshelf progress via the existing attach snapshot
- **THEN** the daemon owner's playback and synchronization authority SHALL not be transferred to the attaching client
