# Spec Delta

## ADDED Requirements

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
