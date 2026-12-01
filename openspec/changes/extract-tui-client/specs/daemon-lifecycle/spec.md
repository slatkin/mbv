## ADDED Requirements

### Requirement: Stay Alive is the sole configuration policy for Client-exit lifetime

The `stay_alive` configuration setting SHALL be the only setting determining whether this
machine's local daemon automatically outlives a Client attached to it. No command-line flag
SHALL enable Stay Alive. Explicit lifecycle controls such as tray Quit and
operating-system termination remain independent of this setting. Every Client SHALL always reach
playback through this machine's local daemon; `stay_alive` SHALL decide only that daemon's
lifetime, how many Clients it admits, and whether its tray is forced on, never whether it exists.
No other Client or Player-owner behaviour SHALL depend on `stay_alive`: in particular, playback
route switching and system notifications SHALL behave the same whatever it is set to.

#### Scenario: Stay Alive enabled

- **WHEN** `stay_alive` is true and the user starts mbv with no local daemon running
- **THEN** a local daemon SHALL own playback and the Client SHALL attach to it
- **THEN** quitting the Client SHALL leave the daemon and playback running

#### Scenario: Stay Alive disabled with no daemon running

- **WHEN** `stay_alive` is false and no local daemon is running
- **THEN** mbv SHALL start a local daemon that owns playback and the Client SHALL attach to it
- **THEN** the Client process SHALL NOT own a Player
- **THEN** quitting the Client SHALL stop playback and leave no mbv-owned process running

#### Scenario: Switching away from the home link keeps local playback

- **WHEN** local playback is active on this machine's local daemon, with `stay_alive` either
  true or false
- **WHEN** the user switches the playback route to a direct remote, a Library route, or another
  daemon endpoint
- **THEN** the Client SHALL NOT stop the local daemon's playback
- **THEN** returning to the local route SHALL show the local queue still playing, or finished
  if it ran out

### Requirement: Quitting a Client with Stay Alive off stops this machine's local daemon

A Client whose launch lifecycle is attached to this machine's local daemon SHALL request
coordinated shutdown when it quits and `stay_alive` is false at that moment. The setting
SHALL be read at quit time.

The request SHALL target this machine's local daemon independently of the Client's current
playback route. It SHALL never be forwarded to a current TCP or explicit Unix target.

#### Scenario: Leftover daemon is cleared on next quit

- **WHEN** a local daemon survives a previous session
- **WHEN** the user starts mbv with `stay_alive` false and attaches to that daemon
- **WHEN** the user quits the Client
- **THEN** the client SHALL obtain acceptance from that local daemon
- **THEN** no local daemon or stale pid file SHALL remain afterward

#### Scenario: Stay Alive toggled off during the session

- **WHEN** a local-daemon Client starts with `stay_alive` true
- **WHEN** the user turns Stay Alive off and quits
- **THEN** the client SHALL request coordinated shutdown from the local daemon

#### Scenario: Stay Alive toggled on during the session

- **WHEN** a local-daemon Client starts or attaches with `stay_alive` false
- **WHEN** the user turns Stay Alive on and quits
- **THEN** the client SHALL disconnect normally and the local daemon SHALL keep running

#### Scenario: Client is currently routed to a remote daemon

- **WHEN** a Client launched against this machine's local daemon is currently routed to a TCP
  or explicit Unix daemon
- **WHEN** the Client quits with `stay_alive` false
- **THEN** the Client SHALL address the coordinated request to this machine's local daemon
- **THEN** the current remote daemon SHALL receive no shutdown request and SHALL keep running

#### Scenario: Home daemon cannot be reached

- **WHEN** a local-daemon-launched Client quits with `stay_alive` false
- **WHEN** this machine's local daemon cannot be reached or does not acknowledge within the
  bounded shutdown-request timeout
- **THEN** the Client SHALL finish exiting without sending the request to any other endpoint
- **THEN** the user SHALL be told that the daemon may still be running and SHALL be given
  the Tray's Quit item as recovery

### Requirement: Stay Alive off admits one Client at a time

