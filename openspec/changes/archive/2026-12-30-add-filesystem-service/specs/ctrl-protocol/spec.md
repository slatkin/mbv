# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements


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
