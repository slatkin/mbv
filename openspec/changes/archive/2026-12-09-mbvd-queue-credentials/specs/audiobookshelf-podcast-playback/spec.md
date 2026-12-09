## MODIFIED Requirements

### Requirement: Installed setup and API key are preserved after playback or progress failure
When a daemon owner's Audiobookshelf playback or progress synchronization fails for a reason other than explicit credential rejection, the owner SHALL preserve its Audiobookshelf credential and fail the request or interval visibly. For a Local daemon that credential is its installed setup and API key; for packaged `mbvd` it is the Audiobookshelf Queue credential. The owner SHALL NOT clear it on transient failure; retry is available on the next explicit play.

#### Scenario: Progress synchronization fails transiently
- **WHEN** an Audiobookshelf server is temporarily unreachable during daemon owner progress synchronization
- **THEN** the daemon owner SHALL preserve its Audiobookshelf credential
- **THEN** playback SHALL continue and the failure SHALL be indicated concisely

#### Scenario: Playback open request fails transiently
- **WHEN** a daemon owner playback open request fails because the Audiobookshelf server is unreachable
- **THEN** the daemon owner SHALL fail the submission visibly without clearing its Audiobookshelf credential
- **THEN** the next explicit play SHALL be available as a retry path

### Requirement: Only an eligible daemon Player owner binds episodes
A Local daemon SHALL bind Audiobookshelf podcast episodes only when its owner-scoped Audiobookshelf setup is installed. Packaged `mbvd` SHALL bind them only when its queue holds, or the queue edit carries, an Audiobookshelf Queue credential. Both SHALL also require negotiated Audiobookshelf transport capability with the submitting client. Ctrl owners that are not daemon-owner proxies, Library routes, and Emby Sessions SHALL remain ineligible.

#### Scenario: Eligible daemon owner with installed setup binds an episode
- **WHEN** an Audiobookshelf episode is submitted to a Local daemon that has installed Audiobookshelf setup and has negotiated Audiobookshelf transport capability
- **THEN** the episode SHALL be eligible for that owner's Bound queue and active-source lifecycle

#### Scenario: Packaged mbvd receives an episode with a credential
- **WHEN** an Audiobookshelf episode is submitted to packaged `mbvd` with an Audiobookshelf Queue credential by a client that negotiated Audiobookshelf transport capability
- **THEN** the episode SHALL be eligible for that owner's Bound queue and active-source lifecycle

#### Scenario: Daemon owner without installed setup receives a submission
- **WHEN** an Audiobookshelf episode targets a Local daemon that has no installed Audiobookshelf setup, packaged `mbvd` that has no Audiobookshelf Queue credential for it, or an owner that has not negotiated Audiobookshelf transport capability
- **THEN** submission SHALL fail visibly without Bound queue mutation

#### Scenario: Unsupported owner receives a submission
- **WHEN** an Audiobookshelf episode targets a remote-only ctrl owner, Library route, or Emby Session
- **THEN** submission SHALL fail visibly without Bound queue mutation or local fall-through

#### Scenario: Credential is rejected during playback
- **WHEN** Audiobookshelf explicitly rejects the current credential
- **THEN** the active session SHALL be finalized or abandoned within bounds and the runtime context SHALL clear
- **THEN** repairable persisted owner snapshots SHALL remain while Audiobookshelf items become ineligible for Bound queues
- **THEN** a Local daemon's installed Audiobookshelf setup and API key SHALL be preserved; retry is available on the next explicit play

### Requirement: Podcast playback adds no credential transport and no Socket.IO remote control
Audiobookshelf podcast playback SHALL NOT transfer Service credentials between processes, except the Audiobookshelf Queue credential that a Client sends to packaged `mbvd` with a queue edit, and SHALL NOT make Audiobookshelf items playable by a remote-only ctrl owner; audiobook media is governed by the `audiobookshelf-book-playback` capability. The Audiobookshelf Socket.IO connection added by the `audiobookshelf-progress-refresh` capability SHALL NOT carry remote-control commands and SHALL NOT alter the Player owner's own playback-session lifecycle, which remains driven exclusively by REST. Daemon owners that have negotiated transport capability MAY carry Audiobookshelf queue items and acknowledged progress over the capability-gated ctrl seam established by the transport child (#525).

#### Scenario: User plays podcasts on the local daemon
- **WHEN** the user plays, seeks, pauses, completes, or stops downloaded Audiobookshelf episodes on the local daemon
- **THEN** all Audiobookshelf credentials and playback-session lifecycle SHALL remain in the local daemon
- **THEN** the active session's progress SHALL be driven only by REST synchronization, never by a Socket.IO event

#### Scenario: Daemon owner carries Audiobookshelf transport over ctrl
- **WHEN** a daemon owner with an Audiobookshelf credential and a capable attached client plays an Audiobookshelf episode
- **THEN** Audiobookshelf playback-session lifecycle SHALL remain in the daemon owner
- **THEN** queue items and acknowledged progress MAY flow over the capability-gated ctrl seam to capable clients
- **THEN** no Audiobookshelf Socket.IO connection SHALL be opened by the daemon owner

#### Scenario: Client plays podcasts on packaged mbvd
- **WHEN** the user plays Audiobookshelf episodes on packaged `mbvd`
- **THEN** the Client SHALL send its Audiobookshelf API key only as a Queue credential with the queue edit
- **THEN** packaged `mbvd` SHALL never send that key to any peer

## REMOVED Requirements

### Requirement: Setup replacement and disconnect purge daemon Audiobookshelf state

**Reason**: Packaged `mbvd` has no `mbvd --connect abs` or `mbvd --disconnect abs`. A queue replacement drops the earlier Audiobookshelf Queue credential with the earlier queue (`packaged-queue-credentials`).

**Migration**: None. Replacing the queue on packaged `mbvd` installs the new Audiobookshelf credential and drops the old one.