While `stay_alive` is false, the local daemon SHALL admit at most one attached client. A connection
attempt made while a client is already attached SHALL be refused with a reason identifying the
exclusive owner, before any queue or playback state is sent, and the refused connection SHALL NOT
affect the attached client. Clients already attached when Stay Alive is turned off SHALL remain
attached. Two exceptions apply. The Client the daemon itself started for a window launch in progress (Open, or the
Tray's Pin with no GUI window attached) SHALL be admitted once; any other Client connection during the launch SHALL still be refused. A
local Owner action request (`owner-actions`) is not a client and SHALL be admitted.

#### Scenario: Second terminal with Stay Alive off

- **WHEN** `stay_alive` is false, one Client is attached, and the user starts mbv in another terminal
- **THEN** the daemon SHALL refuse the new connection with the exclusive-owner reason
- **THEN** the first Client SHALL remain attached and playback SHALL be unaffected

#### Scenario: Packaged mbvd with Stay Alive off

- **WHEN** `stay_alive` is false and a second client attaches to packaged `mbvd`
- **THEN** `mbvd` SHALL admit it
- **THEN** `mbvd` SHALL keep running when every client has left

#### Scenario: Stay Alive turned off with two clients attached

- **WHEN** two Clients are attached and the user turns Stay Alive off
- **THEN** both Clients SHALL remain attached
- **THEN** a third connection attempt SHALL be refused with the exclusive-owner reason

#### Scenario: Open with Stay Alive off

- **WHEN** `stay_alive` is false, one Client is attached, and an Owner action asks the Owner
  process to open
- **THEN** the daemon SHALL admit the GUI Client it started
- **THEN** a Client started by the user during the launch SHALL be refused with the
  exclusive-owner reason

## MODIFIED Requirements

### Requirement: Accepted shutdown is unconditional

After a permitted request's queue persistence succeeds and the daemon accepts the request,
the daemon SHALL shut down regardless of attached client count or playback state. It SHALL
NOT defer for the last client or the end of the current track.

#### Scenario: Daemon is playing when request is accepted

- **WHEN** the daemon is mid-track and accepts a coordinated shutdown request
- **THEN** the daemon SHALL stop playback and exit

#### Scenario: Other clients are attached

- **WHEN** multiple Clients are attached and one obtains shutdown acceptance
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

- **WHEN** the requesting Client has not been receiving local-daemon queue broadcasts because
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

### Requirement: The daemon reads Stay Alive when it decides

The local daemon SHALL read the current `stay_alive` setting each time it makes a lifetime decision:
admitting a client, losing its last client, and evaluating a coordinated shutdown request, and
SHALL read the current consume settings each time it applies consume policy. It SHALL NOT act on
values captured when it started. When the settings cannot be read, it SHALL use the values it last
read successfully. Packaged `mbvd` SHALL keep its current behaviour: it is never exclusive and
never ends because its last client left.

#### Scenario: Stay Alive turned off after the daemon started with it on

- **WHEN** the local daemon started while `stay_alive` was true
- **WHEN** the user turns Stay Alive off and quits the Client
- **THEN** the daemon SHALL accept the coordinated shutdown request and exit

#### Scenario: Consume setting changed during the session

- **WHEN** the user turns Consume audio on while the local daemon is playing audio
- **THEN** the next completed audio item SHALL be consumed

#### Scenario: Stay Alive turned on after the daemon started with it off

- **WHEN** the local daemon started while `stay_alive` was false
- **WHEN** the user turns Stay Alive on and quits the Client
- **THEN** the daemon SHALL keep running and playback SHALL continue

### Requirement: A shutting-down daemon admits no client

Once the local daemon begins a shutdown, it SHALL refuse every new connection with a reason
stating that it is shutting down, before any queue or playback state is sent. A Client refused this
way SHALL retry resolution for a bounded period and SHALL start a fresh local daemon once the old
one has released the lock.

#### Scenario: Relaunch right after quitting with Stay Alive off

- **WHEN** the user quits with `stay_alive` false and immediately starts mbv again while the old daemon is still stopping
- **THEN** the old daemon SHALL refuse the new connection as shutting down
- **THEN** mbv SHALL start a fresh local daemon once the old one exits and attach to it

## REMOVED Requirements

### Requirement: Stay Alive is the sole configuration policy for TUI-exit lifetime
**Reason**: It names the TUI, and two scenarios guard the `-d` and `--connect-daemon` flags of `mbv-tui`, which leave with the TUI.
**Migration**: *Stay Alive is the sole configuration policy for Client-exit lifetime*.

### Requirement: Quitting with Stay Alive off stops this machine's local daemon
**Reason**: It names the TUI and a Pin swap scenario. There is no Pin swap, and recovery by `mbv -q` leaves with the TUI CLI.
**Migration**: *Quitting a Client with Stay Alive off stops this machine's local daemon*.

### Requirement: Stay Alive off admits one client
**Reason**: It names the TUI and carries two Pin swap scenarios and a Pin swap exception. The Open launch keeps the admission exception.
**Migration**: *Stay Alive off admits one Client at a time*.

