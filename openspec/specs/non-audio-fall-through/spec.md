# non-audio-fall-through Specification

## Purpose
Lets a client attached to a Player owner that cannot play the selected media
ask the user before playing that selection on the client's own Player, and stop
and detach from that owner when the user accepts.

## Related

- [ADR 0017: Composed and Bound Queue Stages](../../../docs/adr/0017-composed-and-bound-queue-stages.md)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Owner process](../../../CONTEXT.md#owner-process)
- [Audio-only owner](../../../CONTEXT.md#audio-only-owner)
- [Unplayable item](../../../CONTEXT.md#unplayable-item)
- [Owner admission / Service eligibility](../../../CONTEXT.md#owner-admission--service-eligibility)
- [Attach](../../../CONTEXT.md#attach)
- [Direct remote control](../../../CONTEXT.md#direct-remote-control)
- [Library route](../../../CONTEXT.md#library-route)
- [Session output](../../../CONTEXT.md#session-output)
- [Playback output](../../../CONTEXT.md#playback-output)
- [unified-playback-queue](../unified-playback-queue/spec.md)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [player-target-locality](../player-target-locality/spec.md)
- [10 Deferred queue mutations execute through their owning transitions](../../../docs/invariants/10-deferred-queue-mutation-slot-ownership.md)
- [31 Severing a target stops no playback](../../../docs/invariants/31-severing-a-target-stops-no-playback.md)

## Requirements

### Requirement: Eligible control relationships

Fall-through SHALL apply when the client is attached to a Player owner that the
client knows cannot play the selection: a ctrl-attached daemon that advertised
audio-only, or a local owner whose Emby Session output advertises playable
media types that exclude the selection's media kind. It SHALL NOT apply through a
Library route, through a session the client does not control, or to an owner
whose playable-media capability the client does not know.

#### Scenario: Direct remote control is eligible
- **WHEN** the user explicitly plays a video while Direct remote control targets an owner that advertised audio-only
- **THEN** the client SHALL treat that play as eligible for fall-through

#### Scenario: Explicit daemon attachment is eligible
- **WHEN** a client launched against an explicit remote daemon endpoint explicitly plays a video and that owner advertised audio-only
- **THEN** the client SHALL treat that play as eligible for fall-through

#### Scenario: Emby session owner is eligible
- **WHEN** the local owner's output is an Emby Session whose advertised playable media types are audio only and the user explicitly plays a video
- **THEN** the client SHALL treat that play as eligible for fall-through

#### Scenario: Library route is ineligible
- **WHEN** a Library route targets an owner that advertised audio-only
- **THEN** explicit play and enqueue actions SHALL retain Library-route behavior
- **THEN** the client SHALL NOT raise the local-playback prompt

### Requirement: Routing decision for explicit selections

For each eligible explicit play, the client SHALL decide before submitting or
mutating queue presentation state whether the owner can play the selection.
When the owner cannot play any item in the selection, the client SHALL raise a
confirmation prompt instead of submitting and SHALL submit nothing while that
prompt is open. The prompt SHALL name the selection and SHALL offer playing it on
this machine; `y`, `Y`, and Enter SHALL accept it, and `n`, `N`, and Esc SHALL
decline it. Declining SHALL leave the attachment, its Bound queue, playback, and
queue presentation unchanged.

#### Scenario: Wholly non-audio selection
- **WHEN** the user explicitly plays a selection whose items the eligible owner cannot play
- **THEN** the client SHALL raise the confirmation prompt
- **THEN** the client SHALL NOT submit any item of that selection to the owner

#### Scenario: Mixed selection
- **WHEN** an eligible explicit selection contains items the owner can play and items it cannot
- **THEN** the client SHALL NOT raise the prompt
- **THEN** the client SHALL submit the selection to the owner
- **THEN** the client SHALL report the number of items in it that the owner cannot play

#### Scenario: Wholly audio selection
- **WHEN** an eligible explicit selection contains only items the owner can play
- **THEN** the client SHALL submit the selection to the owner

#### Scenario: Peer without the capability
- **WHEN** the attached owner's playable-media capability is unknown to the client
- **THEN** the client SHALL submit the selection to the owner
- **THEN** the client SHALL NOT raise the local-playback prompt

#### Scenario: Declined prompt
- **WHEN** the user declines the confirmation prompt
- **THEN** the client SHALL leave the attachment, its Bound queue, and playback unchanged

### Requirement: Fall-through is per explicit action

The client SHALL evaluate every explicit play independently. Fall-through SHALL
NOT become a persistent routing mode and SHALL NOT be invoked by queue
auto-advance, resume, or owner-initiated events. An explicit enqueue SHALL NOT
raise the prompt and SHALL NOT stage the selection on the client's own queue; it
SHALL retain the enqueue behavior the client already has for the attached owner.

#### Scenario: Action after fall-through
- **WHEN** the user explicitly plays another item after an item has fallen through
- **THEN** the client SHALL evaluate that play against the then-current attachment
- **THEN** the client SHALL evaluate it as an ordinary local play when the fall-through ended the attachment

#### Scenario: Bound queue advances
- **WHEN** the attached owner advances within its Bound queue
- **THEN** the client SHALL NOT raise the prompt for that advance

#### Scenario: Explicit enqueue of an unplayable selection
- **WHEN** the user explicitly enqueues a selection the eligible owner cannot play
- **THEN** the client SHALL NOT raise the prompt
- **THEN** the client SHALL NOT append that selection to the client's own queue
- **THEN** the client SHALL submit the enqueue to the owner as it does today

### Requirement: The attached owner's playable-media capability is known before routing

The client SHALL retain each attached owner's advertised playable-media
capability and consult it before routing an explicit play. A ctrl peer's
audio-only advertisement and the advertised playable media types of the owner's
Emby Session output SHALL both be available to that decision. An owner that advertises
no playable-media capability SHALL be treated as able to play the selection, and
an advertised capability the client does not recognize SHALL NOT prevent the
connection.

#### Scenario: ctrl peer advertises audio-only
- **WHEN** the client attaches to a ctrl peer whose handshake advertises audio-only
- **THEN** the client SHALL treat that owner as unable to play video for as long as the connection lasts

#### Scenario: ctrl peer advertises no playable-media capability
- **WHEN** the client attaches to a ctrl peer whose handshake advertises no playable-media capability
- **THEN** the client SHALL treat that owner as able to play the selection

#### Scenario: Emby session advertises audio playable media types only
- **WHEN** the owner presents an Emby Session output whose playable media types are audio only
- **THEN** the client SHALL treat that owner as unable to play video while that Session is the output

#### Scenario: Unrecognized advertised capability
- **WHEN** a peer's handshake advertises a capability the client does not recognize
- **THEN** the client SHALL connect
- **THEN** the client SHALL behave as if that capability were absent

### Requirement: Confirmed local playback stops the owner and ends the attachment

When the prompt is accepted, the client SHALL stop the attached owner, then end
the attachment, then play the selection as local playback. It SHALL stop the
owner rather than pause it, so the owner does not keep playing underneath the
local item, and it SHALL NOT control, command, or present that owner's Bound
queue after the fall-through. For an Emby Session output, ending the attachment
SHALL return the local owner's output to local playback.

#### Scenario: Playing a film locally
- **WHEN** the user confirms playing a film locally while attached to an audio-only owner
- **THEN** the client SHALL stop the owner before local playback starts
- **THEN** the client SHALL end the attachment
- **THEN** the client SHALL play the selection as local playback
- **THEN** the client SHALL NOT present the owner's Bound queue

#### Scenario: Emby session owner
- **WHEN** the user confirms playing a film locally while the local owner's output is an audio-only Emby Session
- **THEN** the client SHALL stop playback on the Session
- **THEN** the client SHALL select local playback as the owner's output
- **THEN** the client SHALL play the selection as local playback

#### Scenario: Former owner after the fall-through
- **WHEN** local playback from a confirmed fall-through is playing
- **THEN** the client SHALL NOT send transport or queue commands to the former owner

### Requirement: Local Player preparation precedes ending the attachment

Before ending the attachment, the client SHALL prepare a local Player: this machine's local
daemon, reached through the client's existing connection to it when it holds one, or started or
attached when it does not. The terminal UI
process SHALL NOT construct a Player of its own. It SHALL end the attachment only after that
preparation succeeds. When preparation fails, including when the local daemon refuses the
connection as an exclusive owner, the client SHALL keep the attachment unchanged, report the
failure, and play nothing locally. The client's media-key target SHALL follow the Player that owns
transport after the fall-through.

#### Scenario: No local Player exists
- **WHEN** a client confirms a fall-through and holds no connection to this machine's local daemon
- **THEN** the client SHALL start or attach this machine's local daemon before ending the attachment
- **THEN** the client SHALL play the selection on that local daemon

#### Scenario: Preparation fails
- **WHEN** the client cannot prepare a local Player
- **THEN** the client SHALL keep the attachment unchanged
- **THEN** the client SHALL report the failure
- **THEN** the client SHALL NOT play the selection locally
