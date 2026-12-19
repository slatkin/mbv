# Spec Delta

## MODIFIED Requirements

### Requirement: Android TV receiver launches as a Leanback D-pad application

The Android TV app SHALL declare a Leanback launcher Activity labeled `mbvd`, usable entirely with D-pad navigation (up, down, left, right, select, back) and no touchscreen dependency.

#### Scenario: Navigating top-level destinations with a TV remote

- **WHEN** the user opens the app on Android TV and moves focus with the D-pad
- **THEN** the app SHALL land on Now Playing and allow reaching Now Playing, Queue, and Settings destinations without touch input

#### Scenario: Idle receiver landing screen

- **WHEN** the app is on Now Playing with no active playback
- **THEN** the screen SHALL display `mbvd` receiver status, the LAN `ctrl` listen address, Emby configuration status, the snapclient connection status, and a focusable Settings / Web setup button reachable by D-pad without summoning any playback controls

## ADDED Requirements

### Requirement: Settings and LAN web setup manage the Snapcast server

The Settings screen and the LAN web setup page SHALL each let the user save a Snapcast server host and port, clear the saved server, and see the snapclient connection status and the server it uses. A change made on one SHALL show on the other. The web setup page SHALL apply its existing Host, Origin, and JSON content checks to Snapcast reads and changes.

#### Scenario: Saving a Snapcast server on the web setup page

- **WHEN** the user saves a Snapcast server host and port on the LAN web setup page
- **THEN** the app SHALL keep that server across restarts and SHALL connect the snapclient to it
- **AND** the Settings screen SHALL show the saved server

#### Scenario: Clearing the saved Snapcast server

- **WHEN** the user clears the saved Snapcast server in Settings or on the LAN web setup page
- **THEN** the app SHALL use LAN discovery to find a Snapcast server

#### Scenario: Status shows on both setup surfaces

- **WHEN** the snapclient connection status changes while Settings or the LAN web setup page is open
- **THEN** that surface SHALL show the new status and the server the snapclient uses

#### Scenario: Another LAN page tries to change the Snapcast server

- **WHEN** a request with a foreign Host or Origin tries to read or change the Snapcast server
- **THEN** the web setup server SHALL reject the request and SHALL NOT change the saved server

#### Scenario: Status does not show during playback

- **WHEN** playback is active
- **THEN** the app SHALL NOT show the snapclient connection status over the full-screen playback
