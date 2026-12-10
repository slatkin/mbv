# Spec Delta

## ADDED Requirements

### Requirement: The Snapclient settings save with the Snapcast form's Save

The Snapclient host, port, soundcard, and latency fields and the player and mixer picks SHALL be fields of the Snapcast setup form. A typed change or a pick SHALL save nothing until the user presses the form's Save. A successful Save SHALL write the connection and Snapclient fields to the committed record in one save under the configuration lock, keep its Play here preference, raise its revision when its content changes, and signal the local Owner once. An empty Snapclient field SHALL clear its override. A port or latency that is not a valid number SHALL refuse the Save with an error under the field. The Snapclient fields SHALL show only while a setup is saved.

#### Scenario: Typing a host saves nothing

- **GIVEN** a saved setup exists
- **WHEN** the user types part of a Snapclient host and stops typing
- **THEN** nothing is saved and the local Owner is not signalled

#### Scenario: Picking a mixer saves nothing

- **GIVEN** a saved setup exists
- **WHEN** the user picks a Snapclient mixer
- **THEN** nothing is saved and the local Owner is not signalled

#### Scenario: Saving a typed host and a picked mixer

- **GIVEN** the user typed a Snapclient host and picked a Snapclient mixer
- **WHEN** the user presses Save
- **THEN** one durable save carries the new host and the new mixer
- **THEN** the local Owner is signalled once with the persisted revision

### Requirement: Play here saves at once

The Play here preference SHALL save at once when the user changes it, and SHALL signal the local Owner with the persisted revision. It is not a field of the Snapcast setup form.

#### Scenario: Turning on Play here

- **GIVEN** a saved setup exists
- **WHEN** the user turns on Play here
- **THEN** one durable save carries the new preference and the local Owner is signalled

## REMOVED Requirements

### Requirement: The typed Snapclient preferences save once when the typing settles
**Reason**: A save when the typing settles applies a half-typed host or port and restarts the Snapclient with it, and the page gives no sign that these fields save by themselves.
**Migration**: The Snapclient fields and picks save with the Snapcast form's Save, by the requirement *The Snapclient settings save with the Snapcast form's Save*. The Play here preference saves at once, by the requirement *Play here saves at once*.
