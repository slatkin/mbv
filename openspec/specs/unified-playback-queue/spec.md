# unified-playback-queue Specification

## Purpose
Define one queue and playback-submission model shared by every QueueItem across composed editing, Player ownership, local and ctrl control, persistence, and mpv playback.

## Related

- [ADR 0017: Composed and Bound Queue Stages](../../../docs/adr/0017-composed-and-bound-queue-stages.md)
- [ADR 0019: Player Owners Resolve Service-Backed Playback](../../../docs/adr/0019-player-owners-resolve-service-playback.md)
- [ADR 0029: The Stay-alive Process Owns and Persists Its Queue](../../../docs/adr/0029-stay-alive-process-owns-and-persists-its-queue.md)
- [ADR 0032: mpv Runs in a Child Process](../../../docs/adr/0032-mpv-runs-in-a-child-process.md)
- [ADR 0034: Each Player Owner Keeps Its Own Queue](../../../docs/adr/0034-each-player-owner-keeps-its-own-queue.md)
- [ADR 0048: Packaged mbvd Takes Service Credentials From Its Queue](../../../docs/adr/0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
- [ADR 0049: Packaged mbvd Keeps Its Own Emby Setup](../../../docs/adr/0049-packaged-mbvd-keeps-its-own-emby-setup.md)
- [QueueItem](../../../CONTEXT.md#queueitem)
- [Queue slot](../../../CONTEXT.md#queue-slot)
- [Content identity](../../../CONTEXT.md#content-identity)
- [Queue source](../../../CONTEXT.md#queue-source)
- [Service credential](../../../CONTEXT.md#service-credential)
- [Queue credential](../../../CONTEXT.md#queue-credential)
- [QueueLineage](../../../CONTEXT.md#queuelineage)
- [Unplayable item](../../../CONTEXT.md#unplayable-item)
- [Owner admission / Service eligibility](../../../CONTEXT.md#owner-admission--service-eligibility)
- [Composed](../../../CONTEXT.md#composed)
- [Bound](../../../CONTEXT.md#bound)
- [Owner-held queue and source](../../../CONTEXT.md#owner-held-queue-and-source)
- [Playback run](../../../CONTEXT.md#playback-run)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Stay-alive process](../../../CONTEXT.md#stay-alive-process)
- [mbvd](../../../CONTEXT.md#mbvd)
- [Consume](../../../CONTEXT.md#consume)
- [Relative step](../../../CONTEXT.md#relative-step)
- [Playback resume](../../../CONTEXT.md#playback-resume)
- [Resume source](../../../CONTEXT.md#resume-source)
- [Named queue](../../../CONTEXT.md#named-queue)
- [Current queue](../../../CONTEXT.md#current-queue)
- [Slot-run move](../../../CONTEXT.md#slot-run-move)
- [Direct remote control](../../../CONTEXT.md#direct-remote-control)
- [Playback output](../../../CONTEXT.md#playback-output)
- [Session output](../../../CONTEXT.md#session-output)
- [Cast receiver](../../../CONTEXT.md#cast-receiver)
- [Client](../../../CONTEXT.md#client)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [playback-resume](../playback-resume/spec.md)
- [playback-run-lifecycle](../playback-run-lifecycle/spec.md)
- [named-queues](../named-queues/spec.md)
- [non-audio-fall-through](../non-audio-fall-through/spec.md)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [packaged-queue-credentials](../packaged-queue-credentials/spec.md)
- [packaged-daemon-service-runtime](../packaged-daemon-service-runtime/spec.md)
- [local-daemon-thin-client](../local-daemon-thin-client/spec.md)
- [01 Slot identity is stable; position is not](../../../docs/invariants/01-slot-identity-active-revision.md)
- [06 mpv's one-shot resume start](../../../docs/invariants/06-queue-progress-application-sites.md)
- [10 Deferred queue mutations execute through their owning transitions](../../../docs/invariants/10-deferred-queue-mutation-slot-ownership.md)
- [13 Owner lineage and run identity reject stale queue updates](../../../docs/invariants/13-owner-lineage-and-run-identity.md)
- [25 The observed active slot is the slot the output plays](../../../docs/invariants/25-observed-active-slot-follows-the-output.md)
- [28 A guarded playback intent always settles](../../../docs/invariants/28-a-playback-intent-always-settles.md)
- [33 A row's resume state matches what Play does](../../../docs/invariants/33-row-resume-state-matches-play.md)
- [34 The playing row resolves by slot identity](../../../docs/invariants/34-playing-row-resolves-by-slot-identity.md)
- [35 A playlist drift observation resubmits the canonical queue](../../../docs/invariants/35-mpv-playlist-drift-resubmits-the-canonical-queue.md)

## Requirements

### Requirement: Each queue has one canonical ordered representation

Every Composed or Bound queue SHALL be represented by one ordered collection of queue slots containing `QueueItem` values. A Player owner SHALL hold the only authoritative collection for its Bound queue. A Client MAY hold a replaceable snapshot of a Bound queue, and a Playback run MAY hold an mpv execution projection, but neither SHALL independently decide canonical order, active slot, revision, or queue mutation outcome. A component SHALL NOT maintain parallel item-kind collections whose synchronization is required to determine queue contents, order, length, or current slot. An mpv projection MAY contain the full playable sequence or only the active materialized file as required by source lifecycle, but that projection SHALL NOT become queue authority. A Cast receiver output SHALL hold only the active slot's item. An Emby Session output SHALL hold only the active slot's item and the next playable slot's item, and a list that the owner hands over at exit. Neither SHALL become queue authority. A populate-only queue replacement MAY update a Client's Composed queue without submitting it to an owner only when that Client does not present the queue as the Stay-alive process's queue. A Client presenting the Stay-alive queue SHALL display only owner-accepted contents, including the queue source; no owner operation installs a queue without starting playback, so staged content reaches that owner only when explicit play submits a replacement. Until explicit play submits a Composed replacement to another playback target, the Client SHALL NOT present an unconfirmed slot from that replacement as the playing slot.

#### Scenario: Mixed queue order

- **WHEN** a queue contains interleaved Emby items, Feed entries, and Audiobookshelf podcast episodes
- **THEN** every queue operation and view SHALL observe the Player owner's canonical slot order
- **AND** no item kind SHALL be constrained to a prefix or tail

#### Scenario: Bound queue is viewed by a Client

- **WHEN** a Client displays or mutates a Bound queue
- **THEN** it SHALL use the Player owner's latest queue snapshot
- **AND** its local representation SHALL NOT become an independent queue authority

#### Scenario: Queue coordinates

- **WHEN** a queue reports its length or current position
- **THEN** both values SHALL use the canonical slot sequence regardless of how many files mpv has materialized

#### Scenario: Owner-driven active-file projection

- **WHEN** a Playback run uses owner-driven projection
- **THEN** mpv SHALL contain exactly the active materialized file while the canonical queue retains every slot
- **AND** mpv playlist position/count observations SHALL NOT resize, reorder, or reposition the canonical queue

#### Scenario: Eager mpv projection

- **WHEN** a Playback run materializes multiple canonical slots in mpv
- **THEN** the materialized entries SHALL remain an execution projection of owner-assigned slots
- **AND** mpv playlist mutation or position SHALL NOT independently redefine the Bound queue

#### Scenario: Cast receiver projection

- **WHEN** a Cast receiver is the owner's active playback output
- **THEN** the receiver SHALL hold only the active slot's item while the canonical queue retains every slot
- **AND** receiver status SHALL NOT resize, reorder, or reposition the canonical queue

#### Scenario: Emby Session projection

- **WHEN** an Emby Session is the owner's active playback output
- **THEN** the Session SHALL be given only the active slot's item and the next playable slot's item while the canonical queue retains every slot
- **AND** Session observations SHALL NOT resize, reorder, or reposition the canonical queue

#### Scenario: Populate-only load on Stay-alive

- **WHEN** a Client holds replacement content without starting playback while presenting the Stay-alive process's queue
- **THEN** the Client SHALL submit nothing to that owner before explicit play
- **AND** its displayed queue and source SHALL follow the owner's accepted contents, not the staged content

### Requirement: Queue occurrences have stable slot identity

Each occurrence of a `QueueItem` SHALL have stable runtime slot identity independent of its provider-qualified content identity or source URL. Operations on an existing queue occurrence SHALL target its slot identity. A slot identity assigned by a Player owner SHALL be used by the Client snapshot and Playback-run projection for that occurrence. An ordinal index MAY be used only as a presentation or mpv-adapter coordinate within the component that resolved it, and SHALL NOT address a queue occurrence across a component boundary or after the queue may have mutated. A Client-side queue replacement SHALL preserve monotonic slot allocation within its `PlaybackQueue`; replacement SHALL NOT re-mint an identity already issued by that tab, even when the old Playback run still contains that numeric slot. While a local owner is active, a Client SHALL compare its queue generation with `PlayerStatus.sequence_generation` before issuing a slot-addressed jump. On mismatch, explicit play SHALL submit the canonical queue at the selected cursor rather than issue `JumpTo`.

#### Scenario: Duplicate content occurrences

- **WHEN** the same `QueueItem` is appended twice
- **THEN** the queue SHALL contain two independently addressable slots

#### Scenario: Play an existing slot

- **WHEN** the user plays an item already present in the queue
- **THEN** playback SHALL select that slot
- **AND** SHALL NOT append another occurrence as a side effect

#### Scenario: Playback run reports an occurrence

- **WHEN** a Playback run reports which occurrence became active, completed, or stopped
- **THEN** it SHALL name the slot identity assigned by the Player owner
- **AND** the owner SHALL resolve that report without inferring the occurrence from an ordinal position

#### Scenario: Occurrence moves while a report is pending

- **WHEN** a queue occurrence changes ordinal position while a command or report naming it is in flight
- **THEN** the occurrence SHALL still resolve to the same slot
- **AND** no other occurrence SHALL be activated, completed, consumed, or removed in its place

### Requirement: Queue operations are item-kind agnostic

Append, replace, remove, move, clear, consume, and play-existing-slot operations SHALL accept every `QueueItem` kind and apply the same canonical ordering and mutation semantics. In owner-driven projection, inactive mutations SHALL update the canonical queue without requiring an inactive mpv playlist entry.

#### Scenario: Append an inactive item

- **WHEN** an item is appended after the active slot during owner-driven projection
- **THEN** it SHALL appear in canonical order without being prepared or inserted into mpv

#### Scenario: Append an Audiobookshelf episode

- **WHEN** an Audiobookshelf episode is appended to a Composed queue containing other item kinds
- **THEN** it SHALL be inserted using the same append operation as every other QueueItem
- **AND** subsequent ordinary mutations SHALL remain available

#### Scenario: Reorder a mixed queue

- **WHEN** a user moves an inactive item across another item during owner-driven projection
- **THEN** canonical queue state, UI, and persistence SHALL reflect the new order
- **AND** mpv SHALL continue representing only the active slot

#### Scenario: Active slot is selected or removed

- **WHEN** an explicit selection, removal, consume, skip, or natural completion changes the active canonical slot
- **THEN** the prior materialized file SHALL be finalized as required and replaced by the newly active slot

#### Scenario: Consume one duplicate

- **WHEN** one of two slots containing the same content is consumed
- **THEN** only the consumed slot SHALL be removed

### Requirement: Completion and consumption address the canonical slot

Natural completion and explicit consumption SHALL identify the affected canonical Queue slot and apply the queue's existing consume policy without branching by item kind. Content identity SHALL NOT be used to remove other occurrences. Consume SHALL be applied by the Player owner that holds the Bound queue, so the same completion produces the same queue outcome for Bare, Local daemon, and packaged `mbvd` ownership and whether or not a Client is attached.

#### Scenario: Feed slot completes naturally

- **WHEN** playback naturally completes a Feed entry whose slot is eligible for consumption
- **THEN** the Player owner SHALL consume that slot through the same slot-based queue operation used for an Emby item
- **AND** SHALL preserve any other slot containing the same Feed entry

#### Scenario: Slot is retained by policy

- **WHEN** playback completes a slot that the active consume policy retains
- **THEN** the slot SHALL remain in the canonical queue regardless of item kind

#### Scenario: Out-of-process owner consumes a completed slot

- **WHEN** a daemon Player owner completes a slot its consume policy removes
- **THEN** that owner's canonical queue SHALL no longer contain the slot
- **AND** attached Clients SHALL observe the shortened queue through the next owner snapshot

#### Scenario: Completion arrives with no Client attached

- **WHEN** a slot completes on a Player owner while no Client is attached
- **THEN** the consume policy SHALL be applied to the canonical queue
- **AND** a Client attaching afterwards SHALL observe the shortened queue

### Requirement: Playback submission uses one lifecycle-capable boundary

Every Player owner SHALL receive item-generic queue submissions through the same semantic boundary. The boundary SHALL start a cold Player, reuse or replace an active Player as required, enforce the destination owner's item and Service capabilities before binding, and report submission failure through the existing user-visible error path.

#### Scenario: Cold local owner

- **WHEN** a valid QueueItem is submitted to a capable in-process Player owner with no running playback process
- **THEN** the owner SHALL start playback for that item without requiring a pre-existing command channel

#### Scenario: Compatible directly controlled owner

- **WHEN** a valid QueueItem is submitted through a ctrl connection whose owner advertises every capability required by that item
- **THEN** the remote owner SHALL apply the same queue and lifecycle semantics as a local owner

#### Scenario: Submission cannot reach a capable owner

- **WHEN** the selected owner lacks an item-kind or Service capability required by the submission, or its command channel is unavailable
- **THEN** the submission SHALL fail visibly
- **AND** no component SHALL report the item as accepted into that owner's Bound queue

### Requirement: A Player owner binds only playable items

Owner admission SHALL evaluate every `QueueItem` through canonical media-kind and required-Service classification. An owner SHALL never bind an item whose media kind or required Remote Service capability it cannot play. A Local daemon SHALL admit Audiobookshelf `QueueItem` variants only when its owner-scoped Audiobookshelf setup is installed and it has negotiated Audiobookshelf transport capability with the submitting client. Packaged `mbvd` SHALL hold the Emby capability only while it has usable stored Emby setup. It SHALL hold the Audiobookshelf or Subsonic capability only while its queue holds, or the queue edit carries, a Queue credential for that Service kind. It SHALL reject a queue edit that adds an item of a Service kind it holds no capability for. Existing Composed-to-Bound stripping and explicit-submission behavior SHALL apply at binding without constraining Composed queue editing.

#### Scenario: Audio Feed entry submitted to an audio-only owner

- **WHEN** a Feed entry classified as Audio is submitted to an audio-only owner
- **THEN** it SHALL be eligible for that owner's Bound queue under the same rules as an audio Emby item

#### Scenario: Video Feed entry submitted to an audio-only owner

- **WHEN** a Feed entry classified as Video is explicitly submitted while directly controlling an audio-only owner
- **THEN** it SHALL follow the same local fall-through behavior as a video Emby item
- **AND** SHALL NOT enter the audio-only owner's queue

#### Scenario: Feed MIME is absent

- **WHEN** a Feed entry has no usable enclosure MIME type
- **THEN** its queued snapshot SHALL retain the subscription's `FeedKind` as its canonical media kind

#### Scenario: Owner lacks an item's Remote Service capability

- **WHEN** a queue containing an item from a Remote Service binds to a Local daemon without that Service capability
- **THEN** that item SHALL be unplayable and SHALL NOT enter the owner's Bound queue
- **AND** other playable items SHALL remain eligible

#### Scenario: Packaged mbvd receives a Service item without a credential

- **WHEN** a queue edit adds a Subsonic item to packaged `mbvd`, and neither its queue nor the edit holds a Subsonic Queue credential
- **THEN** packaged `mbvd` SHALL reject the whole edit with a reason that names Subsonic
- **AND** its queue SHALL stay unchanged

#### Scenario: Packaged mbvd receives an Emby item with stored Emby setup

- **WHEN** a queue edit with no Queue credential adds an Emby item to packaged `mbvd`, and packaged `mbvd` has usable stored Emby setup
- **THEN** the Emby item SHALL be eligible for its Bound queue

#### Scenario: Audiobookshelf episode submitted to daemon owner with installed setup and transport capability

- **WHEN** an Audiobookshelf podcast episode is submitted to a Local daemon that has installed Audiobookshelf setup, or to packaged `mbvd` with an Audiobookshelf Queue credential, and the owner has negotiated Audiobookshelf transport capability
- **THEN** the episode SHALL be eligible for that owner's Bound queue under the same canonical queue semantics as every other admitted QueueItem

#### Scenario: Audiobookshelf episode submitted to daemon owner without installed setup

- **WHEN** an Audiobookshelf podcast episode is submitted to a Local daemon that has no installed Audiobookshelf setup
- **THEN** the submission SHALL fail visibly without Bound queue mutation

### Requirement: The Player branches only at source and reporting boundaries

The playback pipeline SHALL treat all admitted queue slots uniformly through ordering, lifecycle, status, and queue management. Item-kind branching SHALL occur only to resolve the active media source and to select progress-reporting behavior. Resolution MAY be just in time when the source requires an active server lifecycle.

#### Scenario: Resolve an Emby item

- **WHEN** an Emby item reaches the play boundary
- **THEN** the Player owner SHALL resolve its authenticated Emby stream URL
- **AND** SHALL use Emby playback reporting

#### Scenario: Resolve a Feed entry

- **WHEN** a Feed entry reaches the play boundary
- **THEN** the Player owner SHALL resolve its enclosure URL or fallback link directly
- **AND** SHALL NOT report progress to Emby

#### Scenario: Resolve an Audiobookshelf episode

- **WHEN** an Audiobookshelf podcast episode becomes active on the eligible in-process Player owner
- **THEN** that owner SHALL create and own its Audiobookshelf playback session before resolving its source
- **AND** SHALL use Audiobookshelf playback-session progress reporting

### Requirement: Bound queue state synchronizes atomically

A Player owner SHALL publish its canonical queue revision, ordered slots, observed active slot, playback status, and pending transition as one coherent snapshot. Initial connection, mutation, playback observation, transition settlement, and reconnect SHALL use that representation. A Client SHALL replace its prior Bound-queue snapshot atomically and SHALL NOT reconcile independently delivered queue and playback coordinates into a second answer.

#### Scenario: Reconnect to a mixed Bound queue

- **WHEN** a compatible Client reconnects to an owner holding a mixed queue
- **THEN** it SHALL reconstruct the same slots, order, observed active slot, playback status, and pending transition from one owner snapshot

#### Scenario: Playback changes during a queue mutation

- **WHEN** the queue revision and observed active slot both change during one owner event-loop turn
- **THEN** Clients SHALL receive values from the same resulting owner state
- **AND** SHALL NOT temporarily pair the new queue with the previous active coordinate

#### Scenario: Client receives an owner snapshot

- **WHEN** a Client receives an owner snapshot in delivery order, regardless of the revision number carried by the owner
- **THEN** it SHALL atomically replace its previous Bound-queue snapshot and mint a Client-local queue revision for the adopted state
- **AND** SHALL NOT compare the owner's revision to order snapshots
- **AND** SHALL NOT preserve an optimistic active slot from the previous snapshot

#### Scenario: Player reports a slot change

- **WHEN** mpv advances to any slot in a mixed queue
- **THEN** the Player owner and connected Client SHALL report that slot using the canonical Queue slot identity
- **AND** the observation SHALL be published with the matching queue revision and playback status

### Requirement: Queue persistence round-trips every QueueItem

Persisted queue state SHALL serialize the canonical tagged `QueueItem` sequence and restore every supported item kind in the same order. Persisted items SHALL exclude Service credentials and ephemeral playback state. Persisted Emby and Audiobookshelf items SHALL carry no playback position. Saving SHALL clear it, and restoring state written by an earlier version SHALL also clear it. Feed entries SHALL keep their playback position. Legacy untagged Emby-only state SHALL remain readable.

#### Scenario: Restore a mixed queue

- **WHEN** persisted state contains Emby items, Feed entries, and Audiobookshelf podcast episodes
- **THEN** restoration SHALL preserve each slot's item kind, provider-qualified content identity, and ordering
- **THEN** restored Feed entries SHALL keep their playback position
- **THEN** owner admission SHALL run before restored slots enter a Bound queue

#### Scenario: Service positions are not persisted

- **WHEN** a queue holding an Emby video at 20 minutes and an Audiobookshelf episode at 5 minutes is persisted and restored
- **THEN** both restored items SHALL have no playback position

#### Scenario: Earlier state with Service positions

- **WHEN** persisted state written by an earlier version carries a playback position on an Emby item
- **THEN** the restored item SHALL have no playback position

#### Scenario: Restore legacy state

- **WHEN** persisted state contains the legacy untagged Emby-item shape
- **THEN** restoration SHALL interpret those values as Emby queue items without error

#### Scenario: Inspect persisted Audiobookshelf item

- **WHEN** an Audiobookshelf podcast episode is persisted
- **THEN** its representation SHALL contain no Service credential, playback `sessionId`, resolved URL, or request header

### Requirement: Unified ctrl behavior is capability-gated and additive

The ctrl protocol SHALL advertise additive capabilities for every QueueItem kind transported through unified queue state and operations without changing `CTRL_PROTOCOL_VERSION`. A QueueItem kind without a negotiated transport capability SHALL remain ineligible for that peer's Bound queue. Compatibility handling SHALL remain confined to the ctrl boundary and SHALL NOT create a second internal queue model.

#### Scenario: Both peers support an item's queue transport

- **WHEN** both ctrl peers advertise the capabilities required by every submitted QueueItem
- **THEN** queue state and operations SHALL carry the tagged QueueItem values and their canonical order

#### Scenario: Audiobookshelf transport is not negotiated

- **WHEN** a queue contains an Audiobookshelf episode and no Audiobookshelf transport capability is negotiated
- **THEN** that episode SHALL NOT be submitted to or represented as Bound by that owner
- **AND** no Audiobookshelf credential SHALL cross ctrl

#### Scenario: Legacy peer connects

- **WHEN** a peer does not advertise the unified queue capability
- **THEN** it SHALL retain its existing representable behavior through a compatibility adapter
- **AND** the owner SHALL continue to hold one canonical internal queue

### Requirement: Audiobookshelf queue transport is separately capability-gated
Audiobookshelf podcast items SHALL cross the unified ctrl queue boundary only when both peers support the additive Audiobookshelf queue capability. The capability SHALL describe static protocol support and SHALL NOT make a daemon owner eligible to bind or play the item.

#### Scenario: Both peers support Audiobookshelf queue transport
- **WHEN** a unified-queue operation or snapshot contains an Audiobookshelf podcast episode and both peers advertise Audiobookshelf queue support
- **THEN** the wire representation SHALL carry the provider-qualified episode in canonical slot order

#### Scenario: Audiobookshelf queue capability is absent
- **WHEN** either peer lacks Audiobookshelf queue support
- **THEN** the episode SHALL NOT be sent to or represented as Bound by that peer
- **THEN** every previously supported QueueItem kind SHALL retain existing behavior

### Requirement: Every queue transport direction applies compatibility gating
Audiobookshelf capability checks SHALL apply to incoming unified queue commands, initial owner snapshots, later owner broadcasts, and reconnect adoption. A compatible internal queue SHALL remain canonical and SHALL NOT be replaced by an item-kind-specific queue model.

#### Scenario: Older unified peer connects to an owner holding an episode
- **WHEN** a peer supports unified queues but not Audiobookshelf queue transport
- **THEN** it SHALL receive no Audiobookshelf QueueItem variant
- **THEN** the owner SHALL retain one canonical internal queue

#### Scenario: Older peer submits an unsupported episode
- **WHEN** a peer without negotiated Audiobookshelf queue support submits an Audiobookshelf QueueItem
- **THEN** the owner SHALL reject the unsupported operation without mutating its Bound queue

### Requirement: Audiobookshelf queue transport carries no lifecycle secrets
Audiobookshelf unified queue commands and snapshots SHALL contain provider-qualified media identity and ordinary queue metadata but SHALL NOT contain an API key, Authorization header, resolved source URL, or playback `sessionId`.

#### Scenario: Capable client receives an episode slot
- **WHEN** a capable client receives queue state containing an Audiobookshelf episode
- **THEN** it SHALL receive stable episode and slot identity without owner credentials or ephemeral playback state

### Requirement: Transport does not enable daemon owner admission
During this change every daemon Player owner SHALL continue treating Audiobookshelf podcast episodes as unplayable even when queue transport is negotiated. Transported values MAY be decoded and compatibility-filtered but SHALL NOT enter a daemon Bound queue or start playback.

#### Scenario: Capable peers negotiate transport before activation
- **WHEN** a client submits an Audiobookshelf episode to a daemon owner after this change
- **THEN** the owner SHALL visibly reject admission without source preparation or Bound queue mutation

### Requirement: A later client adopts the live daemon Audiobookshelf queue and progress
A capable client attaching to a daemon that owns active Audiobookshelf playback SHALL adopt the daemon's live canonical queue, active slot, playback status, and last-acknowledged Audiobookshelf progress as authoritative, and SHALL NOT overwrite that daemon authority with a saved local or shared queue snapshot. Adopted Audiobookshelf slots SHALL carry provider-qualified identity in canonical slot order and SHALL reconcile browse state on adoption.

#### Scenario: Client attaches while the daemon holds an Audiobookshelf queue
- **WHEN** a capable client attaches to a daemon whose canonical queue contains one or more Audiobookshelf episodes
- **THEN** the client SHALL adopt the live queue, active slot, and status rather than its persisted snapshot

#### Scenario: A stale saved snapshot is present at attach
- **WHEN** the attaching client holds a saved local or shared queue snapshot that differs from the daemon's live Audiobookshelf queue
- **THEN** the daemon's live queue SHALL win and the client SHALL NOT push its snapshot as authoritative

#### Scenario: Incapable peer attaches to an Audiobookshelf-holding owner
- **WHEN** a peer that did not negotiate Audiobookshelf queue transport attaches to an owner holding Audiobookshelf slots
- **THEN** it SHALL receive no Audiobookshelf QueueItem variant and every previously supported queue behavior SHALL continue

### Requirement: Service-specific refresh preserves unrelated queue-item kinds
A refresh sourced from one Service SHALL update or prune only queue slots that belong to that Service. It SHALL preserve every slot belonging to another Service or to Feeds, including both Audiobookshelf podcast episodes and Audiobookshelf books, without attempting to resolve their identities through the refreshing Service.

#### Scenario: Emby refresh observes an Audiobookshelf book
- **WHEN** an Emby refresh merges into a queue containing an inactive Audiobookshelf book
- **THEN** the book slot SHALL remain in the same canonical position
- **AND** SHALL NOT be reported as pruned because it has no Emby identity

#### Scenario: Emby refresh observes both Audiobookshelf shapes
- **WHEN** an Emby refresh merges into a mixed queue containing an Audiobookshelf podcast episode and a book
- **THEN** both Audiobookshelf slots SHALL remain unchanged
- **AND** Emby-owned slots SHALL continue to reconcile normally

### Requirement: Desired and observed playback remain distinct
A request to play a Queue slot SHALL create desired transition state and SHALL NOT itself change the observed active slot. The Player owner SHALL change the observed active slot only from a Playback-run observation naming an owner-assigned slot. User-visible playback state SHALL identify observed playback separately from any pending desired slot. When a queue replacement installs a new canonical queue, the Player owner SHALL clear the observed active slot so that stale slot identities from the prior queue do not influence subsequent navigation resolution.

#### Scenario: Slot selection is accepted
- **WHEN** a valid request selects a different Queue slot
- **THEN** the Player owner SHALL record the requested slot as pending
- **AND** the previously observed slot SHALL remain observed until the Playback run reports a transition

#### Scenario: Requested slot starts
- **WHEN** the Playback run reports the requested slot under the matching transition identity
- **THEN** the Player owner SHALL make that slot the observed active slot
- **AND** SHALL settle the request as applied

#### Scenario: Intermediate slot is observed
- **WHEN** a superseded transition briefly starts before the latest requested transition
- **THEN** the owner snapshot SHALL report that slot as observed playback
- **AND** SHALL retain the newer desired transition as pending

#### Scenario: Queue replacement clears observed state
- **WHEN** a queue replacement installs a new canonical queue while playback from the prior queue was observed
- **THEN** the Player owner SHALL clear the observed active slot
- **AND** navigation resolution SHALL fall back to the new queue's active slot until a Playback-run observation from the new queue arrives

### Requirement: Playback transitions are serialized with latest-wins queuing

Each explicit playback transition SHALL have monotonic request identity. A Player owner SHALL dispatch at most one transition to its Playback run at a time and SHALL retain at most one undispatched transition, replacing that queued transition when a newer request arrives. A Playback-run observation SHALL carry the identity of the single dispatched transition it settles; an observation with an older identity SHALL NOT settle or overwrite a newer request.

#### Scenario: Two requests arrive before confirmation

- **WHEN** a second transition request arrives while the first is in flight
- **THEN** the first SHALL remain the sole dispatched transition
- **AND** the second SHALL become the latest queued transition

#### Scenario: Three rapid requests arrive

- **WHEN** two newer transition requests arrive while one transition is in flight
- **THEN** only the newest undispatched request SHALL remain queued
- **AND** every displaced queued request SHALL be reported as superseded

#### Scenario: In-flight transition settles after a newer request

- **WHEN** the Playback run reports the identity and target of an older in-flight transition
- **THEN** that observation MAY update observed playback
- **AND** SHALL NOT settle the newer queued request
- **AND** the Player owner SHALL then dispatch the newest queued transition

#### Scenario: Same slot is requested again

- **WHEN** requests form an A-to-B-to-A sequence before all transitions settle
- **THEN** a late observation of the first A request SHALL carry its older identity
- **AND** SHALL NOT be accepted as confirmation of the newer A request

### Requirement: Stale slot addressing is rejected, not reinterpreted

A queue command or report that names a slot the receiving component no longer holds SHALL be rejected without mutating the canonical queue. A component SHALL NOT substitute a neighbouring slot, clamp to the nearest position, or fall back to a remembered position when the named slot is absent. Client-initiated rejection SHALL be observable through the existing command-rejection path; stale internal observations SHALL be discarded without user-facing noise.

#### Scenario: Mutation and command cross in flight

- **WHEN** a slot is removed from the canonical queue while a command addressing that slot is in flight
- **THEN** the command SHALL be rejected
- **AND** no other slot SHALL be removed, moved, or activated as a result

#### Scenario: Queue shrinks beneath an in-flight report

- **WHEN** a Playback run reports a slot that the Player owner's queue no longer contains
- **THEN** the owner SHALL discard the report without changing its observed active slot
- **AND** SHALL NOT clamp the report onto the nearest surviving slot

#### Scenario: Rejected mutation is surfaced

- **WHEN** a Client's queue mutation is rejected because its target slot is gone
- **THEN** the Client SHALL be told the mutation did not apply
- **AND** the Client SHALL adopt the Player owner's current snapshot

### Requirement: Near-end completion uses one rule

The decision that playback finished close enough to the end to count as completed SHALL be evaluated by one rule applied to the completed occurrence's own runtime. Every completion path, including ordinary advance, end of queue, quit, and process shutdown, SHALL reach the same verdict for the same completed occurrence, position, and media kind.

#### Scenario: Same completion, different exit path

- **WHEN** the same occurrence at the same position ends through natural advance, quit, or owner shutdown
- **THEN** each path SHALL produce the same near-end verdict
- **AND** the same watched-state and Consume outcome SHALL follow

#### Scenario: Runtime belongs to the completed occurrence

- **WHEN** live playback status already describes the next occurrence when completion is evaluated
- **THEN** the near-end verdict SHALL use the completed occurrence's runtime
- **AND** SHALL NOT use the replacement occurrence's runtime

### Requirement: Queue loading SHALL not flash a wrong track
When a Player loads a queue at a non-zero start index, the Playback run SHALL NOT briefly play or report a different slot before the intended start slot begins. The mpv playlist construction SHALL ensure that the intended start slot is the one that plays from the first audible moment.

#### Scenario: Queue loaded at middle position
- **WHEN** a queue of 100 items is loaded at start index 50
- **THEN** the Playback run SHALL begin playback of item 50 without first starting item 0
- **AND** observers SHALL not receive a transient active-slot report for any slot other than 50

#### Scenario: Queue loaded at index 0
- **WHEN** a queue is loaded at start index 0
- **THEN** playback SHALL begin at item 0 with no behavioral difference from a non-zero start

### Requirement: A Player owner refreshes Service progress for its queue

When a Player owner (Local daemon or packaged `mbvd`) builds its queue from persisted state, either by adopting a client's persisted queue snapshot while it has no queue of its own or by restoring its own Stay-alive queue at startup, and whenever a Client requests a queue refresh, it SHALL asynchronously refresh progress for the queue's Emby items from Emby and for its Audiobookshelf episodes and books from Audiobookshelf. The refresh SHALL NOT block playback of the queue. It SHALL apply the refreshed values to the owner's own canonical queue, not only to a client-side snapshot, and SHALL broadcast the refreshed queue or progress to attached clients once applied. A refreshed inactive slot SHALL take the server's position and watched or finished state as returned. A refresh SHALL NOT change the position of the slot that is currently playing, for either Service. An Audiobookshelf item the server reports no progress for SHALL keep no position.

#### Scenario: Cold daemon adopts a persisted queue with server-side progress

- **WHEN** a Local daemon with no existing queue receives an adoption request
  carrying a persisted snapshot whose items have resume progress on the
  owning Service
- **THEN** the daemon fetches current progress for those items from the
  Service asynchronously, merges it into its own canonical queue, and
  broadcasts the refreshed queue to attached clients — without requiring any
  item to be played first

#### Scenario: Stay-alive process restores its queue at startup

- **WHEN** the Stay-alive process starts and restores its persisted queue containing Emby items
- **THEN** it fetches current progress for those items from Emby asynchronously and broadcasts the refreshed queue once applied

#### Scenario: Restored Audiobookshelf slots show server progress

- **WHEN** the Stay-alive process restores a queue holding an Audiobookshelf episode the server reports at 40% and a book it reports finished
- **THEN** after the refresh applies, the episode slot SHALL show 40% and the book slot SHALL show as finished, without either being played

#### Scenario: Adopted item is played before the refresh completes

- **WHEN** the user plays an Emby or Audiobookshelf item from the adopted queue and the refresh result for that slot arrives while it is playing
- **THEN** the slot SHALL keep its live playback position
- **AND** attached clients SHALL NOT be told to show the refreshed position for that slot

#### Scenario: Manual queue refresh updates Audiobookshelf rows

- **WHEN** a Client requests a queue refresh while the owner's queue holds Audiobookshelf episodes whose server progress changed on another device
- **THEN** the owner SHALL apply the server's progress to those inactive slots and broadcast the refreshed queue

#### Scenario: Refresh is scoped to the owning Service

- **WHEN** the adopted queue contains items from more than one Service, or
  Feed entries
- **THEN** the refresh updates or prunes only the slots belonging to the
  Service it queried, and leaves every other slot's progress untouched

#### Scenario: Refresh does not regress adopted positions

- **WHEN** the refresh returns a position for an inactive slot that is lower than the position the slot currently shows
- **THEN** the slot SHALL take the fetched position; a lower server position is not a regression, because the server's position is the only progress source for Emby and Audiobookshelf items

### Requirement: The Stay-alive process holds the queue source

The Stay-alive process SHALL hold the queue source as part of its queue state. Every whole-queue replacement it accepts, every clear, and every source-only update SHALL set its source; a clear SHALL reset it to Unknown. A source-only update SHALL apply only to the queue lineage the owner held when the update was requested; a delayed update from an earlier queue SHALL NOT rename a later queue. A Client attached to that owner SHALL display the owner's source and SHALL NOT maintain an independent authoritative source for it. Saving the queue as a new playlist (Save As) and overwriting an existing playlist with the queue SHALL both reach the owner as source-only updates carrying the lineage observed when the save was requested; the Client SHALL report the queue clean only once an owner snapshot shows the new source. A Client that has not yet received an owner snapshot SHALL refuse to save the queue to a playlist, and SHALL create or change no server playlist.

#### Scenario: Playing a different source updates the owner

- **WHEN** a Client replaces the Stay-alive queue with items from a new album, playlist, or other source and starts playback
- **THEN** the owner's queue source SHALL become that new source
- **AND** every attached Client SHALL display the new source

#### Scenario: Clearing resets the source

- **WHEN** the Stay-alive queue is cleared
- **THEN** the owner's queue source SHALL reset to Unknown
- **AND** attached Clients SHALL display an empty queue with no source label

#### Scenario: A delayed Save As cannot rename a later queue

- **WHEN** a source-only update from an earlier queue arrives after another Client replaced the queue
- **THEN** the owner SHALL reject it
- **AND** the later queue's source SHALL remain unchanged

#### Scenario: Overwriting a playlist updates the owner's source

- **WHEN** a Client attached to the Stay-alive process overwrites an existing playlist with the queue and the server replacement succeeds
- **THEN** the Client SHALL send the owner a source-only update naming the replacement playlist, carrying the lineage observed when the overwrite was requested
- **AND** the queue SHALL stay dirty until an owner snapshot with that source arrives

#### Scenario: No owner snapshot refuses a playlist save

- **WHEN** a Client attached to the Stay-alive process has received no owner queue snapshot and the user saves, saves as, or overwrites a playlist
- **THEN** the Client SHALL show an error
- **AND** no server playlist SHALL be created, updated, or deleted

### Requirement: User-initiated queue replacements run without a confirmation prompt
When the user explicitly picks content to replace the playback queue, the system SHALL replace that queue without asking for confirmation, whether the target queue is populated or empty (user decision 2026-11-27: the user is trusted to make their own replacement decisions). This applies to album and artist track plays, playlist loads, shuffle-folder plays, context-menu Play and Shuffle, and grouped-tree track plays, as it does to library autoplay, single-item play, and replays that restore existing session state. A replacement whose items cannot play on the attached owner SHALL still raise the "play locally instead" prompt. Replacing the queue SHALL also discard unsaved changes to the queue's saved playlist without the save/discard prompt; the user's own save commands remain the way to keep those edits.

#### Scenario: Album track play over a populated queue
- **WHEN** the queue is populated and the user plays a track from an album
- **THEN** the queue is replaced without a confirmation prompt

#### Scenario: Playlist load over a populated queue
- **WHEN** the queue is populated and the user loads a playlist
- **THEN** the playlist replaces the queue without a confirmation prompt

#### Scenario: Unplayable items still fall through to local play
- **WHEN** the queue is populated and the chosen items cannot play on the attached owner
- **THEN** the "play locally instead" prompt is shown

#### Scenario: A dirty saved playlist's edits are discarded without a prompt
- **WHEN** the queue is bound to a saved playlist with unsaved edits and the user plays content that replaces the queue
- **THEN** the queue is replaced without a save/discard prompt
- **AND** the unsaved edits are discarded

### Requirement: Recorded progress follows one rule per observation kind

Each Player owner and each client copy of the canonical queue SHALL decide the position to record for a finished occurrence using one rule per observation kind, and every copy SHALL reach the same result for the same observation:

- A **completion** observation (the occurrence ended and playback moved on) SHALL record the observed position when the occurrence counts as played and is an Emby video, because Emby keeps the stop report's position as a resume point for a played item and the queue mirrors it. It SHALL record position zero for a played occurrence of any other kind. Otherwise it SHALL record the observed position only for non-audio media at or beyond 30 seconds, and SHALL keep the previously recorded position in every other case.
- A **stop** observation (the user stopped playback) SHALL record the observed position when it is positive and the occurrence counts as played and is an Emby video, and position zero otherwise, for the same mirror reason. It SHALL record position zero for a played occurrence of any other kind. Otherwise it SHALL record any positive observed position for non-audio media, and SHALL keep the previously recorded position for audio or a non-positive position.

A played occurrence that keeps its position SHALL present as in progress, not as played: the row's resume bar follows the recorded position whatever the played state. Resume behavior is unchanged and stays governed by the `playback-resume` rules.

#### Scenario: Video completes under 30 seconds

- **WHEN** a video occurrence with a recorded position of 20 minutes ends by moving on at 12 seconds without counting as played
- **THEN** every copy of the queue SHALL keep 20 minutes as that occurrence's position

#### Scenario: Audio completes mid-track

- **WHEN** an audio occurrence ends by moving on at 3 minutes without counting as played
- **THEN** every copy of the queue SHALL keep that occurrence's previous position

#### Scenario: Video stopped under 30 seconds

- **WHEN** the user stops a video occurrence at 12 seconds without it counting as played
- **THEN** every copy of the queue SHALL record 12 seconds for that occurrence

#### Scenario: Played occurrence

- **WHEN** an Emby video occurrence counts as played when its completion or stop is observed
- **THEN** every copy of the queue SHALL record the observed position for it
- **AND** the row SHALL present as in progress with that position, not as played

#### Scenario: Played occurrence with no observed position

- **WHEN** an occurrence of any kind counts as played and the observation carries no positive position, or the occurrence is a feed entry or audio
- **THEN** every copy of the queue SHALL record position zero for it

### Requirement: A slot resumes the same however it is reached

The resume position used when an occurrence starts SHALL follow the `playback-resume` source rule for its medium, and SHALL be the same whether the occurrence is reached by Next, Previous, a direct jump, an on-screen Next-Up accept, or the initial queue load. This applies to full-playlist and active-file playback alike. Emby video items SHALL resume from the position Emby reports when the start position is decided. Audiobookshelf items SHALL resume from the Audiobookshelf playback session's position. Feed entries SHALL resume from the canonical queue's recorded position.

#### Scenario: Previous back to a video left under 30 seconds

- **WHEN** an Emby video occurrence is played for 12 seconds, playback moves to the next slot, and the user invokes Previous
- **THEN** the video SHALL resume from the position Emby reports for it at that moment, the same position a direct jump to that slot would use

#### Scenario: Previous back to an audio track

- **WHEN** an audio occurrence is left mid-track by Next and the user invokes Previous
- **THEN** it SHALL start from the same position a direct jump to that slot would use

#### Scenario: Non-Audiobookshelf item in an active-file queue

- **WHEN** a queue plays in active-file mode and the user jumps to a non-Audiobookshelf occurrence
- **THEN** an Emby video occurrence SHALL resume from the position Emby reports for it, and a feed entry SHALL resume from the canonical queue's position for it

### Requirement: Relative navigation is resolved by the daemon Player owner

Next and Previous SHALL be resolved by the Player owner against its canonical queue, whatever sent them: keyboard, mouse, MPRIS, the tray, or an Emby remote-control command. This SHALL hold for the local daemon, whatever `stay_alive` is set to, and for packaged `mbvd`. The owner SHALL turn the step into a slot jump with its own request identity, dispatched and settled like any other slot jump. The Playback run SHALL NOT pick a neighbouring slot itself.

The neighbour SHALL be found from the latest requested target: the queued transition's target, else the in-flight transition's target, else the observed active slot. Next SHALL do nothing at the last slot and Previous SHALL do nothing at the first slot.

#### Scenario: MPRIS Next while attached to a Stay-alive daemon

- **WHEN** the TUI is attached to a Stay-alive daemon and the user invokes Next through MPRIS
- **THEN** the daemon's Player owner SHALL advance to the next canonical slot
- **AND** the request SHALL NOT be refused for lacking a ctrl wire form

#### Scenario: Emby remote Next under Stay-alive

- **WHEN** an Emby remote-control Next arrives at a Stay-alive daemon
- **THEN** the daemon's Player owner SHALL resolve the neighbour and dispatch a slot jump
- **AND** the target SHALL resume from the canonical queue

#### Scenario: Tray Next

- **WHEN** the user selects Next from the Local daemon's tray
- **THEN** the daemon's Player owner SHALL resolve and dispatch the step
- **AND** every attached client SHALL observe the resulting track change

#### Scenario: Keyboard Next

- **WHEN** the user presses Next in a Client attached to the local daemon
- **THEN** the local daemon SHALL resolve the neighbour and dispatch a slot jump with canonical resume

#### Scenario: Previous right after Next

- **WHEN** Next has been requested and not yet confirmed, and the user invokes Previous
- **THEN** Previous SHALL resolve from the requested Next target
- **AND** playback SHALL return to the slot that was playing before Next

#### Scenario: Next at the end of the queue

- **WHEN** the latest requested target is the last canonical slot and Next is invoked
- **THEN** no transition SHALL be dispatched

### Requirement: Client-initiated slot jumps are requested from the Player owner

A Client SHALL request every user-initiated jump to a canonical slot from the Player owner that
holds the queue, using the owner-resolved slot request. The terminal UI process is never a Player
owner, so a Client SHALL NOT resolve a jump locally. A Client SHALL NOT construct or transmit a
command that the ctrl transport has no wire form for. On completion of a requested jump, the
Client SHALL NOT set its own active slot from the requested slot; the active slot SHALL continue
to follow the owner's queue snapshot.

#### Scenario: Owner accepts the on-screen Next-Up accept action

- **WHEN** the mpv Next-Up accept affordance is activated
- **THEN** the Client SHALL request the jump from the Player owner
- **AND** the requested slot SHALL become active only through the owner's queue snapshot
- **AND** the Client process SHALL remain running

#### Scenario: Every client-initiated jump uses the same dispatch

- **WHEN** any client-initiated action jumps to an existing canonical slot
- **THEN** it SHALL be requested from the Player owner rather than constructing a local jump
  command directly

### Requirement: Queue edits reach the owner that holds the queue

A Client SHALL dispatch every canonical-queue edit (slot removal, slot move, item append or insert, clear, refresh) to the Player owner whose queue the queue panel shows: the directly controlled peer Player owner while the Client shows a peer, otherwise the local daemon. A Client has no canonical queue of its own: while it shows no peer, its shown queue is one of the local daemon's Named queues in every state, including while an Emby Session or a cast receiver is the playback output, so its edits SHALL reach that owner. A GUI Client SHALL name the shown Named queue in each edit to the local daemon; a TUI Client shows the current queue, and its edits SHALL reach the current queue.

#### Scenario: Direct-remote edits still reach the owner

- **WHEN** the Client is connected to a peer Player owner, shows that peer, and the user edits the shown queue
- **THEN** the edit SHALL be dispatched to that peer as a slot-addressed command

#### Scenario: Local edit while a session or cast is the target

- **WHEN** a Client shows no peer, an Emby Session or a cast receiver is the playback output, and the user edits the shown queue
- **THEN** the edit SHALL be dispatched to the local daemon
- **AND** SHALL NOT be applied only to a private Client copy

#### Scenario: A GUI edit of a resting queue

- **GIVEN** the GUI Client shows the resting Named queue `Kids` while `Default` plays
- **WHEN** the user removes a row
- **THEN** the edit SHALL be dispatched to the local daemon naming `Kids`
- **AND** `Default` SHALL NOT change

#### Scenario: A GUI Client connected to a peer shows a local queue

- **GIVEN** the GUI Client is connected to a peer and shows the local Named queue `Default`
- **WHEN** the user edits the shown queue
- **THEN** the edit SHALL be dispatched to the local daemon, not to the peer

### Requirement: Clients hold no editable queue

A Client's displayed queue SHALL change only by adopting a snapshot from the Player owner that holds that queue. A Client SHALL NOT insert, remove, move, replace, clear, refresh-merge, consume, or mark progress on a queue it displays, SHALL NOT predict an edit's or a playback transition's outcome, and SHALL NOT persist, restore, or seed a queue.

#### Scenario: Edit awaiting the owner

- **WHEN** the user removes a queue entry and the owner has not yet answered
- **THEN** the displayed queue SHALL still show the owner's last accepted state

#### Scenario: Owner rejects an edit

- **WHEN** the owner rejects a queue edit
- **THEN** the Client SHALL report that the edit did not apply
- **AND** the displayed queue SHALL be the owner's current state, with nothing to roll back

#### Scenario: Queue refresh

- **WHEN** the user refreshes the queue
- **THEN** the Client SHALL ask the owner to refresh its queue
- **AND** the refreshed items SHALL appear only through the owner's resulting snapshot

### Requirement: Queue edits are answered before the next input

Every queue edit a Client sends SHALL carry an identity, and the Player owner SHALL answer the sending Client with that identity and either the resulting snapshot or a rejection; other attached Clients SHALL receive the resulting snapshot as usual. The Client SHALL adopt the answer before handling its next input, so an accepted edit is visible in the next frame after the owner applies it. The Client SHALL wait for the answer for a bounded time only; when the bound passes, it SHALL report that the owner did not respond, keep showing the owner's last accepted state, and continue to adopt later snapshots, including a late answer to that edit. A remote Player owner that does not advertise answered queue edits SHALL still receive the edit, and the Client SHALL NOT wait for an answer from it.

#### Scenario: Rapid repeated removals

- **WHEN** the user presses the remove key three times in quick succession on consecutive entries of the local Owner queue
- **THEN** each removal SHALL be sent against the queue as updated by the previous removal's answer
- **AND** three entries SHALL be removed

#### Scenario: Other Clients see the edit

- **WHEN** one Client's queue edit is accepted while a second Client is attached
- **THEN** the second Client SHALL display the resulting queue from the owner's snapshot

#### Scenario: Owner does not answer in time

- **WHEN** the owner does not answer a queue edit within the bound
- **THEN** the Client SHALL report that the owner did not respond
- **AND** SHALL NOT show the edit as applied until an owner snapshot contains it

#### Scenario: Late answer arrives

- **WHEN** the owner's answer to an edit arrives after the Client stopped waiting
- **THEN** the Client SHALL adopt that answer's state like any other owner snapshot

#### Scenario: Idle load while an item plays

- **WHEN** the Client holds replacement content while the owner is still stopping the playing item
- **THEN** the Client SHALL keep handling input
- **AND** SHALL show nothing as loaded until an owner snapshot or an explicit play's answer carries it

#### Scenario: Older remote owner

- **WHEN** the user edits the queue of a connected peer Player owner that does not advertise answered queue edits
- **THEN** the edit SHALL be sent and the Client SHALL NOT wait for an answer
- **AND** the displayed queue SHALL follow that owner's later snapshots

### Requirement: Queue selection follows the selected slot

A Client's queue selection SHALL identify the selected queue slot, not a position. When the Client adopts the answer to its own queue edit, the selection SHALL stay on the selected slot wherever it moved; when that slot is gone, the selection SHALL move to the entry now at its former position, or to the last entry when that position no longer exists. The answer to the Client's own edit SHALL NOT move the selection to the playing entry. A snapshot the Client did not cause SHALL keep today's rule: the selection follows the active slot unless the user navigated the queue recently, in which case it stays on the user's slot as above. A whole-queue replacement SHALL move the selection to the replacement's start entry.

#### Scenario: Removing the selected entry

- **WHEN** the selected entry is removed and the owner's snapshot is adopted
- **THEN** the selection SHALL be on the entry that followed it, or on the new last entry when the removed entry was last

#### Scenario: Moving the selected entry

- **WHEN** the selected entry is moved and the owner's snapshot is adopted
- **THEN** the selection SHALL remain on that entry at its new position

#### Scenario: Track advance while browsing the queue

- **WHEN** the owner advances to the next track shortly after the user navigated to a different entry
- **THEN** the selection SHALL remain on the user's entry

#### Scenario: Track advance while not browsing

- **WHEN** the owner advances to the next track and the user has not navigated the queue recently
- **THEN** the selection SHALL move to the newly active entry

#### Scenario: Whole-queue replacement

- **WHEN** an adopted snapshot comes from a whole-queue replacement
- **THEN** the selection SHALL move to the replacement's start entry

### Requirement: Queue undo is an owner operation

Undoing a queue edit SHALL send the inverse edit to the Player owner and SHALL follow the same answered-edit rule as any other edit. Undoing a removal SHALL insert the removed item before the entry now at the removed item's former position, or at the end when that position no longer exists; the restored entry is a new occurrence. Undoing a move SHALL move the same slot back to its former position. Undo history SHALL belong to the Client that made the edits.

#### Scenario: Undo a removal

- **WHEN** the user removes the third entry and then undoes
- **THEN** the owner SHALL hold that item at the third position again
- **AND** every attached Client SHALL display it there

#### Scenario: Undo a move whose slot is gone

- **WHEN** the user undoes a move after another Client removed the moved entry
- **THEN** the owner SHALL reject the undo as stale slot addressing
- **AND** the Client SHALL report that the undo did not apply

### Requirement: A slot-run move is one queue edit

A Player owner SHALL apply a slot-run move as one edit: each run's slots, in the order the run lists them, SHALL land directly before the run's anchor slot, or at the tail when the run names none, and every other slot SHALL keep its relative order. The owner SHALL publish one snapshot. A move that names an absent slot SHALL be rejected whole. A move that leaves the order unchanged SHALL edit nothing.

#### Scenario: Two slots move before an anchor

- **GIVEN** the queue holds the slots A, B, C, D, E
- **WHEN** the owner applies one run of B and E before A
- **THEN** the queue holds B, E, A, C, D
- **AND** every attached Client receives one snapshot with that order

#### Scenario: A run moves to the tail

- **GIVEN** the queue holds the slots A, B, C, D
- **WHEN** the owner applies one run of A and B with no anchor
- **THEN** the queue holds C, D, A, B

#### Scenario: Several runs in one edit

- **GIVEN** the queue holds the slots B, E, A, C, D
- **WHEN** the owner applies one run of B before C and one run of E with no anchor
- **THEN** the queue holds A, B, C, D, E

#### Scenario: A moved slot is gone

- **WHEN** a slot-run move names a slot that the queue no longer holds
- **THEN** the owner rejects the move, and no slot moves

#### Scenario: The active slot moves

- **GIVEN** the second slot plays
- **WHEN** a slot-run move moves the second slot to the tail
- **THEN** the same occurrence keeps playing at its new position

#### Scenario: A resting Named queue

- **GIVEN** `Default` plays and `Kids` rests
- **WHEN** a Client sends a slot-run move that names `Kids`
- **THEN** `Kids` holds the new order, and `Default` does not change

### Requirement: Undo of a slot-run move is one step

Undoing a slot-run move SHALL be one undo step and one slot-run move edit. It SHALL return every moved slot to the place it held before the move: directly before the slot that followed it then, or at the tail when no slot followed it. It SHALL follow the rules of "Queue undo is an owner operation", so a moved slot that is gone makes the owner reject the undo whole.

#### Scenario: Undo a group move

- **GIVEN** the queue held A, B, C, D, E and the user moved B and E before A
- **WHEN** the user undoes once
- **THEN** the owner SHALL hold A, B, C, D, E again, applied as one edit

#### Scenario: Undo a group move whose slot is gone

- **GIVEN** the user moved B and E before A, and another Client then removed E
- **WHEN** the user undoes
- **THEN** the owner SHALL reject the undo, and no slot moves
