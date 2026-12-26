# Spec Delta: service-management

## MODIFIED Requirements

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

### Requirement: Service replacement and removal clear owned state
Changing a Remote Service's server URL SHALL replace the Service immediately on Save without confirmation. Replacing or removing a Service SHALL delete its credential and clear its queued and persisted item state, library positions, routes, and caches (including cached OPDS books and progress); removal SHALL return it to Not configured. Server-independent user settings (such as library layout or reader display preferences) SHALL be kept.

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
