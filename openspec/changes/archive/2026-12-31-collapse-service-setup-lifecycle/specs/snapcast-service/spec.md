# Spec Delta

## MODIFIED Requirements

### Requirement: Setup succeeds

A submitted setup validates off the core thread with one connection attempt and
one RPC-version check, with no reconnect. A second submit while one validation
runs is refused. Each attempt carries a generation; only a completion whose
generation still matches may apply.

A success saves the setup in memory and on disk, replaces any running worker
under a new generation, and connects. The form SHALL hold its typed values
through the validation, and SHALL show the saved values when the setup is saved.

Replacing the server keeps the per-machine Snapclient options the previous
record carried: a new host or port never resets them.

#### Scenario: A validated host and port

- **GIVEN** the Snapcast setup form holds a reachable Snapserver
- **WHEN** the user submits the form and the validation succeeds
- **THEN** the setup SHALL be saved in memory and on disk
- **THEN** the Service SHALL move to Connecting under the new worker
- **THEN** the form SHALL show the saved values while the Service connects

#### Scenario: A replaced server

- **GIVEN** a saved setup carries a Snapclient player and launch options
- **WHEN** the user submits a setup for another Snapserver
- **THEN** the saved record SHALL keep those options
