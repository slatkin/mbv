# Spec Delta: service-enablement

## MODIFIED Requirements

### Requirement: Each Service has a persisted enabled flag

Every Service SHALL have an enabled flag persisted in the `[services]` table of the configuration (`emby`, `audiobookshelf`, `subsonic`, `opds`, `feeds`, `snapcast`). An absent table or absent key SHALL mean enabled, so existing configurations keep every Service enabled without migration.

#### Scenario: Existing configuration has no [services] table

- **WHEN** mbv reads a configuration that predates the `[services]` table
- **THEN** every Service SHALL be enabled
- **THEN** startup behavior SHALL be unchanged

#### Scenario: A flag is written

- **WHEN** the user toggles a Service's Enable control on its Settings page
- **THEN** the new flag value SHALL be persisted durably before the Service's runtime state changes

#### Scenario: Existing configuration has no opds key in [services]

- **WHEN** mbv reads a configuration whose `[services]` table predates `opds`
- **THEN** the OPDS Service SHALL default to enabled

#### Scenario: Disabling the OPDS Service

- **GIVEN** the OPDS Service is Ready with a saved setup
- **WHEN** the user turns the Enable toggle off on the OPDS Settings page
- **THEN** `[services] opds = false` SHALL be persisted durably before stopping the OPDS runtime
- **THEN** OPDS SHALL become Disabled while keeping its saved setup and credential
