# Spec Delta

## ADDED Requirements

### Requirement: The slot-run move is additively negotiated

A Player owner SHALL advertise the `queue-move-slots` capability in its ctrl hello and SHALL accept the slot-run move command. The command names one or more runs; each run lists slots and the slot it lands before, or the tail. The command carries the edit identity and the Named queue as the other queue edits do. Both SHALL be additive within protocol version 10. A Client SHALL NOT send the command to an owner that does not advertise the capability.

#### Scenario: A current owner greets a Client

- **WHEN** the per-user Owner process or a current packaged `mbvd` sends its hello
- **THEN** the hello advertises `queue-move-slots`

#### Scenario: A Client meets a peer without the capability

- **WHEN** the connected peer does not advertise `queue-move-slots`
- **THEN** the Client SHALL NOT send the slot-run move to it

#### Scenario: The protocol version stays

- **WHEN** a current binary sends its hello
- **THEN** its protocol version is 10
