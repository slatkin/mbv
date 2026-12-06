# snapcast-service Specification

## Purpose

The Snapcast Service: connects mbv to one Snapserver over its JSON-RPC control
API, holds the server's state, and carries the user's control changes to it.
Snapcast is a Management Service: the Snapserver distributes audio, and mbv
controls the distribution. mbv never adds or removes a Snapcast stream.

## Related

- [Management Service](../../../CONTEXT.md#management-service)
- [Snapcast Service](../../../CONTEXT.md#snapcast-service)
- [Snapcast group](../../../CONTEXT.md#snapcast-group)
- [Snapcast stream](../../../CONTEXT.md#snapcast-stream)
- [Snapclient](../../../CONTEXT.md#snapclient)
- [Service state](../../../CONTEXT.md#service-state)
- [snapcast-snapclient](../snapcast-snapclient/spec.md)
- [gui-snapcast-screen](../gui-snapcast-screen/spec.md)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [service-management](../service-management/spec.md)
- [38 A repeated GUI shape has one mechanics owner](../../../docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md)

## Requirements

### Requirement: The setup collects one Snapserver address

The Snapcast setup collects the Snapserver host, its control port, and optional
TLS material: a CA certificate file and a client certificate with its key. The
host field may carry a `wss://` prefix to select TLS or a `ws://` prefix for a
plaintext connection; any other prefix is refused at the host field.

A required check runs before the parse: an empty host or port is refused at its
own field. The parse refuses, each at its own field, a port that is not a number
between 1 and 65535, a certificate path that is not absolute, a certificate path
on a plaintext host, and a client certificate or key offered without its pair.
The port field starts at the default Snapserver control port 1780.

#### Scenario: An empty host

- **GIVEN** the Snapcast setup form holds no host
- **WHEN** the user submits the form
- **THEN** the refusal SHALL name the host field
- **THEN** no validation attempt SHALL start

#### Scenario: A port of zero

- **GIVEN** the port field holds 0
- **WHEN** the user submits the form
- **THEN** the refusal SHALL name the port field and the allowed range
- **THEN** no validation attempt SHALL start

#### Scenario: A certificate on a plaintext host

- **GIVEN** the host field carries no `wss://` prefix and the CA certificate
  field holds a path
- **WHEN** the user submits the form
- **THEN** the refusal SHALL name the certificate field
- **THEN** no validation attempt SHALL start

#### Scenario: Half a client certificate pair

- **GIVEN** the host field carries the `wss://` prefix and the client
  certificate field holds a path while the key field is empty
- **WHEN** the user submits the form
- **THEN** the refusal SHALL name the missing key field

### Requirement: Setup succeeds

A submitted setup validates off the core thread with one connection attempt and
one RPC-version check, with no reconnect. A second submit while one validation
runs is refused. Each attempt carries a generation; only a completion whose
generation still matches may apply.

A success saves the setup in memory and on disk, replaces any running worker
under a new generation, and connects. The form holds its typed values through
the validation and the connect, and closes when the Service reports Ready.

Replacing the server keeps the per-machine Snapclient options the previous
record carried: a new host or port never resets them.

#### Scenario: A validated host and port

- **GIVEN** the Snapcast setup form holds a reachable Snapserver
- **WHEN** the user submits the form and the validation succeeds
- **THEN** the setup SHALL be saved in memory and on disk
- **THEN** the Service SHALL move to Connecting under the new worker
- **THEN** the form SHALL stay open with its typed values until Ready

#### Scenario: A replaced server

- **GIVEN** a saved setup carries a Snapclient player and launch options
- **WHEN** the user submits a setup for another Snapserver
- **THEN** the saved record SHALL keep those options

### Requirement: Setup fails on an unreachable host

A failed validation lands its error in the form and restores the Service state
the submit captured. The previous setup stays unchanged in memory and on disk. A
validated setup whose durable save fails changes nothing in memory and on disk,
and the running worker keeps reporting under the generation the failed attempt
left behind.

#### Scenario: An unreachable host

- **GIVEN** a saved setup is Ready
- **WHEN** a submit for another host fails its validation
- **THEN** the form SHALL show the error
- **THEN** the Service state SHALL return to Ready
- **THEN** the saved setup SHALL stay the previous one

#### Scenario: A failed re-submit

- **GIVEN** the form a saved setup keeps open is submitted again while the
  Service is Ready
- **WHEN** the validation fails
- **THEN** the Service state SHALL return to the state captured at that submit

### Requirement: A cancelled setup keeps the previous worker

Cancelling the form stops a running validation and its attempt, keeps the
previous worker, re-adopts its events, and reverts the fields to the committed
values.

#### Scenario: Cancel during validation

- **GIVEN** a validation runs for a new host
- **WHEN** the user cancels the form
- **THEN** the running worker SHALL keep reporting
- **THEN** the fields SHALL hold the committed values again

### Requirement: The setup form's Test checks the connection without saving

The Test action validates the typed host, port, and certificate fields against
the Snapserver through the same connection a save runs. It writes no committed
record in memory or on disk, moves no Service state, replaces no worker, and
signals no Owner. Its answer lands in the form's success or error line.

#### Scenario: A Test against a reachable Snapserver

- **GIVEN** the form holds a reachable Snapserver
- **WHEN** the user runs the Test
- **THEN** the form SHALL report the success
- **THEN** the committed setup and the Service state SHALL stay unchanged

### Requirement: The user removes Snapcast

Removal asks for confirmation. The confirmed removal deletes the saved setup,
closes the connection, clears the held Snapcast state, and returns Snapcast to
Not configured. It clears only Snapcast: no other Service's setup, credential,
or subscription changes.

#### Scenario: The confirmed removal

- **GIVEN** Snapcast is Ready
- **WHEN** the user confirms the removal
- **THEN** the saved setup SHALL be deleted
- **THEN** the held Snapcast state SHALL be dropped
- **THEN** the Service SHALL report Not configured

### Requirement: A save raises the setup revision

The persisted `[snapcast]` record carries a revision. A save whose content
differs from the persisted record raises it; a save whose content matches keeps
it. The revision identifies the record an Owner reread applies.

#### Scenario: An unchanged save

- **GIVEN** the persisted record holds a setup
- **WHEN** the same content is saved again
- **THEN** the revision SHALL stay the same

#### Scenario: A changed save

- **GIVEN** the persisted record holds a setup
- **WHEN** a save changes its content
- **THEN** the revision SHALL rise

### Requirement: The whole-document configuration saves share one lock

Every read-modify-write of the whole configuration file takes one exclusive
advisory lock on a lock file beside the configuration, so one writer never puts
a document it read before another writer's commit back over it. The Owner's
event path takes the lock without waiting: a lock another process holds refuses
the save at once instead of blocking the Owner's event loop.

#### Scenario: Two writers race

- **GIVEN** one process holds the configuration lock for a whole-document save
- **WHEN** another process saves a whole document
- **THEN** that save SHALL wait for the lock, or refuse when it cannot wait

### Requirement: The control connection speaks Snapserver JSON-RPC

The worker connects to the Snapserver's JSON-RPC WebSocket endpoint at
`/jsonrpc` — `ws://` for a plaintext setup, `wss://` with TLS. TLS verifies the
Snapserver certificate against the system roots and, when the setup names one,
the CA file; it presents the client certificate when the setup names a pair.

The handshake sends `Server.GetRPCVersion` first and `Server.GetStatus` second.
A Snapserver whose RPC major version is not 23 is refused, and no state is held
for it. `Server.GetStatus` answers with the full state: the groups with their
Snapclients and the streams.

#### Scenario: A Snapserver of another RPC major version

- **GIVEN** the Snapserver reports an RPC major version mbv does not speak
- **WHEN** the worker runs the handshake
- **THEN** the worker SHALL refuse the connection and report the loss

#### Scenario: A TLS setup

- **GIVEN** the saved setup carries TLS options
- **WHEN** the worker connects
- **THEN** the connection SHALL use `wss://` and verify the Snapserver
  certificate

### Requirement: A lost connection reconnects and reports again

A lost connection reports the loss once and reconnects after a growing delay
that starts at one second and doubles to a one-minute cap. Requests queued while
no connection is open are dropped: they name a state the next handshake
replaces. A successful reconnect reports Ready with the full state again.

A silent link is not death: after the silence bound the worker probes it with a
WebSocket ping, any received frame answers the probe, and a probe that stays
unanswered past the probe bound is a lost connection. A peer that stops reading
surfaces as a send failure, and the same loss path follows.

#### Scenario: The connection drops

- **GIVEN** the worker holds a Ready connection
- **WHEN** the connection drops
- **THEN** the loss SHALL be reported once
- **THEN** the held state SHALL be dropped
- **THEN** the worker SHALL reconnect and report Ready again

#### Scenario: A request queued while disconnected

- **GIVEN** no connection is open
- **WHEN** a request is queued for the worker
- **THEN** the request SHALL be dropped and never sent

### Requirement: The held state follows the server

`Server.OnUpdate` replaces the whole state. A `Client.On*` notification updates
the client inside the group that already holds it; a notification for an unknown
client or group is dropped and invents no group. A group notification updates
its group by id. `Stream.OnUpdate` replaces or adds its stream;
`Stream.OnProperties` replaces the stream's properties object, and a
metadata-only update merges into the properties the stream holds.

A successful response applies as its method names: `Server.GetStatus` and
`Group.SetClients` replace the whole state, each scalar setter applies its own
payload, and `Server.GetRPCVersion` and `Stream.Control` change nothing.

#### Scenario: A client change for an unknown Snapclient

- **GIVEN** the held state lists no Snapclient with that id
- **WHEN** a `Client.On*` notification names it
- **THEN** the held state SHALL stay unchanged

#### Scenario: A metadata-only stream update

- **GIVEN** a stream holds properties with metadata
- **WHEN** a `Stream.OnProperties` notification carries only metadata
- **THEN** the metadata SHALL replace the held metadata and the other
  properties SHALL stay

### Requirement: Every sent request is answered or released

Each sent request records its method and the ids it targets until its response
or error arrives. A response whose id names no pending request is ignored. A
frame that cannot be parsed is dropped with a log; a malformed element inside a
batch is isolated and its siblings still parse, and the malformed element
answers the request it carried with a synthetic error so no request waits
forever behind a frame that cannot be read. A JSON-RPC error response releases
its request, leaves the held state untouched, and flashes an error toast.

#### Scenario: A response to a request mbv never sent

- **GIVEN** the pending map holds no request with that id
- **WHEN** a response carries that id
- **THEN** the held state SHALL stay unchanged

#### Scenario: A refused change

- **GIVEN** the Snapserver answers a request with a JSON-RPC error
- **WHEN** the error arrives
- **THEN** the held state SHALL stay unchanged
- **THEN** an error toast SHALL name the failed action

### Requirement: A user change is sent as one JSON-RPC request

mbv changes the Snapserver only by user request. The methods are
`Client.SetVolume`, `Client.SetLatency`, `Client.SetName`, `Group.SetMute`,
`Group.SetStream`, `Group.SetClients`, `Group.SetName`, and `Stream.Control`.
mbv sends no other method and never sends a request that adds or removes a
stream. Nothing is sent while the Service is not Ready, and a request that names
an id the held state does not know is a no-op.

A volume request carries the Snapclient's mute flag unchanged: a volume change
never changes mute. A mute toggle is a volume request that carries the new mute
flag with the Snapclient's effective percent.

#### Scenario: A change while not Ready

- **GIVEN** the Service is not Ready
- **WHEN** the user changes a volume
- **THEN** no request SHALL be sent

#### Scenario: A change for a Snapclient that left

- **GIVEN** the held state holds no Snapclient with that id
- **WHEN** the user changes its volume
- **THEN** no request SHALL be sent

### Requirement: Volume and latency sliders coalesce

A slider runs through a per-key coalescing machine: one key is one Snapclient
and one property. At most one request per key is in flight and at most one value
waits pending. A new value while a request is in flight replaces the pending
value. When the response arrives the pending value goes out only when it differs
from the value sent. A failed request abandons its slot, so the next value goes
out at once. A one-shot command sent during a drag carries the machine's
effective value for its key, not the last value the held state reports.

#### Scenario: A drag sends one request at a time

- **GIVEN** a volume request for one Snapclient is in flight
- **WHEN** the user drags the slider through three more values
- **THEN** one pending value SHALL wait, each new value replacing it
- **THEN** the last value SHALL go out when the response arrives

#### Scenario: A failed slider request

- **GIVEN** a slider request for one key fails
- **WHEN** the user moves the slider again
- **THEN** the new value SHALL go out at once

### Requirement: A group volume change scales its members proportionally

A group's volume is the mean of its connected Snapclients' percents, rounded; a
connected Snapclient that reports no volume does not take part, and a group with
no connected reporting Snapclient has no volume. A group volume change scales
each connected Snapclient's percent proportionally — the rise and the fall
respect the members' relative levels — clamped to 0 through 100, with each
member's mute carried unchanged. A change to the value the group already holds
sends nothing.

A volume percent that arrives from the Snapserver is clamped to 0 through 100
before any arithmetic reads it.

#### Scenario: A proportional rise

- **GIVEN** a group holds two connected Snapclients at 20 and 40 percent
- **WHEN** the user raises the group volume
- **THEN** each Snapclient SHALL receive its scaled target with its mute
  unchanged

#### Scenario: A group with no volume

- **GIVEN** a group holds no connected Snapclient that reports a volume
- **WHEN** the user moves the group volume slider
- **THEN** no request SHALL be sent

### Requirement: Snapclients move between groups

A move into one named group is one `Group.SetClients` for that group: its
current members plus each named Snapclient that is not already a member. A move
to a group of each Snapclient's own is one `Group.SetClients` per source group,
its members minus the named Snapclients: a group whose every member leaves is
sent the empty member list, and the Snapserver reads that as one new group per
moved Snapclient and deletes the emptied group. A Snapclient already in the
target group alone moves nothing.

#### Scenario: Two Snapclients join one group

- **GIVEN** two Snapclients sit in two groups
- **WHEN** the user moves both into one named group
- **THEN** one `Group.SetClients` SHALL carry the target group's members plus
  both Snapclients

#### Scenario: Two Snapclients leave for groups of their own

- **GIVEN** two Snapclients share one group
- **WHEN** the user moves both to groups of their own
- **THEN** one `Group.SetClients` SHALL carry the empty member list

