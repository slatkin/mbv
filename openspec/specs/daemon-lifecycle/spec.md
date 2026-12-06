# daemon-lifecycle Specification

## Purpose

Defines when this machine's local daemon starts, survives a TUI, and stops, including the
durability and targeting guarantees for coordinated shutdown.

## Related

- [ADR 0015: Local daemon for stay-alive](../../../docs/adr/0015-local-daemon-for-stay-alive.md)
- [ADR 0029: The Stay-alive Process Owns and Persists Its Queue](../../../docs/adr/0029-stay-alive-process-owns-and-persists-its-queue.md)
- [ADR 0030: The Owner Process Is the Only Local Player Owner](../../../docs/adr/0030-owner-process-is-the-only-local-player-owner.md)
- [Control credential](../../../CONTEXT.md#control-credential)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Stay-alive](../../../CONTEXT.md#stay-alive)
- [Owner process](../../../CONTEXT.md#owner-process)
- [mbvd](../../../CONTEXT.md#mbvd)
- [Client](../../../CONTEXT.md#client)
- [daemon-multi-connection](../daemon-multi-connection/spec.md)
- [local-daemon-stay-alive](../local-daemon-stay-alive/spec.md)

## Requirements

### Requirement: Stay Alive is the sole configuration policy for TUI-exit lifetime

The `stay_alive` configuration setting SHALL be the only setting determining whether this
machine's local daemon automatically outlives a TUI attached to it. No command-line flag
SHALL enable Stay Alive. Explicit lifecycle controls such as `mbv -q`, tray Quit, and
operating-system termination remain independent of this setting. Every TUI SHALL always reach
playback through this machine's local daemon; `stay_alive` SHALL decide only that daemon's
lifetime, how many TUIs it admits, and whether its tray is forced on, never whether it exists.
No other Client or Player-owner behaviour SHALL depend on `stay_alive`: in particular, playback
route switching and system notifications SHALL behave the same whatever it is set to.

#### Scenario: Stay Alive enabled

- **WHEN** `stay_alive` is true and the user starts mbv with no local daemon running
- **THEN** a local daemon SHALL own playback and the TUI SHALL attach to it
- **THEN** quitting the TUI SHALL leave the daemon and playback running

#### Scenario: Stay Alive disabled with no daemon running

- **WHEN** `stay_alive` is false and no local daemon is running
- **THEN** mbv SHALL start a local daemon that owns playback and the TUI SHALL attach to it
- **THEN** the TUI process SHALL NOT own a Player
- **THEN** quitting the TUI SHALL stop playback and leave no mbv-owned process running

#### Scenario: Legacy daemon flag is rejected

- **WHEN** the user invokes `mbv -d`
- **THEN** mbv SHALL exit with guidance to enable `stay_alive` in configuration or the
  settings overlay
- **THEN** mbv SHALL NOT silently treat `-d` as an ordinary foreground invocation

#### Scenario: Switching away from the home link keeps local playback

- **WHEN** local playback is active on this machine's local daemon, with `stay_alive` either
  true or false
- **WHEN** the user switches the playback route to a direct remote, a Library route, or another
  daemon endpoint
- **THEN** the TUI SHALL NOT stop the local daemon's playback
- **THEN** returning to the local route SHALL show the local queue still playing, or finished
  if it ran out

#### Scenario: Removed daemon-connect flag is rejected

- **WHEN** the user invokes `mbv --connect-daemon <endpoint>`
- **THEN** mbv SHALL exit with guidance naming the flag's removal and pointing at the automatic
  local-Owner attach and the Sessions panel for reaching a remote Player owner
- **THEN** mbv SHALL NOT silently treat the invocation as an ordinary local launch

### Requirement: Quitting with Stay Alive off stops this machine's local daemon

A TUI whose launch lifecycle is attached to this machine's local daemon SHALL request
coordinated shutdown when it quits and `stay_alive` is false at that moment. The setting
SHALL be read at quit time.

The request SHALL target this machine's local daemon independently of the TUI's current
playback route. It SHALL never be forwarded to a current TCP or explicit Unix target.

#### Scenario: Leftover daemon is cleared on next quit

- **WHEN** a local daemon survives a previous session
- **WHEN** the user starts mbv with `stay_alive` false and attaches to that daemon
- **WHEN** the user quits the TUI
- **THEN** the client SHALL obtain acceptance from that local daemon
- **THEN** no local daemon or stale pid file SHALL remain afterward

#### Scenario: Stay Alive toggled off during the session

- **WHEN** a local-daemon TUI starts with `stay_alive` true
- **WHEN** the user turns Stay Alive off and quits
- **THEN** the client SHALL request coordinated shutdown from the local daemon

#### Scenario: Stay Alive toggled on during the session

- **WHEN** a local-daemon TUI starts or attaches with `stay_alive` false
- **WHEN** the user turns Stay Alive on and quits
- **THEN** the client SHALL disconnect normally and the local daemon SHALL keep running

#### Scenario: TUI is currently routed to a remote daemon

- **WHEN** a TUI launched against this machine's local daemon is currently routed to a TCP
  or explicit Unix daemon
- **WHEN** the TUI quits with `stay_alive` false
- **THEN** the TUI SHALL address the coordinated request to this machine's local daemon
- **THEN** the current remote daemon SHALL receive no shutdown request and SHALL keep running

#### Scenario: Home daemon cannot be reached

- **WHEN** a local-daemon-launched TUI quits with `stay_alive` false
- **WHEN** this machine's local daemon cannot be reached or does not acknowledge within the
  bounded shutdown-request timeout
- **THEN** the TUI SHALL finish exiting without sending the request to any other endpoint
- **THEN** the user SHALL be told that the daemon may still be running and SHALL be given
  `mbv -q` as recovery

### Requirement: Accepted shutdown is unconditional

After a permitted request's queue persistence succeeds and the daemon accepts the request,
the daemon SHALL shut down regardless of attached client count or playback state. It SHALL
NOT defer for the last client or the end of the current track.

#### Scenario: Daemon is playing when request is accepted

- **WHEN** the daemon is mid-track and accepts a coordinated shutdown request
- **THEN** the daemon SHALL stop playback and exit

#### Scenario: Other clients are attached

- **WHEN** multiple TUIs are attached and one obtains shutdown acceptance
- **THEN** the daemon SHALL announce deliberate shutdown to every attached client
- **THEN** every other client SHALL exit cleanly rather than report an unannounced loss

#### Scenario: Persistence failure occurs before acceptance

- **WHEN** queue persistence fails while evaluating a coordinated request
- **THEN** the daemon SHALL reject rather than accept the request
- **THEN** the unconditional-shutdown rule SHALL NOT begin and playback SHALL continue

### Requirement: Coordinated shutdown durably preserves the authoritative queue

Before accepting coordinated shutdown, the daemon SHALL persist its authoritative queue,
cursor, source, and the current playback positions of non-audio feed entries to disk. Emby and
Audiobookshelf positions SHALL NOT be persisted; their servers hold them, and the final stop
report delivers the current one. It SHALL use daemon-owned state rather than a requesting
client's shadow. An empty queue at quit SHALL NOT erase an older non-empty snapshot; only an
explicit Clear Queue action may do that.

#### Scenario: Concurrent client changed the queue

- **WHEN** another client changes the queue before the daemon evaluates the shutdown request
- **THEN** the persisted snapshot SHALL contain the daemon's resulting authoritative queue
  and cursor rather than the requester's older shadow

#### Scenario: Requester is routed away from the local daemon

- **WHEN** the requesting TUI has not been receiving local-daemon queue broadcasts because
  it is currently routed elsewhere
- **THEN** coordinated shutdown SHALL still persist the local daemon's current queue

#### Scenario: Mid-track position is preserved

- **WHEN** the local daemon is playing a non-audio item when it evaluates the request
- **THEN** for a feed entry, the persisted snapshot SHALL include the latest valid playback
  position before the daemon accepts and stops
- **THEN** for an Emby or Audiobookshelf item, the persisted snapshot SHALL carry no position,
  and the item's next play SHALL resume from the position its server holds

#### Scenario: Durable write fails

- **WHEN** directory creation, serialization, temporary-file write, or atomic rename fails
- **THEN** the daemon SHALL reject shutdown and leave the previous snapshot intact

### Requirement: Ordinary disconnect is not shutdown

While `stay_alive` is true, a client disconnecting without an accepted coordinated request SHALL
leave the daemon running, including when it is the last connected client. While `stay_alive` is
false, the local daemon SHALL treat the loss of its last connected client as a coordinated
shutdown: it SHALL persist its queue, stop playback, and exit.

#### Scenario: Last client disconnects with Stay Alive on

- **WHEN** the only attached client quits with `stay_alive` true
- **THEN** the daemon and playback SHALL continue running

#### Scenario: Client connection is lost

- **WHEN** a client connection drops without an accepted shutdown request while `stay_alive` is true
- **THEN** the daemon SHALL continue running

#### Scenario: Last client is lost with Stay Alive off

- **WHEN** `stay_alive` is false and the daemon's last connected client is killed, its terminal is closed, or its connection otherwise drops
- **THEN** the daemon SHALL persist its queue, stop playback, and exit
- **THEN** no mbv-owned process SHALL remain running

### Requirement: Explicit non-local clients never request automatic shutdown

A client launched against an explicit `unix://` or `tcp://` endpoint SHALL NOT derive an
automatic shutdown request from the local `stay_alive` value.

#### Scenario: Explicit remote client quits

- **WHEN** a client launched against `unix://…` or `tcp://…` quits with `stay_alive` false
- **THEN** it SHALL send no automatic shutdown request
- **THEN** that daemon SHALL keep running

### Requirement: The local daemon is independent of Emby setup
The local daemon SHALL start and remain available without a configured, authenticated, or reachable Emby Service, whatever `stay_alive` is set to. Stay Alive policy and single-instance process-role selection SHALL remain independent of Remote Service state.

#### Scenario: Feed-only startup with Stay Alive off
- **WHEN** Stay Alive is disabled and no Remote Service is configured
- **THEN** mbv SHALL start and attach to the local daemon
- **THEN** feed playback SHALL be available

#### Scenario: Stay-alive feed-only startup
- **WHEN** Stay Alive is enabled and no Remote Service is configured
- **THEN** mbv SHALL start or attach to the Local daemon
- **THEN** that daemon SHALL accept playable feed items and preserve playback continuity

#### Scenario: Emby is unavailable during Local daemon startup
- **WHEN** the Local daemon starts with a configured Emby Service that cannot connect
- **THEN** the daemon SHALL remain running and controllable
- **THEN** non-Emby playback SHALL remain available

#### Scenario: Existing Local daemon has no Emby credential
- **WHEN** a client attaches to a running Local daemon using its Control credential
- **THEN** attachment SHALL not require either process to have an Emby credential

### Requirement: The daemon reads Stay Alive when it decides

The local daemon SHALL read the current `stay_alive` setting each time it makes a lifetime decision:
admitting a client, losing its last client, and evaluating a coordinated shutdown request, and
SHALL read the current consume settings each time it applies consume policy. It SHALL NOT act on
values captured when it started. When the settings cannot be read, it SHALL use the values it last
read successfully. Packaged `mbvd` SHALL keep its current behaviour: it is never exclusive and
never ends because its last client left.

#### Scenario: Stay Alive turned off after the daemon started with it on

- **WHEN** the local daemon started while `stay_alive` was true
- **WHEN** the user turns Stay Alive off and quits the TUI
- **THEN** the daemon SHALL accept the coordinated shutdown request and exit

#### Scenario: Consume setting changed during the session

- **WHEN** the user turns Consume audio on while the local daemon is playing audio
- **THEN** the next completed audio item SHALL be consumed

#### Scenario: Stay Alive turned on after the daemon started with it off

- **WHEN** the local daemon started while `stay_alive` was false
- **WHEN** the user turns Stay Alive on and quits the TUI
- **THEN** the daemon SHALL keep running and playback SHALL continue

### Requirement: A shutting-down daemon admits no client

Once the local daemon begins a shutdown, it SHALL refuse every new connection with a reason
stating that it is shutting down, before any queue or playback state is sent. A TUI refused this
way SHALL retry resolution for a bounded period and SHALL start a fresh local daemon once the old
one has released the lock.

#### Scenario: Relaunch right after quitting with Stay Alive off

- **WHEN** the user quits with `stay_alive` false and immediately starts mbv again while the old daemon is still stopping
- **THEN** the old daemon SHALL refuse the new connection as shutting down
- **THEN** mbv SHALL start a fresh local daemon once the old one exits and attach to it

### Requirement: Stay Alive off admits one client

While `stay_alive` is false, the local daemon SHALL admit at most one attached client. A connection
attempt made while a client is already attached SHALL be refused with a reason identifying the
exclusive owner, before any queue or playback state is sent, and the refused connection SHALL NOT
affect the attached client. Clients already attached when Stay Alive is turned off SHALL remain
attached. Two exceptions apply. The GUI window the daemon itself started for an Open or Pin launch in
progress SHALL be admitted once; any other Client connection during the launch SHALL still be refused. A
local Owner action request (`owner-actions`) is not a client and SHALL be admitted.

#### Scenario: Second terminal with Stay Alive off

- **WHEN** `stay_alive` is false, one TUI is attached, and the user starts mbv in another terminal
- **THEN** the daemon SHALL refuse the new connection with the exclusive-owner reason
- **THEN** the first TUI SHALL remain attached and playback SHALL be unaffected

#### Scenario: Packaged mbvd with Stay Alive off

- **WHEN** `stay_alive` is false and a second client attaches to packaged `mbvd`
- **THEN** `mbvd` SHALL admit it
- **THEN** `mbvd` SHALL keep running when every client has left

#### Scenario: Stay Alive turned off with two clients attached

- **WHEN** two TUIs are attached and the user turns Stay Alive off
- **THEN** both TUIs SHALL remain attached
- **THEN** a third connection attempt SHALL be refused with the exclusive-owner reason

#### Scenario: Pin launch with Stay Alive off

- **WHEN** `stay_alive` is false, one TUI is attached with no GUI window, and the user chooses
  **Pin** from the Tray
- **THEN** the daemon SHALL admit the pinned GUI window it started
- **THEN** a terminal mbv started by the user during the launch SHALL be refused with the
  exclusive-owner reason

#### Scenario: `mbv --swap-panel` with Stay Alive off

- **WHEN** `stay_alive` is false, one TUI is attached, and the user runs `mbv --swap-panel`
- **THEN** the daemon SHALL admit the request and run the Pin action
- **THEN** the request SHALL NOT count as a second attached client
