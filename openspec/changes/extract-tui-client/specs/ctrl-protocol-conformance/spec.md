## MODIFIED Requirements

### Requirement: A versioned protocol directory pins each wire contract

The repository SHALL carry a public protocol directory `protocol/ctrl/v<N>/`
whose `<N>` is the `CTRL_PROTOCOL_VERSION` the directory pins. The directory
SHALL hold machine-checkable schema documents, a golden fixture corpus, and
documentation of the update and bump rules.

#### Scenario: Current version has its directory

- **WHEN** the current ctrl protocol version is 11
- **THEN** `protocol/ctrl/v11/` SHALL exist with schema documents, fixtures,
  and the rules document

#### Scenario: A protocol bump opens a new directory

- **WHEN** a breaking wire change bumps `CTRL_PROTOCOL_VERSION`
- **THEN** a new versioned directory SHALL be opened for the new version
- **THEN** the prior directory SHALL remain unchanged as the record of its
  version

### Requirement: The fixture corpus covers every wire shape

The corpus SHALL hold one golden fixture per command variant, per event
variant including every player-event variant, per negotiated handshake shape,
per queue item kind inside queue slot and snapshot shapes, and per rejection
and disconnect reason. A wire shape with no fixture, or a fixture with no wire
shape, SHALL fail the conformance check.

#### Scenario: New variant has no fixture yet

- **WHEN** a variant is added to a wire enum
- **WHEN** no fixture is added for it
- **THEN** the conformance check SHALL fail

#### Scenario: Removed variant leaves an orphaned fixture

- **WHEN** a wire variant is removed but its fixture remains
- **THEN** the conformance check SHALL fail

#### Scenario: Handshake coverage includes capability negotiation

- **WHEN** the corpus is enumerated
- **THEN** it SHALL include the Local control-credential hello, the
  credential-free packaged-daemon hello, the service-setup-admin hello, the
  owner-action hello, and an audio-only daemon hello
