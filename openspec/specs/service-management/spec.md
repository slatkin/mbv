# service-management Specification

## Purpose
Defines singleton Service setup, state, credential handling, migration, repair, replacement, and removal through mbv's Settings interface.

## Related

- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [Service](../../../CONTEXT.md#service)
- [Remote Service](../../../CONTEXT.md#remote-service)
- [Service setup](../../../CONTEXT.md#service-setup)
- [Service state](../../../CONTEXT.md#service-state)
- [Service credential](../../../CONTEXT.md#service-credential)
- [Service-owned state](../../../CONTEXT.md#service-owned-state)
- [Service replacement](../../../CONTEXT.md#service-replacement)
- [Service removal](../../../CONTEXT.md#service-removal)
- [Feeds Service / Feeds tab](../../../CONTEXT.md#feeds-service--feeds-tab)
- [service-enablement](../service-enablement/spec.md)
- [38 A repeated GUI shape has one mechanics owner](../../../docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md)
- [43 Every path to Ready runs the one post-Ready step](../../../docs/invariants/43-every-path-to-ready-runs-the-one-post-ready-step.md)
- [opds-service](../opds-service/spec.md)

## Requirements
### Requirement: Services have singleton lifecycle
mbv SHALL model one Emby Service, one Audiobookshelf Service, one Subsonic Service, one OPDS Service, one Feeds Service, and one Snapcast Service. Each kind SHALL exist at most once; Feeds SHALL always be present even when it contains no subscriptions. Each Service SHALL carry a persisted enabled flag; a disabled Service SHALL NOT be started or connected, SHALL keep its saved setup, and SHALL report the Disabled state.

#### Scenario: A Service's Settings page is opened
- **WHEN** the user opens a Service's page in Settings
- **THEN** mbv SHALL show that Service's lifecycle, availability, and enabled state on the page
- **THEN** feed subscriptions SHALL be managed as contents of the always-present Feeds Service's page

#### Scenario: Remote Service is not configured
- **WHEN** a supported Remote Service (Emby, Audiobookshelf, Subsonic, or OPDS) has no validated setup
- **THEN** its Service state SHALL be Not configured

#### Scenario: Remote Service is disabled
- **WHEN** a supported Remote Service has a saved setup but its enabled flag is false
- **THEN** its Service state SHALL be Disabled
- **THEN** its saved setup SHALL be unchanged

### Requirement: Remote Service setup is validated before commit
mbv SHALL commit a Remote Service setup only after successfully authenticating it and confirming the remote identity. A failed setup attempt SHALL NOT replace a previously working setup or leave an unverified persisted Service.

#### Scenario: New setup validates successfully
- **WHEN** the user supplies a valid server and credential through Services settings
- **THEN** mbv SHALL persist the setup and Service credential
- **THEN** the Service SHALL become Ready

#### Scenario: New setup cannot be validated
- **WHEN** the supplied server is unreachable or rejects the credential
- **THEN** mbv SHALL report the validation failure in Services settings
- **THEN** it SHALL NOT persist the attempted setup

### Requirement: A committed setup starts the Service as a launch does

When a Remote Service setup commits (a first setup, a repair, or a replacement), mbv SHALL run the same startup step for that Service that a launch runs for a saved setup. No work SHALL happen only at launch. After the commit the Service SHALL show the same content that a restart would show, with no restart.

#### Scenario: A first setup needs no restart

- **GIVEN** a Remote Service is Not configured
- **WHEN** the user saves a setup that validates
- **THEN** the Service runs its startup step and its libraries appear with no restart

#### Scenario: A replacement needs no restart

- **GIVEN** a Remote Service is Ready with a saved setup
- **WHEN** the user saves a replacement with a different server
- **THEN** the Service runs its startup step for the new server and shows the new server's libraries with no restart

#### Scenario: A repair needs no restart

- **GIVEN** a Remote Service is in Needs authentication
- **WHEN** the user saves a new credential that validates
- **THEN** the Service runs its startup step and becomes Ready with no restart

### Requirement: Emby setup generates a Service credential
Emby Service setup SHALL collect server URL, username, and password, authenticate those credentials with Emby, and persist only the returned token and required Emby identity metadata. The username and password SHALL remain transient and SHALL NOT be written to configuration or credential storage.

#### Scenario: Emby credentials are accepted
- **WHEN** the user submits a valid Emby server, username, and password
- **THEN** mbv SHALL generate and persist the returned Emby token
- **THEN** the password SHALL not be retained after setup completes

#### Scenario: Emby credentials are rejected
- **WHEN** Emby rejects the submitted username or password
- **THEN** no new Emby Service credential SHALL be persisted
- **THEN** the setup form SHALL remain available for correction

### Requirement: Service credentials are isolated local secrets
Each Remote Service credential (Emby token, Audiobookshelf API key, Subsonic password, OPDS password) SHALL be stored separately from general configuration and separately from other Service credentials in a file restricted to the current user (mode `0600`). Service credentials SHALL NOT require or be stored in optional shared-state infrastructure.

#### Scenario: Emby token is persisted
- **WHEN** Emby setup completes successfully
- **THEN** its token SHALL be written to the Emby Service's secret file with mode `0600`
- **THEN** it SHALL NOT be written to `config.toml`

#### Scenario: OPDS password is persisted

- **WHEN** OPDS setup completes successfully
- **THEN** its password SHALL be written to the OPDS Service's secret file with mode `0600`
- **THEN** it SHALL NOT be written to `config.toml`

#### Scenario: One Service credential is removed
- **WHEN** one Remote Service credential is cleared or removed
- **THEN** credentials belonging to every other Service SHALL remain unchanged

### Requirement: Existing Emby setup migrates automatically
On first use of the new Service model, mbv SHALL migrate the existing Emby server URL, token, and user ID into the Emby Service setup without prompting for credentials. The legacy credential file SHALL be removed only after the new secret file is durably written.

#### Scenario: Valid legacy setup exists
- **WHEN** mbv finds an existing Emby server configuration and `token.json`
- **THEN** it SHALL create the equivalent configured Emby Service
- **THEN** the user SHALL not be asked to authenticate again solely because of migration

#### Scenario: Migration write fails
- **WHEN** mbv cannot durably write the new Emby secret file
- **THEN** it SHALL retain the legacy credential file intact
- **THEN** it SHALL report the migration failure without losing the credential

### Requirement: Runtime failures preserve the correct setup state
Connectivity failures SHALL place a configured Remote Service in Unavailable while preserving its setup and Service credential. Explicit credential rejection SHALL place it in Needs authentication, preserve its server setup and Service-owned state, and clear the rejected secret.

#### Scenario: Configured server is temporarily unreachable
- **WHEN** a Ready or Connecting Remote Service encounters a connectivity failure
- **THEN** it SHALL become Unavailable
- **THEN** its server setup and Service credential SHALL remain persisted

#### Scenario: Configured server rejects its credential
- **WHEN** a Remote Service receives an authentication rejection for its persisted credential
- **THEN** it SHALL become Needs authentication
- **THEN** mbv SHALL delete the rejected secret but preserve the server setup and Service-owned state

#### Scenario: Authentication is repaired
- **WHEN** the user successfully supplies a replacement credential for a Service in Needs authentication
- **THEN** the Service SHALL retain its existing identity and Service-owned state
- **THEN** it SHALL become Ready

### Requirement: Service replacement and removal clear owned state
Changing a Remote Service's server URL SHALL replace the Service immediately on Save without confirmation. Replacing or removing a Service SHALL delete its credential and clear its queued and persisted item state, library positions, routes, caches (including cached OPDS books and progress); removal SHALL return it to Not configured. Server-independent user settings (such as library layout or reader display preferences) SHALL be kept.

#### Scenario: User replaces the Emby server
- **WHEN** the user saves setup of a different Emby server
- **THEN** mbv SHALL clear local state belonging to the previous Emby server
- **THEN** native IDs from the previous server SHALL NOT be resolved against the replacement server

#### Scenario: A new address of the same server is a replacement
- **GIVEN** a Remote Service has a saved setup
- **WHEN** the user saves a setup whose server URL differs only in its host name
- **THEN** mbv SHALL replace the setup at once, with no confirmation
- **THEN** the replacement SHALL clear all state that came from the previous server

#### Scenario: A removal keeps the user's settings
- **GIVEN** the user set the Subsonic library layout to groups, then albums
- **WHEN** the user removes Subsonic and saves a new setup
- **THEN** the new setup shows the groups, then albums layout

#### Scenario: User removes Emby
- **WHEN** the user confirms Emby Service removal
- **THEN** mbv SHALL delete the Emby setup and credential
- **THEN** it SHALL clear Emby-owned local state and show Emby as Not configured
- **THEN** the Client and Feeds Service SHALL remain usable

#### Scenario: User replaces or removes OPDS

- **WHEN** the user saves a new OPDS server URL or removes the OPDS Service
- **THEN** mbv SHALL delete the prior OPDS credential, cached books, local reading progress, and catalog state while keeping reader display preferences and every other Service untouched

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

