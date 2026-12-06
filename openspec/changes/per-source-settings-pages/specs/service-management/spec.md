# Spec Delta

## MODIFIED Requirements

### Requirement: Services have singleton lifecycle
mbv SHALL model one Emby Service, one Audiobookshelf Service, and one Feeds Service. Each kind SHALL exist at most once; Feeds SHALL always be present even when it contains no subscriptions. Each Service SHALL carry a persisted enabled flag; a disabled Service SHALL NOT be started or connected, SHALL keep its saved setup, and SHALL report the Disabled state.

#### Scenario: Services settings is opened
- **WHEN** the user opens Sources in Settings
- **THEN** mbv SHALL show the lifecycle, availability, and enabled state of supported Services
- **THEN** feed subscriptions SHALL be managed as contents of the always-present Feeds Service

#### Scenario: Remote Service is not configured
- **WHEN** a supported Remote Service has no validated setup
- **THEN** its Service state SHALL be Not configured

#### Scenario: Remote Service is disabled
- **WHEN** a supported Remote Service has a saved setup but its enabled flag is false
- **THEN** its Service state SHALL be Disabled
- **THEN** its saved setup SHALL be unchanged
