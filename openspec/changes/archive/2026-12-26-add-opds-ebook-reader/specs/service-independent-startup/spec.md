# Spec Delta: service-independent-startup

## MODIFIED Requirements

### Requirement: Client start is independent of Remote Services
mbv SHALL open its window without requiring Emby, Audiobookshelf, Subsonic, or OPDS to be configured, authenticated, or reachable. Remote Service failure SHALL NOT terminate startup or redirect the user to a pre-application login form.

#### Scenario: No Remote Service is configured
- **WHEN** mbv starts without a configured Emby or Audiobookshelf Service
- **THEN** the Client SHALL open normally
- **THEN** feed setup, browsing, and playback SHALL remain available

#### Scenario: Emby is unreachable
- **WHEN** mbv starts with a configured Emby Service whose server cannot be reached
- **THEN** the Client SHALL remain open
- **THEN** Emby SHALL enter Unavailable without clearing its Service credential

#### Scenario: Emby rejects its credential
- **WHEN** mbv starts with a configured Emby Service whose server rejects its credential
- **THEN** the Client SHALL remain open
- **THEN** Emby SHALL enter Needs authentication

#### Scenario: Destination Latest is available with only Audiobookshelf or Feeds configured
- **WHEN** mbv starts with an Audiobookshelf Service, feed subscriptions, or both, and no Emby Service configured
- **THEN** the Audiobookshelf podcast tab's `Latest` pill and the Feeds tab's `Latest` pill SHALL show their available data without an Emby-related error and without requiring an Emby Service to become available
- **THEN** the Home tab SHALL show Continue Watching, which MAY remain empty since it stays Emby-only

#### Scenario: OPDS is unreachable at start
- **WHEN** mbv starts with a configured OPDS Service whose server cannot be reached
- **THEN** the Client SHALL remain open
- **THEN** OPDS SHALL enter Unavailable without clearing its Service credential

### Requirement: Empty setup opens Services settings
When no enabled Remote Service (Emby, Audiobookshelf, Subsonic, or OPDS) is configured and the Feeds Service is disabled or has no subscriptions, mbv SHALL initially open Settings at the Services group's first page (Emby). This routing SHALL NOT create a separate setup wizard or prevent navigation elsewhere in the Client.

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

#### Scenario: OPDS is the only configured and enabled Service
- **WHEN** mbv starts with an enabled, configured OPDS Service and no other configured Service or feed subscriptions
- **THEN** mbv SHALL use ordinary content-oriented initial navigation rather than forcing Settings open
