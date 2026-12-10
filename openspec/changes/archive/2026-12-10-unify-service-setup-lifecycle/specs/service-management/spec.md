# Spec Delta

## ADDED Requirements

### Requirement: A committed setup starts the Service as a launch does

When a Remote Service setup commits (a first setup, a repair, or a replacement), mbv SHALL run the same startup step for that Service that a launch runs for a saved setup. No work SHALL happen only at launch. After the commit the Service SHALL show the same content that a restart would show, with no restart.

#### Scenario: A first setup needs no restart

- **GIVEN** a Remote Service is Not configured
- **WHEN** the user saves a setup that validates
- **THEN** the Service runs its startup step and its libraries appear with no restart

#### Scenario: A replacement needs no restart

- **GIVEN** a Remote Service is Ready with a saved setup
- **WHEN** the user confirms a replacement with a different server
- **THEN** the Service runs its startup step for the new server and shows the new server's libraries with no restart

#### Scenario: A repair needs no restart

- **GIVEN** a Remote Service is in Needs authentication
- **WHEN** the user saves a new credential that validates
- **THEN** the Service runs its startup step and becomes Ready with no restart

## MODIFIED Requirements

### Requirement: Service replacement and removal clear owned state
Any change of a Remote Service's server URL SHALL be a confirmed Service replacement, and mbv SHALL NOT keep or resume state that came from the previous server. Replacing or removing a Service SHALL delete its credential and clear its queued and persisted item state, library positions, routes, and caches; removal SHALL return it to Not configured. User settings that name no item of the previous server SHALL be kept.

#### Scenario: User replaces the Emby server
- **WHEN** the user confirms setup of a different Emby server
- **THEN** mbv SHALL clear local state belonging to the previous Emby server
- **THEN** native IDs from the previous server SHALL NOT be resolved against the replacement server

#### Scenario: A new address of the same server is a replacement
- **GIVEN** a Remote Service has a saved setup
- **WHEN** the user saves a setup whose server URL differs only in its host name
- **THEN** mbv SHALL ask to confirm a replacement
- **THEN** a confirmed replacement SHALL clear all state that came from the previous server

#### Scenario: A removal keeps the user's settings
- **GIVEN** the user set the Subsonic library layout to groups, then albums
- **WHEN** the user removes Subsonic and saves a new setup
- **THEN** the new setup shows the groups, then albums layout

#### Scenario: User removes Emby
- **WHEN** the user confirms Emby Service removal
- **THEN** mbv SHALL delete the Emby setup and credential
- **THEN** it SHALL clear Emby-owned local state and show Emby as Not configured
- **THEN** the TUI and Feeds Service SHALL remain usable
