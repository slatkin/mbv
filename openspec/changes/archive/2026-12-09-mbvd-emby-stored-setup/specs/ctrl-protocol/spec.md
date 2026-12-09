## MODIFIED Requirements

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

### Requirement: Packaged owner-service reconciliation is local-only
The v9 ctrl protocol SHALL carry `CtrlCmd::ApplyServiceSetup { kind, revision }` and the matching `CtrlEvent::ServiceSetupApplied { kind, revision }` or `CtrlEvent::ServiceSetupRejected { kind, revision, reason }` for `ServiceKind::Emby`, `ServiceKind::Audiobookshelf`, and `ServiceKind::Subsonic`. It SHALL carry no setup values, identity hash, or Service credential. `reason` SHALL be one of `UnsupportedService`, `RevisionMismatch`, `StorageUnavailable`, or `TransitionRejected`. Packaged `mbvd` SHALL accept `ApplyServiceSetup` only for Emby and only over its local Unix ctrl socket. It has no stored Audiobookshelf or Subsonic setup and SHALL reject `ApplyServiceSetup` for those kinds on every transport.

#### Scenario: Packaged Unix ctrl applies a persisted setup
- **WHEN** a packaged-daemon local Unix client sends `ApplyServiceSetup` for a committed Emby setup revision
- **THEN** the daemon SHALL return an applied or explicitly rejected response for that request

#### Scenario: Packaged Unix ctrl sends a non-Emby kind
- **WHEN** a packaged-daemon local Unix client sends `ApplyServiceSetup` for Audiobookshelf or Subsonic
- **THEN** the daemon SHALL return `ServiceSetupRejected` with `UnsupportedService` without changing Service runtime state

#### Scenario: TCP client sends owner administration to a packaged daemon
- **WHEN** a TCP client sends `ApplyServiceSetup` to a packaged daemon
- **THEN** the daemon SHALL reject the request without changing Service runtime state

#### Scenario: Cross-owner client sends owner administration
- **WHEN** a client attached to one owner sends `ApplyServiceSetup` to a different owner process it is not the local client of
- **THEN** the receiving owner SHALL reject the request without rereading Service storage or changing runtime state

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
