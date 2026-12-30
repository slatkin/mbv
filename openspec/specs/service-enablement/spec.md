# service-enablement Specification

## Purpose

Gives each singleton Service (Emby, Audiobookshelf, Feeds, Snapcast) a persisted enabled state that gates whether mbv starts and connects it, surfaced as an Enable toggle on the Service's own Settings page.

## Related

- [Service](../../../CONTEXT.md#service)
- [Remote Service](../../../CONTEXT.md#remote-service)
- [Service state](../../../CONTEXT.md#service-state)
- [Snapcast Service](../../../CONTEXT.md#snapcast-service)
- [Play here](../../../CONTEXT.md#play-here)
- [Snapclient](../../../CONTEXT.md#snapclient)
- [Feeds Service / Feeds tab](../../../CONTEXT.md#feeds-service--feeds-tab)
- [Filesystem Service](../../../CONTEXT.md#filesystem-service)
- [service-management](../service-management/spec.md)
- [service-independent-startup](../service-independent-startup/spec.md)
- [snapcast-service](../snapcast-service/spec.md)
- [snapcast-snapclient](../snapcast-snapclient/spec.md)
- [38 A repeated GUI shape has one mechanics owner](../../../docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md)
- [opds-service](../opds-service/spec.md)
- [filesystem-service](../filesystem-service/spec.md)

## Requirements

### Requirement: Each Service has a persisted enabled flag

Every Service SHALL have an enabled flag persisted in the `[services]` table of the configuration (`emby`, `audiobookshelf`, `subsonic`, `filesystem`, `opds`, `feeds`, `snapcast`). An absent table or absent key SHALL mean enabled, so existing configurations keep every Service enabled without migration.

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

### Requirement: A disabled Service is not started or connected

A disabled Service SHALL NOT be started at Client start, SHALL NOT connect to its server, SHALL NOT load its content, and its Service state SHALL be Disabled. Its saved setup, credential, and subscriptions SHALL be kept unchanged.

#### Scenario: Disabled Remote Service at start

- **GIVEN** the Emby Service has a saved setup but its enabled flag is false
- **WHEN** the Client starts
- **THEN** no Emby connection attempt SHALL be made
- **THEN** the Emby Service state SHALL be Disabled

#### Scenario: Disabled Snapcast at start

- **GIVEN** Snapcast has a saved setup with play-here on, but its enabled flag is false
- **WHEN** the Client starts
- **THEN** no Snapcast worker SHALL run and no local Snapclient SHALL be launched

#### Scenario: Disabled Feeds at start

- **GIVEN** feed subscriptions exist but the Feeds enabled flag is false
- **WHEN** the Client starts
- **THEN** no feed fetch SHALL be started and the Feeds Service state SHALL be Disabled

#### Scenario: Disabled Filesystem at start

- **GIVEN** Filesystem folders are added but the Filesystem enabled flag is false
- **WHEN** the Client starts
- **THEN** no folder SHALL be read, no Filesystem tab SHALL show, and the Filesystem Service state SHALL be Disabled
- **THEN** the folder list SHALL be kept unchanged

### Requirement: The Enable toggle changes the Service's runtime state at once

Toggling a Service's Enable control on its Settings page SHALL take effect immediately: disabling SHALL stop the Service's running connection and worker (and the local Snapclient for Snapcast, and the share listener for Filesystem), enabling SHALL start it again from its saved setup.

#### Scenario: Disabling a ready Service

- **GIVEN** the Emby Service is Ready
- **WHEN** the user turns its Enable toggle off on the Emby page
- **THEN** the Emby connection SHALL close and the Service state SHALL become Disabled
- **THEN** the saved Emby setup and credential SHALL remain

#### Scenario: Re-enabling a disabled Service

- **GIVEN** the Audiobookshelf Service is Disabled with a saved setup
- **WHEN** the user turns its Enable toggle on on the Audiobookshelf page
- **THEN** the Audiobookshelf connection SHALL start from the saved setup
- **THEN** the Service state SHALL leave Disabled

#### Scenario: Disabling Filesystem while tracks are shared

- **GIVEN** the Owner shares Filesystem tracks to a peer
- **WHEN** the user turns the Filesystem Enable toggle off
- **THEN** the share listener SHALL close and every share token SHALL end
- **THEN** the Filesystem tabs SHALL go away and the folder list SHALL remain

### Requirement: The enabled flag gates the Service page's settings

On a Service's own Settings page, the host/connection settings — for Feeds, the subscription management, and for Filesystem, the folder list and the Library layout pick — SHALL be active only while the Service is enabled; while disabled they SHALL paint inactive and SHALL NOT accept edits or submissions. The page's Enable toggle SHALL stay active while the Service is disabled, so the page is where the Service is turned back on.

#### Scenario: Disabled Service page

- **GIVEN** the Snapcast Service is disabled
- **WHEN** the user opens the Snapcast page
- **THEN** the host and port settings SHALL paint inactive
- **THEN** submitting them SHALL change nothing
- **THEN** the page's Enable toggle SHALL stay active

#### Scenario: Disabled Feeds page

- **GIVEN** the Feeds Service is disabled
- **WHEN** the user opens the Feeds page
- **THEN** the subscription management SHALL paint inactive
- **THEN** adding or removing a subscription SHALL change nothing
- **THEN** the page's Enable toggle SHALL stay active

#### Scenario: Disabled Filesystem page

- **GIVEN** the Filesystem Service is disabled
- **WHEN** the user opens the Filesystem page
- **THEN** the folder list, Add, Remove, and the Library layout pick SHALL paint inactive and SHALL change nothing
- **THEN** the page's Enable toggle SHALL stay active
