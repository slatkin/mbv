# ctrl-protocol Specification

## Purpose
TBD - created by archiving change daemon-multi-connection. Update Purpose after archive.

## Related

- [ADR 0007: Daemon Control Authority Across Ctrl And Emby Remote](../../../docs/adr/0007-daemon-control-authority.md)
- [ADR 0014: Multi-Connection Ctrl Model](../../../docs/adr/0014-multi-connection-model.md)
- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [ADR 0020: Remove Legacy Ctrl Protocol Shapes](../../../docs/adr/0020-remove-legacy-ctrl-protocol.md)
- [ADR 0048: Packaged mbvd Takes Service Credentials From Its Queue](../../../docs/adr/0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
- [ADR 0052: The Owner Holds the Output Worker](../../../docs/adr/0052-the-owner-holds-the-output-worker.md)
- [ADR 0053: The Owner Serves Filesystem Tracks for Playback Only](../../../docs/adr/0053-the-owner-serves-filesystem-tracks-for-playback-only.md)
- [Control credential](../../../CONTEXT.md#control-credential)
- [Service credential](../../../CONTEXT.md#service-credential)
- [Queue credential](../../../CONTEXT.md#queue-credential)
- [Service setup](../../../CONTEXT.md#service-setup)
- [Setup generation](../../../CONTEXT.md#setup-generation)
- [Wire identity](../../../CONTEXT.md#wire-identity)
- [Attach](../../../CONTEXT.md#attach)
- [Client](../../../CONTEXT.md#client)
- [Owner process](../../../CONTEXT.md#owner-process)
- [Stay-alive](../../../CONTEXT.md#stay-alive)
- [Player owner](../../../CONTEXT.md#player-owner)
- [mbvd](../../../CONTEXT.md#mbvd)
- [Audio-only owner](../../../CONTEXT.md#audio-only-owner)
- [Play here](../../../CONTEXT.md#play-here)
- [QueueItem](../../../CONTEXT.md#queueitem)
- [EmbyItem](../../../CONTEXT.md#embyitem)
- [Twitch item](../../../CONTEXT.md#twitch-item)
- [Start slot](../../../CONTEXT.md#start-slot)
- [Named queue](../../../CONTEXT.md#named-queue)
- [Slot-run move](../../../CONTEXT.md#slot-run-move)
- [Output switch](../../../CONTEXT.md#output-switch)
- [Output priority](../../../CONTEXT.md#output-priority)
- [Output device](../../../CONTEXT.md#output-device)
- [Speaker control](../../../CONTEXT.md#speaker-control)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Filesystem Service](../../../CONTEXT.md#filesystem-service)
- [Shared track](../../../CONTEXT.md#shared-track)
- [ctrl-protocol-conformance](../ctrl-protocol-conformance/spec.md)
- [subsonic-playback](../subsonic-playback/spec.md)
- [packaged-daemon-service-runtime](../packaged-daemon-service-runtime/spec.md)
- [packaged-queue-credentials](../packaged-queue-credentials/spec.md)
- [mbvd-service-administration](../mbvd-service-administration/spec.md)
- [unified-playback-queue](../unified-playback-queue/spec.md)
- [snapcast-snapclient](../snapcast-snapclient/spec.md)
- [window-video-route](../window-video-route/spec.md)
- [local-audio-output](../local-audio-output/spec.md)
- [output-priority](../output-priority/spec.md)
- [filesystem-playback](../filesystem-playback/spec.md)

## Requirements

### Requirement: Protocol version 10 is current

The ctrl protocol version SHALL be 10. Clients and daemons SHALL negotiate
protocol version 10 during the hello handshake and SHALL reject a peer
reporting any other version before the client sends credential-bearing or
command messages. Peer compatibility is exact equality with 10; there is no
range negotiation and no backward-compatibility path for a different version.

The version number changes only with a deliberate protocol bump. A bump is
non-additive by definition and requires explicit user approval: every bump
kills all running daemons and clients until the user restarts them,
so a bump is never a ride-along with a refactor. The capability rule (additive
changes advertise themselves without a version change) continues to apply.

Version history the next person to touch the handshake should know:

- Version 10 bumped for the `EmbyItem` wire-shape change: the required
  `director`/`genre` fields on v9 peers were replaced by defaultable
  `genres`/`people`/`external_urls`. A v9 peer silently drops every
  `UnifiedQueue*` command from a v10 client because the removed required
  fields fail deserialization; undeserializable ctrl lines are skipped
  without a log.
- Version 11 was briefly reserved for the `run_identity` tuple→scalar
  wire-shape change in `PlayerEvent::Stopped`/`TrackCompleted`, but that bump
  was withdrawn: the dropped tuple slot was a hardcoded `PlaybackRequestId`
  of 0, i.e. dead data, so the wire keeps the protocol-10 pair shape and
  version 10 stays current. A bare scalar remains accepted on decode.

#### Scenario: v10 client connects to v10 daemon

- **WHEN** a client and daemon both report protocol version 10
- **THEN** the connection SHALL proceed with current semantics

#### Scenario: peer reporting any other version is rejected

- **WHEN** a peer reports any version other than 10 during the hello handshake
- **THEN** the peer SHALL be rejected for a protocol-version mismatch

#### Scenario: client receiving a mismatched daemon hello refuses without credentials

- **WHEN** a version-10 client receives a daemon hello reporting any other version
- **THEN** the client SHALL refuse the connection without sending a Remote Service credential
- **THEN** the failure message SHALL identify a protocol-version mismatch

### Requirement: Acknowledged local-daemon shutdown request

The ctrl protocol SHALL carry a client-to-daemon lifecycle request for coordinated
shutdown. It SHALL be distinct from the player `Stop` command. The daemon SHALL return a
request-specific acceptance or rejection response; enqueueing the request on the client is
not acknowledgement.

The daemon SHALL accept the request only from an authenticated local Unix ctrl connection.
It SHALL reject the request from a TCP ctrl connection without stopping playback or the
daemon.

#### Scenario: Local request is accepted

- **WHEN** an authenticated client sends the request over the daemon's local Unix ctrl connection
- **WHEN** the daemon durably persists its authoritative queue
- **THEN** the daemon SHALL send `ShutdownAccepted` to the requester
- **THEN** the daemon SHALL begin its existing deliberate-shutdown sequence

#### Scenario: TCP request is rejected

- **WHEN** an authenticated client sends the request over a TCP ctrl connection
- **THEN** the daemon SHALL send `ShutdownRejected` to that client
- **THEN** playback and the daemon SHALL continue running

#### Scenario: Persistence failure rejects shutdown

- **WHEN** a permitted local client requests shutdown
- **WHEN** the daemon cannot durably persist its authoritative queue
- **THEN** the daemon SHALL send `ShutdownRejected` with a diagnostic reason
- **THEN** the daemon SHALL remain running and SHALL keep every client connected

#### Scenario: Accepted request performs deliberate shutdown

- **WHEN** the requester receives `ShutdownAccepted`
- **THEN** every connected client SHALL receive the deliberate-shutdown notification
- **THEN** the daemon SHALL stop playback and exit, releasing its owner lock

#### Scenario: Player stop does not stop the daemon

- **WHEN** a connected client sends the player `Stop` command
- **THEN** playback SHALL stop
- **THEN** the daemon SHALL continue running and clients SHALL remain connected

#### Scenario: Local lifecycle request while Emby remote holds authority

- **WHEN** playback authority is `EmbyRemote`
- **WHEN** an authenticated local Unix ctrl client requests shutdown
- **THEN** the request SHALL be evaluated as lifecycle control without first transferring
  playback authority to Ctrl
- **THEN** the request SHALL be accepted if authoritative queue persistence succeeds

### Requirement: Authority-on-connect behavior
When a ctrl client connects, the daemon SHALL NOT override authority if it is currently `EmbyRemote`. The new client SHALL receive the initial state snapshot and SHALL receive broadcasts, but its commands SHALL be rejected until authority returns to `Ctrl`.

#### Scenario: Client connects while Emby has authority
- **WHEN** authority is `EmbyRemote`
- **WHEN** a new ctrl client connects and completes the hello handshake
- **THEN** the daemon SHALL send the initial state snapshot to the new client
- **THEN** authority SHALL remain `EmbyRemote`
- **THEN** commands from the new client SHALL be rejected with `CommandRejected { reason: "Emby remote has authority" }`

#### Scenario: Client connects while ctrl has authority
- **WHEN** authority is `Ctrl`
- **WHEN** a new ctrl client connects and completes the hello handshake
- **THEN** authority SHALL remain `Ctrl`
- **THEN** commands from the new client SHALL be accepted

### Requirement: CommandRejected for authority reasons
The daemon SHALL send `CtrlEvent::CommandRejected` to a ctrl client when the client sends a command while Emby remote has authority.

#### Scenario: Ctrl client sends command while Emby has authority
- **WHEN** an Emby remote control session is active (authority is `EmbyRemote`)
- **WHEN** a connected ctrl client sends a player command
- **THEN** the daemon SHALL NOT execute the command
- **THEN** the daemon SHALL send `CtrlEvent::CommandRejected` with reason "Emby remote has authority" to that client
- **THEN** the client SHALL remain connected

### Requirement: Authority return on ctrl command
The daemon SHALL return authority to ctrl when a ctrl client sends a command after Emby remote has gone silent.

#### Scenario: Ctrl command after Emby remote stops
- **WHEN** authority is `EmbyRemote`
- **WHEN** no Emby remote commands have been received for the current session
- **WHEN** a ctrl client sends a player command
- **THEN** the daemon SHALL set authority to `Ctrl`
- **THEN** the daemon SHALL execute the command
- **THEN** all connected ctrl clients SHALL receive the state broadcast

### Requirement: Authority-on-disconnect behavior
When a ctrl client disconnects, the daemon SHALL clear authority to `None` only if it was the last connected ctrl client and authority was `Ctrl`. Individual client disconnects SHALL NOT change authority if other clients remain.

#### Scenario: One client disconnects while others remain
- **WHEN** authority is `Ctrl` and multiple ctrl clients are connected
- **WHEN** one ctrl client disconnects
- **THEN** authority SHALL remain `Ctrl`
- **THEN** remaining clients SHALL continue sending commands

#### Scenario: Last client disconnects
- **WHEN** authority is `Ctrl` and only one ctrl client is connected
- **WHEN** that client disconnects
- **THEN** authority SHALL change to `None`
- **THEN** playback SHALL continue (daemon does not stop)

#### Scenario: Client disconnects while Emby has authority
- **WHEN** authority is `EmbyRemote`
- **WHEN** a ctrl client disconnects
- **THEN** authority SHALL remain `EmbyRemote`

### Requirement: Disconnected event for Emby authority is a notification
The daemon SHALL send `CtrlEvent::Disconnected { reason: TakenOverByEmbyRemote }` to all connected ctrl clients when Emby remote takes authority. This SHALL be a notification only; the daemon SHALL NOT send `CtrlOutbound::Close` and the connection SHALL remain open.

#### Scenario: Emby remote takes authority while ctrl clients are connected
- **WHEN** one or more ctrl clients are connected
- **WHEN** an Emby remote command succeeds and authority changes to `EmbyRemote`
- **THEN** the daemon SHALL broadcast `Disconnected { reason: TakenOverByEmbyRemote }` to all connected ctrl clients
- **THEN** the daemon SHALL NOT send `CtrlOutbound::Close`
- **THEN** all ctrl clients SHALL remain connected

### Requirement: Local daemon control authentication is Service-independent
The Local daemon SHALL authenticate ctrl clients with a stable mbv-owned Control credential scoped to that Player owner. It SHALL NOT use, validate, or receive an Emby or Audiobookshelf Service credential as its control credential.

#### Scenario: Client presents the Local daemon Control credential
- **WHEN** a client presents the valid Control credential during the ctrl handshake
- **THEN** the Local daemon SHALL authenticate the client independently of all Remote Service states

#### Scenario: Client presents a Service credential as control authentication
- **WHEN** a client presents an Emby or Audiobookshelf credential where the Local daemon requires its Control credential
- **THEN** the Local daemon SHALL reject the connection
- **THEN** it SHALL NOT attempt to validate that credential with a Remote Service

#### Scenario: Feed-only client attaches
- **WHEN** a client has no configured Remote Service but presents the valid Local daemon Control credential
- **THEN** the Local daemon SHALL accept the ctrl connection

### Requirement: Control authentication is role-specific
The Local daemon SHALL authenticate ctrl clients with its stable same-user Control credential. Packaged `mbvd` SHALL perform no application-level ctrl authentication: Unix-socket filesystem permissions and reachability of its configured TCP listener on the trusted LAN SHALL be the access boundaries. Neither role SHALL use, validate, or receive a Remote Service credential as ctrl authentication. This replaces the former capability-gated legacy Emby-token fallback; v9 has no `auth_token` field or legacy authentication path.

#### Scenario: Client presents the Local daemon Control credential
- **WHEN** a client presents the valid Control credential to a Local daemon during the ctrl handshake
- **THEN** the Local daemon SHALL authenticate it independently of all Remote Service states

#### Scenario: Client attaches to packaged mbvd over Unix
- **WHEN** a client reaches packaged `mbvd` through its configured Unix ctrl socket
- **THEN** packaged `mbvd` SHALL accept protocol-compatible ctrl without requesting application credentials
- **THEN** operating-system socket permissions SHALL remain the access boundary

#### Scenario: Client attaches to packaged mbvd over TCP
- **WHEN** a client reaches packaged `mbvd` through its configured TCP listener
- **THEN** packaged `mbvd` SHALL accept protocol-compatible ctrl without requesting application credentials
- **THEN** trusted-LAN reachability SHALL remain the access boundary

#### Scenario: TCP listener is at its connection limit
- **WHEN** a peer connects to a Player owner's TCP ctrl listener while 32 TCP ctrl connections are open
- **THEN** the Player owner SHALL close the new connection without a hello
- **THEN** the next connection after one of the 32 closes SHALL be served

#### Scenario: One peer address holds its per-peer share of TCP ctrl connections
- **WHEN** one peer address already holds its per-peer limit of TCP ctrl connections on a Player owner's TCP ctrl listener
- **THEN** the Player owner SHALL close that address's new connection as it closes one at the whole connection limit
- **THEN** a connection from another peer address SHALL still be served

#### Scenario: A TCP ctrl peer delivers its hello too slowly
- **WHEN** a peer's hello line does not arrive within the Player owner's one total hello deadline, however many bytes of it arrive before each read timeout
- **THEN** the Player owner SHALL close the connection and free its connection slot for the next peer

#### Scenario: Client has a legacy Service credential configured
- **WHEN** a v9 client connects to a v9 packaged daemon while it has a legacy Emby credential locally
- **THEN** the client SHALL NOT transmit that credential during ctrl admission
- **THEN** the daemon hello and client hello SHALL contain no Service-credential field

### Requirement: Packaged owner-service reconciliation is local-only
The v9 ctrl protocol SHALL carry `CtrlCmd::ApplyServiceSetup { kind, revision }` and the matching `CtrlEvent::ServiceSetupApplied { kind, revision }` or `CtrlEvent::ServiceSetupRejected { kind, revision, reason }` for `ServiceKind::Emby`, `ServiceKind::Audiobookshelf`, `ServiceKind::Subsonic`, and `ServiceKind::Filesystem`. For Filesystem, `revision` is the `[filesystem]` revision, and the per-user Owner process SHALL reread its folders and the Filesystem enabled flag, end the tokens of folders that are gone, and close its share listeners when no folder remains or the Service is disabled. It SHALL carry no setup values, identity hash, or Service credential. `reason` SHALL be one of `UnsupportedService`, `RevisionMismatch`, `StorageUnavailable`, or `TransitionRejected`. Packaged `mbvd` SHALL accept `ApplyServiceSetup` only for Emby and only over its local Unix ctrl socket. It has no stored Audiobookshelf, Subsonic, or Filesystem setup and SHALL reject `ApplyServiceSetup` for those kinds on every transport. When the daemon's stored Emby setup has been removed and it receives `ApplyServiceSetup` for Emby with the revision of its installed Emby runtime, it SHALL drop that runtime, stop its WebSocket and capability updates, clear its Emby credentials, purge Emby Bound slots, and answer `ServiceSetupApplied`. An absent setup without a matching installed runtime revision SHALL reject with `StorageUnavailable` or `RevisionMismatch`.

#### Scenario: Packaged Unix ctrl applies a persisted setup
- **WHEN** a packaged-daemon local Unix client sends `ApplyServiceSetup` for a committed Emby setup revision
- **THEN** the daemon SHALL return an applied or explicitly rejected response for that request

#### Scenario: Packaged Unix ctrl removes an installed Emby runtime
- **WHEN** the stored Emby setup is absent and a packaged-daemon local Unix client sends `ApplyServiceSetup` for Emby with the installed runtime's revision
- **THEN** the daemon SHALL drop the Emby runtime and credentials, purge Emby Bound slots, and return `ServiceSetupApplied`

#### Scenario: Packaged Unix ctrl sends a non-Emby kind
- **WHEN** a packaged-daemon local Unix client sends `ApplyServiceSetup` for Audiobookshelf, Subsonic, or Filesystem
- **THEN** the daemon SHALL return `ServiceSetupRejected` with `UnsupportedService` without changing Service runtime state

#### Scenario: TCP client sends owner administration to a packaged daemon
- **WHEN** a TCP client sends `ApplyServiceSetup` to a packaged daemon
- **THEN** the daemon SHALL reject the request without changing Service runtime state

#### Scenario: Cross-owner client sends owner administration
- **WHEN** a client attached to one owner sends `ApplyServiceSetup` to a different owner process it is not the local client of
- **THEN** the receiving owner SHALL reject the request without rereading Service storage or changing runtime state

#### Scenario: The Owner applies a Filesystem folder change
- **WHEN** the Client removes a Filesystem folder and sends `ApplyServiceSetup` for Filesystem with the new revision over the Owner's Unix socket
- **THEN** the Owner ends the tokens of that folder's tracks and answers `ServiceSetupApplied`

### Requirement: Transport-scoped lifecycle authority remains enforced
Removing packaged ctrl application authentication SHALL NOT broaden local-only lifecycle privileges. Requests restricted to this machine's Local daemon or a local Unix transport SHALL remain rejected over packaged TCP ctrl.

#### Scenario: TCP client requests daemon shutdown
- **WHEN** a protocol-compatible TCP ctrl client requests coordinated daemon shutdown
- **THEN** the daemon SHALL reject the lifecycle request without stopping playback or the daemon

#### Scenario: Allowed local Unix client requests lifecycle control
- **WHEN** an allowed local Unix ctrl client submits a lifecycle request permitted for that daemon role
- **THEN** the request SHALL be evaluated under its existing transport and role restrictions

### Requirement: Audio-only capability remains additive within a protocol version
Adding or removing the audio-only capability alone SHALL NOT change a ctrl protocol version, and an otherwise compatible peer that does not recognize it SHALL ignore it as specified by the base requirement. This SHALL NOT prohibit a deliberate protocol-version bump required by a non-additive hello-field removal or handshake-framing change.

#### Scenario: v9 daemon advertises audio-only
- **WHEN** otherwise v9-compatible peers negotiate and the daemon is audio-only
- **THEN** the daemon SHALL advertise the audio-only capability
- **THEN** a v9 peer that does not recognize that capability SHALL retain the base capability fallback behavior

### Requirement: Disconnect reason for deliberate daemon shutdown
The `DisconnectReason` enum SHALL carry a variant meaning "the daemon is shutting down
deliberately". The daemon SHALL broadcast `CtrlEvent::Disconnected` with that reason to every
connected client before closing their connections during an explicit shutdown. Unlike the Emby
authority reason, this reason SHALL indicate that the connection is about to close.

#### Scenario: Daemon shuts down explicitly
- **WHEN** the daemon begins an explicit shutdown with clients connected
- **THEN** the daemon SHALL broadcast `CtrlEvent::Disconnected` with the shutdown reason to all connected clients
- **THEN** the daemon SHALL then close those connections

#### Scenario: Client classifies the disconnect
- **WHEN** a client receives `CtrlEvent::Disconnected` with the shutdown reason
- **THEN** the client SHALL treat the subsequent connection close as expected
- **THEN** the client SHALL NOT synthesise a stopped-playback event as it does for an unexpected close

#### Scenario: Emby authority reason is unchanged
- **WHEN** a client receives `CtrlEvent::Disconnected { reason: TakenOverByEmbyRemote }`
- **THEN** the client SHALL treat it as a notification and SHALL remain connected

### Requirement: Audio-only capability advertisement

A daemon that cannot play non-audio items SHALL advertise an audio-only
capability in its hello handshake. The capability SHALL be additive: the
protocol version SHALL NOT change, and a peer that does not recognise the
capability SHALL ignore it and behave as it does without it.

#### Scenario: Audio-only daemon greets a client

- **WHEN** a daemon running audio-only accepts a ctrl connection
- **THEN** its hello SHALL include the audio-only capability

#### Scenario: Daemon that can play video greets a client

- **WHEN** a daemon that can play non-audio items accepts a ctrl connection
- **THEN** its hello SHALL NOT include the audio-only capability

#### Scenario: Client that does not know the capability

- **WHEN** a client that does not recognise the audio-only capability connects
  to a daemon advertising it
- **THEN** the connection SHALL proceed
- **THEN** the client SHALL submit playback as it does today
- **THEN** the daemon SHALL admit that submission on its normal terms

### Requirement: Capability is the primary routing signal, rejection the backstop

A client that recognises the audio-only capability SHALL use it to decide where
to send eligible explicit playback before submitting. Relationship eligibility
is a client concern independent of the handshake. The existing structured
rejection SHALL remain available for cases the client did not anticipate, and
SHALL NOT be the mechanism a client relies on to discover that a daemon is
audio-only.

#### Scenario: Client routes before submitting

- **WHEN** a client holding a connection to a daemon advertising audio-only
  decides where to send a non-audio selection
- **THEN** it SHALL decide from the advertised capability
- **THEN** it SHALL NOT submit the selection in order to learn the answer from a
  rejection

### Requirement: Audiobookshelf daemon state is additively negotiated
The ctrl hello SHALL advertise additive capabilities for Audiobookshelf queue transport and provider-qualified progress events without changing `CTRL_PROTOCOL_VERSION`. Capability advertisement SHALL indicate binary protocol support and SHALL NOT reveal owner setup or readiness.

#### Scenario: Capable daemon greets a client
- **WHEN** a daemon binary supports Audiobookshelf queue and progress wire behavior
- **THEN** its hello SHALL advertise those capabilities independently of installed Service state

#### Scenario: Older peer connects
- **WHEN** a peer does not recognize the Audiobookshelf capabilities
- **THEN** the connection and every previously supported ctrl behavior SHALL continue compatibly

### Requirement: Acknowledged Audiobookshelf progress has a provider-qualified event
The ctrl protocol SHALL define an event containing Audiobookshelf podcast identity, acknowledged position and completion state, and setup generation. The event SHALL contain no API key, Authorization header, resolved URL, or playback `sessionId`.

#### Scenario: Owner has acknowledged progress to publish
- **WHEN** later daemon playback code emits acknowledged Audiobookshelf progress
- **THEN** the protocol event SHALL preserve provider-qualified identity and generation without exposing lifecycle secrets

### Requirement: Progress events are gated per connection
An Audiobookshelf progress event SHALL be sent only to connected peers that negotiated its capability. Peers without the capability SHALL receive no substitute unknown event and SHALL retain their existing state stream.

#### Scenario: Mixed-version clients are attached
- **WHEN** one connected client supports Audiobookshelf progress and another does not
- **THEN** only the capable client SHALL receive the provider-qualified progress event
- **THEN** both clients SHALL continue receiving every state event they otherwise support

### Requirement: Active daemon playback emits acknowledged Audiobookshelf progress
An active daemon Player owner SHALL emit the provider-qualified Audiobookshelf progress event whenever it acknowledges owned playback progress, carrying episode identity, acknowledged position and completion state, and setup generation. The emission SHALL remain gated per connection so only peers that negotiated the capability receive it, and SHALL contain no API key, Authorization header, resolved URL, or playback `sessionId`.

#### Scenario: Owner acknowledges progress with a capable client attached
- **WHEN** an active daemon owner acknowledges Audiobookshelf progress for the active episode and a capable client is attached
- **THEN** the daemon SHALL emit the provider-qualified progress event to that client with current setup generation

#### Scenario: Owner acknowledges completion
- **WHEN** the owner acknowledges final progress at natural episode completion
- **THEN** the emitted event SHALL carry the finished state and acknowledged position

#### Scenario: No capable client is attached
- **WHEN** the owner acknowledges progress while no attached peer negotiated the Audiobookshelf progress capability
- **THEN** the owner SHALL continue synchronizing and finalizing playback and SHALL emit no substitute unknown event

### Requirement: Same-user Local daemon reconciles owner service setup on client signal
The v9 ctrl protocol SHALL let an attached same-user client signal a Local daemon to reread its own owner-local Service setup by sending `CtrlCmd::ApplyServiceSetup { kind, revision }` over the Local daemon's own control socket. The Local daemon SHALL respond with `CtrlEvent::ServiceSetupApplied { kind, revision }` or `CtrlEvent::ServiceSetupRejected { kind, revision, reason }`. The request and response SHALL carry no setup values, identity hash, or Service credential.

#### Scenario: Local daemon applies a client's setup signal
- **WHEN** an attached same-user client sends `ApplyServiceSetup` to its Local daemon for a Service revision matching the daemon's persisted setup
- **THEN** the Local daemon SHALL reread its own storage and return `ServiceSetupApplied`

#### Scenario: Local daemon rejects a mismatched or unsupported signal
- **WHEN** an attached same-user client sends `ApplyServiceSetup` for a revision other than the persisted one, or for a Service the Local daemon does not hold owner context for
- **THEN** the Local daemon SHALL return `ServiceSetupRejected` with `RevisionMismatch` or `UnsupportedService`
- **THEN** it SHALL keep its runtime unchanged

#### Scenario: Credentials never cross the signal
- **WHEN** a client signals a Local daemon to reread owner Service setup
- **THEN** no Service credential, Authorization value, or resolved setup value SHALL appear in the request or response

### Requirement: A command with no ctrl wire form is refused fail-closed

The ctrl transport SHALL refuse to encode a Player command that has no wire
representation, returning a refusal to the caller. Refusing such a command SHALL NOT
terminate the sending process or the receiving daemon, SHALL NOT deliver a partial
command, and SHALL NOT mutate queue or playback state.

#### Scenario: Client attempts a command with no wire form

- **WHEN** a Client attempts to transmit a Player command that the ctrl transport cannot encode
- **THEN** the transport SHALL return a refusal to the caller instead of transmitting
- **AND** the sending process SHALL remain alive
- **AND** the caller SHALL receive the refusal so it can be presented

#### Scenario: Refusal leaves playback state untouched

- **WHEN** a command is refused for having no wire form
- **THEN** no queue mutation, active-slot change, or playback transition SHALL result from the attempt
- **AND** the daemon SHALL remain connected and serving

### Requirement: A whole-queue replacement can carry a start position

A Player owner that advertises the additive start-position capability SHALL accept an optional start position on a whole-queue replacement that names a start slot, and SHALL start that slot at the given position. The field SHALL be additive within protocol version 10 and SHALL NOT bump the protocol version. A peer that does not advertise the capability SHALL NOT receive the field.

#### Scenario: Owner with the capability

- **WHEN** a Client sends a whole-queue replacement with start slot 2 and a start position of 95 seconds to an owner that advertises the capability
- **THEN** the owner SHALL start slot 2 at 95 seconds

#### Scenario: Replacement without a start position

- **WHEN** a Client sends a whole-queue replacement without a start position
- **THEN** the owner SHALL start the start slot under its per-medium resume source, as before

#### Scenario: Owner without the capability

- **WHEN** the connected owner does not advertise the capability
- **THEN** the Client SHALL NOT send a start position to it

### Requirement: Twitch item transport is additively negotiated
The ctrl hello SHALL advertise an additive capability for Twitch item queue transport without a change to `CTRL_PROTOCOL_VERSION`. A Player owner SHALL send Twitch slots only to peers that advertised the capability. It SHALL refuse a queue operation that carries a Twitch item from a peer that did not advertise it, and SHALL NOT drop the item silently.

#### Scenario: Capable peers exchange a Twitch slot
- **WHEN** both the Owner and the Client advertise the Twitch queue capability and the queue holds a Twitch item
- **THEN** the Client receives the Twitch slot in queue state

#### Scenario: Older peer receives queue state
- **WHEN** a peer without the Twitch queue capability receives queue state that holds a Twitch item
- **THEN** the Twitch slot is omitted for that peer and every other slot arrives unchanged

#### Scenario: Peer without the capability submits a Twitch item
- **WHEN** a peer that did not advertise the Twitch queue capability submits a queue operation that carries a Twitch item
- **THEN** the Owner rejects the operation with a reason and the queue does not change

#### Scenario: Client attached to an Owner without the capability
- **WHEN** the Client's Player owner did not advertise the Twitch queue capability and the user submits a Twitch URL
- **THEN** the Client does not send the item and tells the user that this Player owner cannot play Twitch items

### Requirement: Emby person image fields are additively negotiated

The ctrl hello SHALL advertise the additive `emby-person-images` capability without changing `CTRL_PROTOCOL_VERSION`. The capability SHALL mean that the peer can decode and re-emit the optional person id and primary image tag in unified queue item payloads. Missing fields SHALL decode as empty and SHALL mean that no person photo is known.

#### Scenario: Capable peers round-trip person image fields

- **WHEN** a queue item payload carrying a person id and primary image tag passes between peers that advertise the capability
- **THEN** the receiver decodes both values and re-emits them unchanged

#### Scenario: A payload predates person image fields

- **WHEN** a queue item payload without the person id or primary image tag is decoded
- **THEN** the decode succeeds and both values are empty

### Requirement: The hello carries a wire identity

Every ctrl hello SHALL carry a wire identity: a short deterministic digest of the sender's wire shape. The digest covers the wire shapes of the command, event, and hello messages. The ctrl protocol version and documentation text SHALL NOT affect it; the protocol version keeps its own check. Two binaries with the same wire shape SHALL report the same value. The field SHALL be additive: it SHALL NOT change the protocol version, and a peer that predates it SHALL decode an absent value as empty.

#### Scenario: Two builds with the same wire shape

- **WHEN** two binaries are built from different commits that do not change any ctrl message shape
- **THEN** their hellos SHALL report the same wire identity

#### Scenario: A documentation-only change

- **WHEN** a ctrl message type changes only its documentation text
- **THEN** the wire identity SHALL NOT change

#### Scenario: A wire shape change

- **WHEN** a ctrl message gains or loses a variant or field, renames a wire tag, or changes a field type
- **THEN** the wire identity SHALL change

#### Scenario: A peer that predates the field

- **WHEN** a hello without a wire identity is decoded
- **THEN** the decode SHALL succeed and the wire identity SHALL be empty
- **THEN** the protocol version check SHALL decide compatibility as without this requirement, except where the local Owner gate refuses an empty wire identity

### Requirement: The output switch is additively negotiated

A Player owner that hosts a remote playback output SHALL advertise an additive output-switch capability in its ctrl hello and SHALL accept the output switch command. The command and the capability SHALL be additive within protocol version 10 and SHALL NOT bump the protocol version. A Client SHALL NOT send the command to an owner that does not advertise the capability.

#### Scenario: Owner that hosts a remote output

- **WHEN** the Owner can host a Cast receiver or an Emby Session as its output
- **THEN** its hello advertises the output-switch capability

#### Scenario: Owner that hosts no remote output

- **WHEN** the Player owner is packaged `mbvd`, which has local playback as its only output
- **THEN** its hello does not advertise the output-switch capability

#### Scenario: Client meets an Owner without the capability

- **WHEN** the connected Owner does not advertise the output-switch capability
- **THEN** the Client SHALL NOT send the output switch
- **AND** the Client keeps the prompt whose second answer cancels

#### Scenario: The command carries the same target as a selection

- **WHEN** a Client sends the output switch
- **THEN** it names its target with the same selection shape that the output selection command uses

### Requirement: The snapclient-host capability is additively negotiated

A Player owner that hosts a Snapclient output SHALL advertise the `snapclient-host`
capability in its ctrl hello. Only the Stay-alive owner advertises it: the packaged
`mbvd` and any peer that hosts no Snapclient output SHALL NOT. The capability SHALL
be additive within protocol version 10 and SHALL NOT bump the protocol version. A
Client SHALL NOT send the Snapclient setup reread to a peer that does not advertise
the capability.

#### Scenario: The Stay-alive owner greets a Client

- **WHEN** the per-user Owner process, which hosts a Snapclient output, sends its hello
- **THEN** the hello advertises `snapclient-host`

#### Scenario: A Client meets a peer without the capability

- **WHEN** the connected peer does not advertise `snapclient-host`
- **THEN** the Client SHALL NOT send the Snapclient setup reread

### Requirement: The Snapclient setup reread is a setup-admin command

The Snapclient setup reread carries only the saved record's revision: setup values
never cross ctrl. Its wire tag is `ApplySnapclientSetup`. Only a service-setup admin
connection may send it, and only a peer that advertises `snapclient-host` answers it.

The answer is `SnapclientSetupApplied` with the applied revision or
`SnapclientSetupRejected` with the revision and a reason. The wire tags
`SnapclientSetupApplied`, `SnapclientSetupRejected`, and the reason tags
`RevisionMismatch`, `ProgramMissing`, `Unsupported`, and `StorageUnavailable` are
pinned: a Rust-side rename SHALL NOT move the wire. These messages are additive
within protocol version 10 and SHALL NOT bump the protocol version.

#### Scenario: The reread carries the revision

- **WHEN** a Client signals a changed Snapclient setup
- **THEN** the command carries the persisted record's revision and no setup value

#### Scenario: The owner refuses a stale reread

- **WHEN** the owner's committed record's revision differs from the command's
- **THEN** the answer is `SnapclientSetupRejected` with `RevisionMismatch`

#### Scenario: A peer that hosts no Snapclient output

- **WHEN** a peer without a Snapclient output receives the command
- **THEN** the answer is `SnapclientSetupRejected` with `Unsupported`

### Requirement: Subsonic item transport is additively negotiated
The ctrl hello SHALL advertise an additive capability for Subsonic item queue transport, without a change to `CTRL_PROTOCOL_VERSION`. The capability is a static transport capability: every binary of this change advertises it whether or not a Subsonic setup is stored, exactly like `twitch-queue` and `abs-queue`, so the gates below distinguish only peers built before this capability existed — never a current binary that simply has no Subsonic setup yet. A Player owner SHALL send Subsonic slots only to peers that advertised it. It SHALL refuse a queue operation that carries a Subsonic item from a peer that did not, and SHALL NOT drop the item silently.

#### Scenario: Capable peers exchange a Subsonic slot
- **WHEN** both the Owner and the Client advertise the capability and the queue holds a Subsonic item
- **THEN** the Client receives the Subsonic slot in queue state

#### Scenario: Older peer receives queue state
- **WHEN** a peer without the capability receives queue state that holds a Subsonic item
- **THEN** the Subsonic slot is omitted for that peer and every other slot arrives unchanged

#### Scenario: Peer without the capability submits a Subsonic item
- **WHEN** a peer that did not advertise the capability submits a queue operation that carries a Subsonic item
- **THEN** the Owner rejects the operation with a reason and the queue does not change

#### Scenario: Client attached to an Owner without the capability
- **WHEN** the Client's Player owner did not advertise the capability and the user plays a Subsonic track
- **THEN** the Client does not send the item and tells the user that this Player owner cannot play Subsonic items

### Requirement: Subsonic owner-service reconciliation is capability-gated
A Client SHALL send `ApplyServiceSetup` for the Subsonic kind only to an owner that advertised the Subsonic queue capability. An owner that did not advertise it SHALL NOT be asked, and the committed setup SHALL be kept.

#### Scenario: Setup signal to an older owner
- **WHEN** the Client commits a Subsonic setup and its Local daemon is a binary from before this capability that did not advertise it (a current binary with no stored Subsonic setup always advertises it)
- **THEN** the Client does not send `ApplyServiceSetup` for the Subsonic kind and the committed setup is kept

#### Scenario: Setup signal to a capable owner
- **WHEN** the Client commits a Subsonic setup and its Local daemon advertised the capability
- **THEN** the Client sends `ApplyServiceSetup` for the Subsonic kind with the committed revision

### Requirement: Queue credential transport is additively negotiated
The ctrl hello SHALL carry an additive Queue credential capability without a change to `CTRL_PROTOCOL_VERSION`. Only packaged `mbvd` SHALL advertise it; the Local daemon SHALL NOT. A Client SHALL attach Queue credentials to a whole-queue replacement or an append only when its Player owner advertised the capability, and SHALL attach one for each of Audiobookshelf and Subsonic among the added items that it has a credential for. A Queue credential SHALL have no Emby form.

#### Scenario: Client plays Subsonic items to packaged mbvd
- **WHEN** the Client's Player owner advertised the capability and the user plays Subsonic items there
- **THEN** the replacement SHALL carry the Client's Subsonic credential

#### Scenario: Client plays Emby items to packaged mbvd
- **WHEN** the Client's Player owner advertised the capability and the user plays Emby items there
- **THEN** the replacement SHALL carry no Queue credential

#### Scenario: Client plays to its Local daemon
- **WHEN** the Client's Player owner is the Local daemon, which did not advertise the capability
- **THEN** no queue edit SHALL carry a Queue credential

#### Scenario: Client hands its queue off to packaged mbvd
- **WHEN** the Client hands off a queue with Subsonic items to packaged `mbvd`
- **THEN** the replacement SHALL carry the Client's Subsonic credential

#### Scenario: Client has no setup for a Service among the items
- **WHEN** the Client adds Audiobookshelf items but holds no Audiobookshelf setup
- **THEN** the edit SHALL carry no Audiobookshelf credential and the Owner's reason SHALL name Audiobookshelf

### Requirement: Only a capable Owner accepts Queue credentials
A Player owner that did not advertise the Queue credential capability SHALL reject a queue edit that carries a Queue credential and SHALL NOT change its queue.

#### Scenario: Queue credential reaches a Local daemon
- **WHEN** a queue edit that carries a Queue credential reaches a Local daemon
- **THEN** the Local daemon SHALL reject the edit with a reason and its queue SHALL stay unchanged

### Requirement: The slot-run move is additively negotiated
A Player owner SHALL advertise the `queue-move-slots` capability in its ctrl hello and SHALL accept the slot-run move command. The command names one or more runs; each run lists slots and the slot it lands before, or the tail. The command carries the edit identity and the Named queue as the other queue edits do. Both SHALL be additive within protocol version 10. A Client SHALL NOT send the command to an owner that does not advertise the capability.

#### Scenario: A current owner greets a Client
- **WHEN** the per-user Owner process or a current packaged `mbvd` sends its hello
- **THEN** the hello advertises `queue-move-slots`

#### Scenario: A Client meets a peer without the capability
- **WHEN** the connected peer does not advertise `queue-move-slots`
- **THEN** the Client SHALL NOT send the slot-run move to it

#### Scenario: The protocol version stays
- **WHEN** a current binary sends its hello
- **THEN** its protocol version is 10

### Requirement: Window video route switching is additively negotiated

The local Player owner SHALL advertise `window-video-handoff` in its ctrl hello and accept the additive window-video-route switch command (`in_window: bool`) within protocol version 10 without a version bump. Packaged `mbvd` SHALL NOT advertise it. Only a local Controller that advertised `window-video-route` MAY issue it; ineligible peers SHALL be ignored. Clients SHALL send it only when advertised, falling back to passive offer/withdraw otherwise.

#### Scenario: Local owner advertises window-video-handoff

- **WHEN** the per-user local Owner sends its ctrl hello
- **THEN** the hello advertises `window-video-handoff` and keeps protocol version 10

#### Scenario: Packaged mbvd does not advertise window-video-handoff

- **WHEN** packaged `mbvd` sends its ctrl hello
- **THEN** the hello does not advertise `window-video-handoff`

#### Scenario: Client connected to an owner without window-video-handoff

- **GIVEN** the connected local Owner advertised `window-video-route` but not `window-video-handoff`
- **WHEN** the user toggles video-in-window
- **THEN** the Client sends the passive offer or withdraw command instead of the switch command

#### Scenario: Ineligible peer sends the switch command

- **GIVEN** a connection that did not advertise `window-video-route` or is not a local Controller
- **WHEN** that connection sends the window-video-route switch command
- **THEN** the Owner does not change its window video route or active playback

#### Scenario: The Owner withdraws a core request additively

- **GIVEN** the route holder has not answered the Owner's core request for a run
- **WHEN** the Owner withdraws that request
- **THEN** it sends `window_video_core_stop` for that run, inside protocol version 10, to the route holder only

### Requirement: A run's mute change is reported as it happens

The Owner SHALL relay a run's muted property transition to attached Clients as the additive player event `MutedChanged(bool)`, inside `CTRL_PROTOCOL_VERSION` 10 and with no version bump, so a Client's mirror of that owner's status carries a mute change without waiting for the next periodic status broadcast. A peer that does not know the event SHALL skip that line and keep its connection, which is how every additive player event travels.

#### Scenario: A mute change reaches a Client at once

- **GIVEN** a Client attached to a local Player owner whose run plays
- **WHEN** the run's mute changes, from the GUI, from inside the `mpv` window, or from a remote
- **THEN** the Owner relays `MutedChanged` with the new value, and the Client's mirror of the owner's status carries it before the next periodic status broadcast

#### Scenario: A peer that predates the event keeps its connection

- **GIVEN** a Client that does not know `MutedChanged` is attached to a newer local Owner
- **WHEN** the run's mute changes
- **THEN** the Client skips the line it cannot decode, stays connected, and keeps playing

### Requirement: The output-devices capability is additively negotiated

The local Owner SHALL advertise the `output-devices` capability in its ctrl hello, and so SHALL the GUI Client on its link to the local Owner. The GUI Client SHALL NOT advertise it to a peer. Packaged `mbvd` SHALL NOT advertise it. The capability SHALL be additive within protocol version 10 and SHALL NOT bump the protocol version. A Client SHALL NOT send an output-device command to a peer that does not advertise it, and the Owner SHALL NOT send the output-device state to such a peer.

#### Scenario: The local Owner greets a Client

- **WHEN** the per-user Owner process sends its hello
- **THEN** the hello advertises `output-devices`

#### Scenario: A packaged daemon greets a Client

- **WHEN** packaged `mbvd` sends its hello
- **THEN** the hello does not advertise `output-devices`

### Requirement: The Owner reports its output-device state

The Owner SHALL send its output-device state to each peer that advertised `output-devices`: once after the handshake, and again after each change. The state SHALL carry the present sinks (name, description, and Bluetooth address where one exists), the system default sink, the chosen sink and who chose it (the Output priority or the user), the paired Bluetooth devices that support media audio output (address and name), and whether PipeWire is reachable. Its wire tag is `OutputDevices`.

#### Scenario: A headset connects

- **GIVEN** a GUI Client that advertised `output-devices` is attached
- **WHEN** a Bluetooth headset connects and its sink appears
- **THEN** the Client receives an `OutputDevices` state that lists the headset's sink

### Requirement: A Client picks a device through a command

A manual device pick SHALL cross ctrl as the command with wire tag `ChooseOutputDevice`, carrying a sink name or none for the system default. The Owner SHALL ignore a sink name that names no present sink.

#### Scenario: Picking the headset

- **WHEN** the user picks the headset in the Speaker dropdown
- **THEN** the Client sends `ChooseOutputDevice` with the headset's sink name

### Requirement: The Output priority reread carries no ranking

After it saves the Output priority, a Client SHALL send the command with wire tag `ApplyOutputPriority`. The command SHALL carry no ranking: the Owner SHALL reread the saved Output priority from the configuration and apply it.

#### Scenario: The user reorders the ranking

- **WHEN** the user moves the headset above the FiiO K7 in the Output priority card
- **THEN** the Client saves the ranking and then sends `ApplyOutputPriority` with no ranking in it

### Requirement: Filesystem item transport is additively negotiated
The ctrl hello SHALL advertise an additive `filesystem-queue` capability, without a change to `CTRL_PROTOCOL_VERSION`. It is a static transport capability: every binary of this change advertises it, like `subsonic-queue`. A Player owner SHALL send Filesystem slots only to peers that advertised it, and SHALL refuse a queue operation that carries a Filesystem item from a peer that did not, with no silent drop.

#### Scenario: Capable peers exchange a Filesystem slot
- **WHEN** both the Owner and the Client advertise the capability and the queue holds a Filesystem item
- **THEN** the Client receives the Filesystem slot in queue state

#### Scenario: Older peer receives queue state
- **WHEN** a peer without the capability receives queue state that holds a Filesystem item
- **THEN** the Filesystem slot is omitted for that peer and every other slot arrives unchanged

#### Scenario: Peer without the capability submits a Filesystem item
- **WHEN** a peer that did not advertise the capability submits a queue operation that carries a Filesystem item
- **THEN** the Owner rejects the operation with a reason and the queue does not change

#### Scenario: Client sends to an owner without the capability
- **WHEN** the Client's Player owner did not advertise the capability and the user plays a Filesystem track
- **THEN** the Client does not send the item and tells the user that this Player owner cannot play Filesystem tracks

### Requirement: The Filesystem share request is Owner-only and additively negotiated
Only the per-user Owner process SHALL advertise the additive `filesystem-share` capability, and only on its Unix socket. The share request SHALL name the tracks and the local address that reaches the target. Its answer SHALL be the shared form of each track, or a rejection that names the track and the reason. A Client SHALL send it only to an Owner that advertised the capability.

#### Scenario: A Client asks its Owner to share
- **WHEN** the Client asks its local Owner to share two Filesystem tracks for a peer
- **THEN** the answer holds the shared form of both tracks with share URLs on the given address

#### Scenario: The local Owner lacks the capability
- **WHEN** the local Owner did not advertise `filesystem-share` and the user plays Filesystem tracks to a peer
- **THEN** the Client sends nothing to the peer and tells the user that the local Owner cannot share Filesystem tracks

#### Scenario: Packaged mbvd greets a Client
- **WHEN** packaged `mbvd` sends its hello
- **THEN** the hello advertises `filesystem-queue` and does not advertise `filesystem-share`

#### Scenario: A TCP peer greets the Owner
- **WHEN** the Owner process sends its hello on its TCP control listener
- **THEN** the hello does not advertise `filesystem-share`
