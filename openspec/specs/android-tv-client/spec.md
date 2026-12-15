# android-tv-client Specification

## Purpose

Provides a native Android TV Client with D-pad navigation that attaches to the in-process `mbvd` service, browses configured Services through the shared Rust bridge, manages the canonical Queue, and renders full-screen video.

## Requirements

### Requirement: Android TV Client launches as a Leanback D-pad application

The Android TV app SHALL declare a Leanback launcher Activity usable entirely with D-pad navigation (up, down, left, right, select, back) and no touchscreen dependency.

#### Scenario: Navigating top-level destinations with a TV remote

- **WHEN** the user opens the app on Android TV and moves focus with the D-pad
- **THEN** the user SHALL be able to reach Library, Queue, Now Playing, and Settings destinations without touch input

### Requirement: Client browses configured Services through the shared Rust bridge

The Android TV Client SHALL browse Emby, Audiobookshelf, Subsonic, and Feeds through the shared Rust `mbv-android` bridge using the app's persisted mbv configuration, without duplicating Service HTTP protocol implementations in Kotlin.

#### Scenario: Browsing a configured Remote Service

- **WHEN** the user opens a configured Service in the Library destination
- **THEN** the Client SHALL fetch and display that Service's collections and items through the Rust bridge and allow playing or enqueueing any selected item into the canonical Queue

#### Scenario: Launching with no Remote Services configured

- **WHEN** the user opens the app before any Remote Service is configured
- **THEN** the Client SHALL remain usable, direct the user to Settings to configure Services, and still display any local Queue or Feed state from `mbvd`

### Requirement: Client reflects and edits the canonical Queue through the Player owner

The Android TV Client SHALL subscribe to `mbvd`'s `ctrl` state and send all playback and queue mutations (play, pause, seek, skip, enqueue, play next, remove, reorder, clear) to `mbvd` rather than maintaining a parallel queue.

#### Scenario: Queue changes from a remote desktop Client

- **WHEN** a remote desktop `mbv` Client replaces or mutates the Queue on the Android TV's `mbvd`
- **THEN** the Android TV Client's Queue and Now Playing views SHALL update to reflect the authoritative `mbvd` Queue state

#### Scenario: Playing an item from Library

- **WHEN** the user selects an item to play from Library
- **THEN** the Client SHALL submit the item to `mbvd` through the `ctrl` protocol and transition to active playback without bypassing owner admission

### Requirement: Full-screen video playback and transport overlay

When a video item is active, the Android TV Client SHALL present the bound video surface full-screen and provide a D-pad-accessible transport overlay for play/pause, seek, track switching, and returning to browse.

#### Scenario: Video playback starts

- **WHEN** `mbvd` begins playing a video item while the Client Activity is in the foreground
- **THEN** the Client SHALL display the bound video surface full-screen and allow the user to summon and dismiss playback transport controls with the D-pad

#### Scenario: Navigating back from video playback

- **WHEN** the user presses Back while watching video
- **THEN** the Client SHALL dismiss the transport overlay if visible, or return to the previous browse destination while playback continues according to the Player owner state

### Requirement: Settings screen manages Services and exposes remote ctrl connection details

The Android TV Client SHALL provide a Settings destination where the user can configure or remove Remote Services (Emby, Audiobookshelf, Subsonic, Feeds) and view the local `mbvd` TCP `ctrl` listen address so remote desktop Clients can attach.

#### Scenario: Saving a Remote Service configuration

- **WHEN** the user enters valid connection credentials for a Service in Settings and saves
- **THEN** the Client SHALL persist the configuration through `mbv-config` via the Rust bridge and make the Service immediately available for browsing and playback
