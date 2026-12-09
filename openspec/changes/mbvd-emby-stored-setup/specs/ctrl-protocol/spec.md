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
