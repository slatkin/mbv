## MODIFIED Requirements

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

## REMOVED Requirements

### Requirement: Durable setup revisions and runtime generations have separate roles

**Reason**: Packaged `mbvd` stores no Service setup, so it has no durable setup revision. The runtime generation rule moves to `packaged-queue-credentials` (*Service runtimes follow Queue credentials*).

**Migration**: None. Each Queue credential install or replacement starts a new runtime generation.

### Requirement: Packaged daemon applies Audiobookshelf setup reconciliation

**Reason**: Packaged `mbvd` has no stored Audiobookshelf setup to reread; it takes the Audiobookshelf credential from its queue.

**Migration**: Packaged `mbvd` rejects `ApplyServiceSetup` for every kind (`ctrl-protocol`). Play Audiobookshelf items from the GUI; the GUI sends the API key with the queue.
