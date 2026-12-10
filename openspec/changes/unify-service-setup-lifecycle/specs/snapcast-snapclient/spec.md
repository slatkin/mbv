# Spec Delta

## ADDED Requirements

### Requirement: The typed Snapclient preferences save with Save

The Snapclient host, port, soundcard, and latency fields SHALL be a form with Save and Cancel. A typed change SHALL save nothing until the user presses Save, and Cancel SHALL revert the fields to the saved values. A Save SHALL apply the changed fields to the committed record under the configuration lock, raise its revision when its content changes, and signal the local Owner once. A preference typed with no saved setup SHALL stage nothing.

#### Scenario: Typing a host saves nothing

- **GIVEN** a saved setup exists
- **WHEN** the user types part of a Snapclient host and stops typing
- **THEN** nothing is saved and the local Owner is not signalled

#### Scenario: Saving a typed host

- **GIVEN** the user typed a Snapclient host
- **WHEN** the user presses Save
- **THEN** one durable save carries the new host
- **THEN** the local Owner is signalled with the persisted revision

#### Scenario: Cancelling a typed port

- **GIVEN** the user typed a new Snapclient port
- **WHEN** the user presses Cancel
- **THEN** the port field shows the saved port and nothing is saved

### Requirement: The Snapclient picks and Play here save at once

The Snapclient player and mixer picks and the Play here preference SHALL save at once when the user changes them, with no Save, and SHALL signal the local Owner with the persisted revision.

#### Scenario: Picking a mixer

- **GIVEN** a saved setup exists
- **WHEN** the user picks a Snapclient mixer
- **THEN** one durable save carries the new mixer and the local Owner is signalled

## REMOVED Requirements

### Requirement: The typed Snapclient preferences save once when the typing settles
**Reason**: A save when the typing settles applies a half-typed host or port and restarts the Snapclient with it, and the page gives no sign that these fields save by themselves.
**Migration**: The typed fields save with the form's Save, by the requirement *The typed Snapclient preferences save with Save*. The Play here preference and the player and mixer picks still save at once.
