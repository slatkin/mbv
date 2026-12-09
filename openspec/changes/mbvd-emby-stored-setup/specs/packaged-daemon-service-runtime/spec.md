## MODIFIED Requirements

### Requirement: Packaged daemon starts without a Remote Service
Packaged `mbvd` SHALL start with zero Remote Services when it has no stored Emby setup, and SHALL make its Player owner, Bound queue, ctrl listeners, and Feed playback available without authenticating Emby, Audiobookshelf, or Subsonic. At startup it SHALL read its own Emby setup and Emby secret and SHALL read no Audiobookshelf or Subsonic setup or secret; every Audiobookshelf and Subsonic credential it uses arrives later as a Queue credential.

#### Scenario: No Remote Service is configured
- **WHEN** packaged `mbvd` starts with no stored Emby setup
- **THEN** it SHALL enter its ordinary running state with no Service runtime
- **THEN** ctrl clients SHALL be able to inspect and control its representable queue
- **THEN** Feed playback SHALL remain available

#### Scenario: Stored Emby setup is present at startup
- **WHEN** packaged `mbvd` starts with a stored Emby setup and secret and no Client attached
- **THEN** it SHALL start its Emby runtime and register as an Emby device

#### Scenario: Configured Emby is unreachable
- **WHEN** packaged `mbvd` starts with a stored Emby setup whose server is unavailable
- **THEN** its core Player-owner, ctrl, and Feed behavior SHALL remain available
- **THEN** the stored Emby setup and secret SHALL remain intact

#### Scenario: Earlier Audiobookshelf or Subsonic setup is on disk
- **WHEN** packaged `mbvd` starts on a host where an earlier version stored Audiobookshelf or Subsonic setup and secrets
- **THEN** it SHALL start with no Audiobookshelf or Subsonic runtime and SHALL NOT read that setup or those secrets

### Requirement: Emby behavior is owned by an optional runtime
Packaged `mbvd` SHALL start Emby API lookup, Emby item source preparation and reporting, Emby WebSocket handling, Emby remote commands, and Emby capability registration only while it has usable stored Emby setup. The Emby runtime SHALL NOT depend on the content of its queue. Absence or loss of that runtime SHALL NOT disable unrelated Services or core daemon control.

#### Scenario: Emby setup is usable
- **WHEN** packaged `mbvd` loads a valid stored Emby setup and secret
- **THEN** Emby-owned lookup, playback lifecycle, WebSocket, remote-command, and capability behavior SHALL become available

#### Scenario: Emby is not configured
- **WHEN** packaged `mbvd` has no stored Emby setup
- **THEN** it SHALL NOT run Emby WebSocket activity or advertise Emby-owned remote behavior
- **THEN** an Emby QueueItem SHALL be rejected with a reason that names Emby and SHALL NOT enter its Bound queue

#### Scenario: Queue holds no Emby item
- **WHEN** packaged `mbvd` has a usable stored Emby setup and its queue is empty or holds no Emby item
- **THEN** its Emby runtime SHALL keep running and it SHALL stay an Emby device

#### Scenario: Emby runtime fails after startup
- **WHEN** a runtime Emby request fails because the server is unavailable
- **THEN** the failed Emby operation SHALL be reported without stopping unrelated playback or ctrl
- **THEN** the owner SHALL retain its stored Emby setup for a later explicit operation or runtime retry

### Requirement: Service credentials stay inside their runtime
Packaged `mbvd` SHALL use its stored Emby secret only for Emby, and a Queue credential only for the API and playback behavior of its own Service kind. It SHALL NOT use a Service credential to authorize ctrl clients, and SHALL NOT expose a Service credential in queue state, ctrl messages it sends, persisted state, or logs.

#### Scenario: Client attaches to packaged ctrl
- **WHEN** an `mbv` client attaches over an allowed packaged-daemon ctrl transport
- **THEN** neither peer SHALL send a Service credential as part of ctrl admission

#### Scenario: Queue credential arrives with a queue edit
- **WHEN** a Client sends a queue edit that carries a Queue credential
- **THEN** packaged `mbvd` SHALL use it only for its Service kind and SHALL NOT echo it to any peer

## ADDED Requirements

### Requirement: Durable setup revisions and runtime generations have separate roles
Every committed packaged-owner Emby setup SHALL contain a persisted unsigned 64-bit `revision`, initially `1` and incremented exactly once for every successful initial setup, same-server repair, or different-server replacement. The persisted revision SHALL identify the commit to another process. It SHALL be distinct from the in-memory setup generation, which SHALL advance for each runtime install or replacement so stale asynchronous Emby work cannot affect the current runtime.

#### Scenario: Same-server repair commits
- **WHEN** `mbvd --connect emby` validates a candidate for the installed server
- **THEN** it SHALL persist the next Emby setup revision with the replacement credential
- **THEN** it SHALL preserve Emby-owned state

#### Scenario: Runtime install replaces an earlier runtime
- **WHEN** a packaged daemon installs a newer persisted Emby setup revision
- **THEN** it SHALL create a newer in-memory setup generation
- **THEN** completions from an earlier generation SHALL NOT modify the new runtime

### Requirement: Packaged daemon rereads a rotated Emby token
When a packaged-daemon Emby request fails and its stored Emby secret has changed since the runtime loaded it, packaged `mbvd` SHALL load the stored secret and use it for later Emby requests.

#### Scenario: Administrator repairs Emby while a run fails
- **WHEN** an Emby playback run on packaged `mbvd` fails after `mbvd --connect emby` stored a new token for the same server
- **THEN** later Emby requests SHALL use the new token
