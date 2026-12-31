# Spec Delta

## ADDED Requirements

### Requirement: A setup attempt always ends

A setup form SHALL run at most one attempt, a Save or a Test, at a time. An attempt SHALL end when its check answers or stops without an answer, whatever happened to the Service meanwhile. When it ends, Save and Test SHALL be available again.

#### Scenario: A Save's check stops without an answer

- **GIVEN** a Service is Ready and a Save of its setup runs
- **WHEN** the check stops without an answer
- **THEN** a failure toast names the Service
- **THEN** the Service returns to Ready with its saved setup unchanged
- **THEN** Save and Test are available

#### Scenario: A Test's check stops without an answer

- **WHEN** the check of a running Test stops without an answer
- **THEN** a failure toast names the Service and the Service state is unchanged
- **THEN** Save and Test are available

#### Scenario: The Service is disabled during a Save

- **GIVEN** a Save of a Service's setup runs
- **WHEN** the user disables the Service and the check then answers
- **THEN** the answer is dropped and the Service stays Disabled
- **THEN** after the user enables the Service again, Save and Test are available

#### Scenario: A Test after a successful Save

- **GIVEN** a Save on a Service's page succeeded and the page still shows
- **WHEN** the user presses Test
- **THEN** the Test runs and a toast shows its result

### Requirement: A failed Save restores the Service state

A Save that fails SHALL return the Service to the state it had when the user pressed Save. A Service with no saved setup SHALL stay Not configured after a failed Save.

#### Scenario: A first Save is rejected

- **GIVEN** OPDS is Not configured
- **WHEN** the user saves a setup and the server rejects the credential
- **THEN** a failure toast shows and OPDS stays Not configured

#### Scenario: A Save over a working setup fails

- **GIVEN** Subsonic is Ready with a saved setup
- **WHEN** the user saves another server and that server does not answer
- **THEN** a failure toast shows and Subsonic returns to Ready with its saved setup
