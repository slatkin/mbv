# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: Packaged owner-service reconciliation is local-only
The v9 ctrl protocol SHALL carry `CtrlCmd::ApplyServiceSetup { kind, revision }` and the matching `CtrlEvent::ServiceSetupApplied { kind, revision }` or `CtrlEvent::ServiceSetupRejected { kind, revision, reason }` for `ServiceKind::Emby`, `ServiceKind::Audiobookshelf`, and `ServiceKind::Subsonic`. It SHALL carry no setup values, identity hash, or Service credential. `reason` SHALL be one of `UnsupportedService`, `RevisionMismatch`, `StorageUnavailable`, or `TransitionRejected`.

#### Scenario: Packaged Unix ctrl applies a persisted setup
- **WHEN** a packaged-daemon local Unix client sends `ApplyServiceSetup` for a committed Emby, Audiobookshelf, or Subsonic Service revision
- **THEN** the daemon SHALL return an applied or explicitly rejected response for that request

#### Scenario: TCP client sends owner administration to a packaged daemon
- **WHEN** a TCP client sends `ApplyServiceSetup` to a packaged daemon
- **THEN** the daemon SHALL reject the request without changing Service runtime state

#### Scenario: Cross-owner client sends owner administration
- **WHEN** a client attached to one owner sends `ApplyServiceSetup` to a different owner process it is not the local client of
- **THEN** the receiving owner SHALL reject the request without rereading Service storage or changing runtime state
