# audiobookshelf-podcast-playback Specification

## Purpose

Defines secure bare-mode playback activation, owner eligibility, listening-progress synchronization, ordered playback-session finalization, and local progress reconciliation for downloaded Audiobookshelf podcast episodes.

## Related

- [ADR 0014: Multi-Connection Ctrl Model](../../../docs/adr/0014-multi-connection-model.md)
- [ADR 0015: Local daemon for stay-alive](../../../docs/adr/0015-local-daemon-for-stay-alive.md)
- [ADR 0017: Composed and Bound Queue Stages](../../../docs/adr/0017-composed-and-bound-queue-stages.md)
- [ADR 0019: Player Owners Resolve Service-Backed Playback](../../../docs/adr/0019-player-owners-resolve-service-playback.md)
- [ADR 0048: Packaged mbvd Takes Service Credentials From Its Queue](../../../docs/adr/0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
- [Audiobookshelf playback session](../../../CONTEXT.md#audiobookshelf-playback-session)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Queue slot](../../../CONTEXT.md#queue-slot)
- [Bound](../../../CONTEXT.md#bound)
- [QueueItem](../../../CONTEXT.md#queueitem)
- [Setup generation](../../../CONTEXT.md#setup-generation)
- [Attach](../../../CONTEXT.md#attach)
- [Client](../../../CONTEXT.md#client)
- [Bare mode](../../../CONTEXT.md#bare-mode)
- [Library route](../../../CONTEXT.md#library-route)
- [Session](../../../CONTEXT.md#session)
- [Owner admission / Service eligibility](../../../CONTEXT.md#owner-admission--service-eligibility)
- [Stay-alive](../../../CONTEXT.md#stay-alive)
- [mbvd](../../../CONTEXT.md#mbvd)
- [Queue credential](../../../CONTEXT.md#queue-credential)
- [audiobookshelf-service-setup](../audiobookshelf-service-setup/spec.md)
- [audiobookshelf-podcast-source-resolution](../audiobookshelf-podcast-source-resolution/spec.md)
- [audiobookshelf-progress-refresh](../audiobookshelf-progress-refresh/spec.md)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [packaged-queue-credentials](../packaged-queue-credentials/spec.md)
- [unified-playback-queue](../unified-playback-queue/spec.md)
- [playback-run-lifecycle](../playback-run-lifecycle/spec.md)
- [6 mpv's one-shot resume start](../../../docs/invariants/06-queue-progress-application-sites.md)
- [33 A row's resume state matches what Play does](../../../docs/invariants/33-row-resume-state-matches-play.md)

## Requirements

### Requirement: Progress synchronization reports position and actual listening time
While an Audiobookshelf episode is active, the Player owner SHALL periodically synchronize current position, duration, and monotonic wall-clock listening time accumulated while mpv was actually playing. Paused time and seek distance SHALL NOT increase listening time, and an ambiguously dispatched interval SHALL NOT be counted again.

#### Scenario: Episode plays continuously
- **WHEN** playback remains active through a progress interval
- **THEN** mbv SHALL synchronize current position and elapsed playing time since the prior dispatch

#### Scenario: Episode pauses or seeks
- **WHEN** playback pauses or seeks
- **THEN** mbv SHALL synchronize the resulting position without counting paused time or seek distance

#### Scenario: Playback speed changes
- **WHEN** playback speed differs from 1.0
- **THEN** listening time SHALL continue to represent elapsed playing wall-clock time rather than media-position advancement

#### Scenario: Synchronization outcome is ambiguous
- **WHEN** a dispatched synchronization times out or loses its response
- **THEN** mbv SHALL NOT add that dispatched listening interval to a later request
- **THEN** playback SHALL continue with a concise redacted failure indication

### Requirement: Every opened playback session is finalized
One idempotent bounded lifecycle path SHALL synchronize final position/listening time and close every opened Audiobookshelf playback session before discarding it. Normal transitions SHALL complete or exhaust that bound before opening the next Audiobookshelf session; teardown SHALL never block indefinitely.

#### Scenario: Episode completes naturally
- **WHEN** an Audiobookshelf episode reaches natural completion
- **THEN** mbv SHALL finalize its session before advancing or stopping

#### Scenario: Active item leaves playback
- **WHEN** the user stops, skips, selects another slot, replaces the queue, or removes the active slot
- **THEN** mbv SHALL finalize the prior session before discarding its lifecycle

#### Scenario: Service or Player tears down
- **WHEN** Audiobookshelf is replaced or removed, the credential is rejected, the run shuts down, or the process exits
- **THEN** mbv SHALL finalize or abandon the active lifecycle within the existing teardown budget
- **THEN** teardown SHALL complete even if the server is unavailable

### Requirement: Owned playback refreshes local episode progress
Acknowledged mbv-owned Audiobookshelf progress SHALL update matching canonical queue slots and browse state by provider-qualified identity only while the captured setup generation remains current. This reconciliation SHALL NOT require polling or Socket.IO.

#### Scenario: Periodic synchronization succeeds
- **WHEN** Audiobookshelf accepts progress for the active episode
- **THEN** matching local queue and browse progress SHALL reflect the acknowledged values

#### Scenario: Episode completion succeeds
- **WHEN** final progress is accepted at natural completion
- **THEN** matching local state SHALL present the episode as finished

#### Scenario: Old generation reports late progress
- **WHEN** a progress completion belongs to a replaced or removed setup generation
- **THEN** mbv SHALL ignore it without updating current queue or browse state

### Requirement: Daemon owner updates its canonical queue by provider-qualified identity at the post-sync acknowledgement point
After Audiobookshelf accepts a synchronization request, the daemon owner SHALL update the matching slot in its canonical Bound queue by provider-qualified identity (`library_item_id`, `episode_id`) with the acknowledged position and completion state. The daemon owner SHALL then broadcast acknowledged provider-qualified progress to all capable attached clients, reusing the capability-gated broadcast seam.

#### Scenario: Periodic synchronization accepted by server
- **WHEN** Audiobookshelf accepts a periodic progress synchronization from the daemon owner
- **THEN** the daemon owner SHALL update the matching Bound queue slot with the acknowledged position
- **THEN** the daemon owner SHALL broadcast the acknowledged progress to capable attached clients

#### Scenario: Final synchronization accepted at completion
- **WHEN** Audiobookshelf accepts the final progress report at natural episode completion
- **THEN** the daemon owner SHALL mark the Bound queue slot as complete and broadcast to capable attached clients

#### Scenario: Synchronization fails or times out on the daemon
- **WHEN** a dispatched synchronization from the daemon owner times out or loses its response
- **THEN** the daemon owner SHALL NOT add that dispatched interval to a later request
- **THEN** playback SHALL continue and progress retry follows the same rules as bare mode

### Requirement: Daemon Audiobookshelf playback and progress continue after every client exits
Daemon owner Audiobookshelf playback and progress synchronization SHALL continue without interruption after every attached client exits. Playback, periodic synchronization, and session finalization SHALL proceed from the daemon owner independently of client presence.

#### Scenario: Last client exits while daemon plays an Audiobookshelf episode
- **WHEN** the last attached client exits while the daemon owner has an Audiobookshelf episode active
- **THEN** playback and periodic synchronization SHALL continue uninterrupted in the daemon
- **THEN** no new finalization or queue mutation SHALL be triggered by client exit alone

#### Scenario: Daemon owner finalizes Audiobookshelf session without clients
- **WHEN** an Audiobookshelf episode reaches natural completion while no clients are attached
- **THEN** the daemon owner SHALL finalize the session within bounds and advance or stop the canonical Bound queue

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

### Requirement: Attached clients reconcile daemon-owned acknowledged progress
An attached client that negotiated the Audiobookshelf progress capability SHALL apply a daemon owner's acknowledged progress event to its browse state matched by provider-qualified identity (`libraryItemId` and `episodeId`), reflecting acknowledged position and completion, only while the client's captured setup generation matches the event's generation. The client's displayed queue SHALL reflect acknowledged progress only through the owner's queue snapshot: after applying acknowledged progress to its own queue slots, the daemon owner SHALL publish its resulting queue state, and the client SHALL NOT write progress into queue slots itself. Reconciliation SHALL NOT require polling or Socket.IO.

#### Scenario: Client receives acknowledged progress for a queued episode
- **WHEN** a capable client receives a daemon progress event whose generation matches and whose identity matches one or more of the owner's queue slots
- **THEN** every matching slot SHALL reflect the acknowledged position and completion state through the owner's published queue state

#### Scenario: Client receives progress for an episode it does not hold
- **WHEN** a daemon progress event identifies an episode absent from the owner's queue
- **THEN** the client SHALL apply no queue change and SHALL retain its existing queue state

#### Scenario: Progress belongs to a superseded generation
- **WHEN** a received progress event's setup generation is older than the client's current Audiobookshelf setup generation
- **THEN** the client SHALL ignore it without mutating queue or browse state

### Requirement: Daemon-owned Audiobookshelf playback continues across client exits
A Local daemon owning active Audiobookshelf playback SHALL continue playback, periodic progress synchronization, and bounded session finalization after every attached client exits, and SHALL resume emitting acknowledged progress to a later capable client without restarting the session. No client exit SHALL cause the owner to finalize or abandon otherwise-healthy Audiobookshelf playback.

#### Scenario: Sole client exits during active playback
- **WHEN** the last attached client of a stay-alive Local daemon exits while an Audiobookshelf episode is playing
- **THEN** the daemon SHALL continue playback, synchronization, and finalization with no attached client

#### Scenario: A later client attaches to the running owner
- **WHEN** a capable client attaches to a daemon that is already playing an Audiobookshelf episode
- **THEN** the client SHALL observe the live active episode, status, and last-acknowledged progress without the owner restarting the session

#### Scenario: Explicit daemon shutdown during Audiobookshelf playback
- **WHEN** the daemon is explicitly shut down while an Audiobookshelf episode is active
- **THEN** the owner SHALL finalize or abandon the active session within the existing teardown budget before exit

### Requirement: Daemon-owned Audiobookshelf playback is verified across the podcast lifecycle
Daemon-owned Audiobookshelf podcast playback SHALL be validated across direct and HLS resolution, resume, pause, seek, natural completion, no-client operation, client reattachment, and explicit daemon shutdown, preserving one canonical queue and coherent client reconciliation throughout.

#### Scenario: Resume, pause, seek, and completion under daemon ownership
- **WHEN** a daemon owner plays an Audiobookshelf episode through resume, pause, seek, and natural completion for both direct and HLS resolution
- **THEN** acknowledged progress SHALL advance monotonically in listening time and reconcile on every capable attached client

#### Scenario: Reattachment after no-client operation
- **WHEN** the daemon runs Audiobookshelf playback with no client attached and a capable client later reattaches
- **THEN** the client SHALL adopt the live queue and acknowledged position without overwriting daemon authority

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

### Requirement: Podcast activation uses ordinary play and enqueue on the local daemon
The selected downloaded Audiobookshelf episode SHALL support ordinary play and enqueue actions. Play SHALL select or create the corresponding queue slot and start it when the submission destination is eligible; enqueue SHALL add it without starting playback.

#### Scenario: User plays a selected episode
- **WHEN** the user invokes ordinary play on a downloaded episode toward the eligible local daemon
- **THEN** mbv SHALL place or select the episode in the local Bound queue and start that slot

#### Scenario: User enqueues a selected episode
- **WHEN** the user invokes ordinary enqueue on a downloaded episode
- **THEN** mbv SHALL add it through the canonical queue operation without opening a playback session or starting it

#### Scenario: Selected row is not an available episode
- **WHEN** play or enqueue targets a show, loading state, empty state, or unavailable episode
- **THEN** mbv SHALL NOT create a QueueItem or playback session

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
