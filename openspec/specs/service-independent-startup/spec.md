# service-independent-startup Specification

## Purpose
Defines application entry and Remote Service initialization without making any Service credential or network dependency a prerequisite for using mbv.

## Related

- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [Remote Service](../../../CONTEXT.md#remote-service)
- [Service state](../../../CONTEXT.md#service-state)
- [Service credential](../../../CONTEXT.md#service-credential)
- [Feeds Service / Feeds tab](../../../CONTEXT.md#feeds-service--feeds-tab)
- [Home view](../../../CONTEXT.md#home-view)
- [Destination Latest mode](../../../CONTEXT.md#destination-latest-mode)
- [Filesystem Service](../../../CONTEXT.md#filesystem-service)
- [service-management](../service-management/spec.md)
- [service-enablement](../service-enablement/spec.md)
- [destination-latest-modes](../destination-latest-modes/spec.md)
- [opds-service](../opds-service/spec.md)
- [filesystem-service](../filesystem-service/spec.md)

## Requirements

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

### Requirement: Remote Services initialize after the Client starts
mbv SHALL begin each configured Remote Service's connection independently after the Client has started. One Service's connection attempt or failure SHALL NOT delay another Service or the Feeds Service.

#### Scenario: Emby connects successfully
- **WHEN** the Client has started with a configured and valid Emby Service
- **THEN** Emby SHALL transition through Connecting to Ready
- **THEN** its existing library and playback features SHALL become available

#### Scenario: One Remote Service is unavailable
- **WHEN** one configured Remote Service cannot connect
- **THEN** other Services SHALL continue initializing and operating independently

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

### Requirement: Local feed-entry state cannot gate startup or playback

Feed-entry playback state SHALL be stored locally and SHALL NOT be required for startup, browsing, or playback. Absence, unreadability, or unparseability of the local feed-state file SHALL NOT produce a startup failure, block feed browsing, or block playback; the client SHALL continue with unplayed, zero-position entries. mbv SHALL NOT require an account or a database service for feed-entry state.

#### Scenario: Feed-only client starts with no state file

- **WHEN** mbv starts with feed subscriptions and no Emby setup and no feed-entry-state file exists
- **THEN** it SHALL treat every entry as unplayed with zero position
- **THEN** it SHALL remain fully usable for browsing and playback

#### Scenario: Local feed-entry state cannot be read

- **WHEN** the feed-entry-state file is unreadable or invalid
- **THEN** startup and playback SHALL continue
- **THEN** the failure SHALL be recorded without presenting the Feeds tab as unavailable
