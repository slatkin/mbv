# Spec Delta

## MODIFIED Requirements

### Requirement: Empty setup opens Services settings
When no enabled Remote Service (Emby, Audiobookshelf, Subsonic, or OPDS) is configured, the Feeds Service is disabled or has no subscriptions, and the Filesystem Service is disabled or has no folder, mbv SHALL initially open Settings at the Services group's first page (Emby). This routing SHALL NOT create a separate setup wizard or prevent navigation elsewhere in the Client.

#### Scenario: First launch has no content setup
- **WHEN** mbv starts with no enabled, configured Remote Service, no feed subscriptions, and no Filesystem folder
- **THEN** the Client SHALL open directly to the Emby Service's page in Settings
- **THEN** the user SHALL be able to leave that view without configuring a Service

#### Scenario: Existing content setup is present
- **WHEN** mbv starts with at least one enabled, configured Remote Service, an enabled Feeds Service with subscriptions, or an enabled Filesystem Service with a folder
- **THEN** mbv SHALL use its ordinary content-oriented initial navigation

#### Scenario: A configured Service is disabled
- **WHEN** mbv starts with a saved Emby setup whose enabled flag is false and no other enabled Service
- **THEN** the Client SHALL open directly to the Emby Service's page in Settings

#### Scenario: OPDS is the only configured and enabled Service

- **WHEN** mbv starts with an enabled, configured OPDS Service and no other configured Service, feed subscriptions, or Filesystem folder
- **THEN** mbv SHALL use ordinary content-oriented initial navigation rather than forcing Settings open

#### Scenario: Only Filesystem folders are set up
- **WHEN** mbv starts with an enabled Filesystem Service that has one folder and no other Service set up
- **THEN** mbv SHALL use its ordinary content-oriented initial navigation
