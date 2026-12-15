# android-tv-client Specification

## Purpose

Provides **"mbvd for Android"** — a native Android TV receiver application that hosts the in-process `mbvd` Player owner, presents an idle receiver status screen, manages the canonical Queue, renders full-screen video and audio playback, and configures Emby discovery through Settings or a temporary LAN web setup page.

## Requirements

### Requirement: Android TV receiver launches as a Leanback D-pad application

The Android TV app SHALL declare a Leanback launcher Activity labeled `mbvd`, usable entirely with D-pad navigation (up, down, left, right, select, back) and no touchscreen dependency.

#### Scenario: Navigating top-level destinations with a TV remote

- **WHEN** the user opens the app on Android TV and moves focus with the D-pad
- **THEN** the app SHALL land on Now Playing and allow reaching Now Playing, Queue, and Settings destinations without touch input

#### Scenario: Idle receiver landing screen

- **WHEN** the app is on Now Playing with no active playback
- **THEN** the screen SHALL display `mbvd` receiver status, the LAN `ctrl` listen address, Emby configuration status, and a focusable Settings / Web setup button reachable by D-pad without summoning the playback transport overlay

### Requirement: Receiver reflects and edits the canonical Queue through the Player owner

The Android TV app SHALL subscribe to `mbvd`'s `ctrl` state and send all playback and queue mutations (play, pause, seek, skip, play slot, remove, reorder, clear) to `mbvd` rather than maintaining a parallel queue.

#### Scenario: Queue changes from a remote desktop Client

- **WHEN** a remote desktop `mbv` Client replaces or mutates the Queue on the Android TV's `mbvd`
- **THEN** the Android TV app's Queue and Now Playing views SHALL update to reflect the authoritative `mbvd` Queue state

#### Scenario: Remote playback starts while viewing another destination

- **WHEN** playback transitions from inactive to active while the user is on Queue or Settings
- **THEN** the app SHALL automatically switch to Now Playing so full-screen playback takes over the TV immediately

### Requirement: Full-screen video playback and transport overlay

When a video item is active, the Android TV app SHALL present the bound video surface full-screen and provide a D-pad-accessible transport overlay for play/pause, seek, skip, track switching, and returning to the previous destination.

#### Scenario: Video playback starts

- **WHEN** `mbvd` begins playing a video item while the Activity is in the foreground
- **THEN** the app SHALL display the bound video surface full-screen and allow the user to summon and dismiss playback transport controls with the D-pad

#### Scenario: Navigating back from video playback

- **WHEN** the user presses Back while watching video
- **THEN** the app SHALL dismiss the track picker if open, then dismiss the transport overlay if visible, or return to the previous destination while playback continues according to the Player owner state

### Requirement: Settings screen manages Emby discovery and exposes remote ctrl connection details

The Android TV app SHALL provide a Settings destination where the user can configure or remove Emby credentials via the Rust bridge or a temporary LAN web setup server, and view the local `mbvd` TCP `ctrl` listen address so remote desktop Clients can attach.

#### Scenario: Saving Emby configuration

- **WHEN** the user enters valid Emby server URL, username, and password in Settings or on the LAN web setup page and saves
- **THEN** the app SHALL persist the Emby configuration through `mbv-config` via the Rust bridge so desktop `mbv` can discover this `mbvd` receiver, while Audiobookshelf, Subsonic, and Feeds credentials ride along automatically when queued from desktop `mbv`
