# Spec Delta

## MODIFIED Requirements

### Requirement: Empty setup opens Services settings
When no enabled Remote Service is configured and the Feeds Service is disabled or has no subscriptions, mbv SHALL initially open Settings at the Services group's first page (Emby). This routing SHALL NOT create a separate setup wizard or prevent navigation elsewhere in the Client.

#### Scenario: First launch has no content setup
- **WHEN** mbv starts with no enabled, configured Remote Service and no feed subscriptions
- **THEN** the Client SHALL open directly to the Emby Service's page in Settings
- **THEN** the user SHALL be able to leave that view without configuring a Service

#### Scenario: Existing content setup is present
- **WHEN** mbv starts with at least one enabled, configured Remote Service or an enabled Feeds Service with subscriptions
- **THEN** mbv SHALL use its ordinary content-oriented initial navigation

#### Scenario: A configured Service is disabled
- **WHEN** mbv starts with a saved Emby setup whose enabled flag is false and no other enabled Service
- **THEN** the Client SHALL open directly to the Emby Service's page in Settings
