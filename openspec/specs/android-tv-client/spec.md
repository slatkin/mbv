# android-tv-client Specification

## Purpose

Provides **"mbvd for Android"** — a native Android TV receiver application that hosts the in-process `mbvd` Player owner, presents an idle receiver status screen, manages the canonical Queue, renders full-screen video and audio playback, and configures Emby discovery through Settings or a temporary LAN web setup page.

## Related

- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [ADR 0048: Packaged mbvd Takes Service Credentials From Its Queue](../../../docs/adr/0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
- [ADR 0049: Packaged mbvd Keeps Its Own Emby Setup](../../../docs/adr/0049-packaged-mbvd-keeps-its-own-emby-setup.md)
- [Remote Service](../../../CONTEXT.md#remote-service)
- [Service setup](../../../CONTEXT.md#service-setup)
- [Player owner](../../../CONTEXT.md#player-owner)
- [mbvd](../../../CONTEXT.md#mbvd)
- [Client](../../../CONTEXT.md#client)
- [Snapclient process](../../../CONTEXT.md#snapclient-process)
- [android-snapclient](../android-snapclient/spec.md)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [packaged-daemon-service-runtime](../packaged-daemon-service-runtime/spec.md)
- [mbvd-service-administration](../mbvd-service-administration/spec.md)
- [unified-playback-queue](../unified-playback-queue/spec.md)
- [android-tv-service](../android-tv-service/spec.md)
- [21 A held Owner lock is the only authority to signal a PID](../../../docs/invariants/21-signal-only-a-held-owner-lock.md)
- [39 Queue credentials stay in packaged memory](../../../docs/invariants/39-queue-credentials-stay-in-packaged-memory.md)

## Requirements

### Requirement: Android TV receiver launches as a Leanback D-pad application

The Android TV app SHALL declare a Leanback launcher Activity labeled `mbvd`, usable entirely with D-pad navigation (up, down, left, right, select, back) and no touchscreen dependency.

#### Scenario: Navigating top-level destinations with a TV remote

- **WHEN** the user opens the app on Android TV and moves focus with the D-pad
- **THEN** the app SHALL land on Now Playing and allow reaching Now Playing, Queue, and Settings destinations without touch input

#### Scenario: Idle receiver landing screen

- **WHEN** the app is on Now Playing with no active playback
- **THEN** the screen SHALL display `mbvd` receiver status, the LAN `ctrl` listen address, Emby configuration status, the snapclient connection status, and a focusable Settings / Web setup button reachable by D-pad without summoning any playback controls

### Requirement: Receiver reflects and edits the canonical Queue through the Player owner

The Android TV app SHALL subscribe to `mbvd`'s `ctrl` state and send all queue and playback mutations that it exposes (play slot, remove, clear, and MediaSession transport intents) to `mbvd` rather than maintaining a parallel queue. A remote desktop Client can perform the remaining queue mutations, including reorder, and the TV app reflects the authoritative state.

#### Scenario: Queue changes from a remote desktop Client

- **WHEN** a remote desktop `mbv` Client replaces, reorders, or mutates the Queue on the Android TV's `mbvd`
- **THEN** the Android TV app's Queue and Now Playing views SHALL update to reflect the authoritative `mbvd` Queue state

#### Scenario: Remote playback starts while viewing another destination

- **WHEN** playback transitions from inactive to active while the user is on Queue or Settings
- **THEN** the app SHALL automatically switch to Now Playing so full-screen playback takes over the TV immediately

### Requirement: Full-screen video and audio artwork playback without on-screen controls

While playback is active, the Android TV app SHALL present the active bound video surface full-screen, or audio artwork for an audio-only item, and SHALL NOT render a transport overlay, metadata, track picker, or on-screen transport controls. Hardware media keys and remote `ctrl` Clients control the Player owner.

#### Scenario: Video playback starts

- **WHEN** `mbvd` begins playing a video item while the Activity is in the foreground
- **THEN** the app SHALL display the bound video surface full-screen with no transport overlay or other on-screen controls

#### Scenario: D-pad input during playback

- **WHEN** the user presses D-pad keys while playback is active
- **THEN** the app SHALL NOT summon playback controls, metadata, a track picker, or a hidden navigation shell

#### Scenario: Navigating back from playback

- **WHEN** the user presses Back while watching playback
- **THEN** the app SHALL NOT intercept Back to open or dismiss playback controls, and playback SHALL continue according to the Player owner's state

### Requirement: Receiver display sleeps after inactivity and wakes on remote input

The Android TV app SHALL fade its entire display out until nothing is visible
after a fixed interval with no remote input, and SHALL restore the display on
the next remote input. The interval and the fade SHALL be fixed constants that
no setting or web setup surface exposes. Display sleep SHALL NOT alter playback
state.

#### Scenario: Idle receiver display sleeps and wakes

- **GIVEN** the receiver shows the idle shell with no active playback
- **WHEN** no remote input arrives for the display-sleep interval
- **THEN** the entire display fades out until nothing is visible
- **AND** the next remote input restores the display

#### Scenario: Display sleep while a snapclient stream plays

- **GIVEN** the receiver shows the idle shell and the snapclient process is connected to a Snapserver
- **WHEN** no remote input arrives for the display-sleep interval
- **THEN** the entire display fades out until nothing is visible
- **AND** the snapclient stream keeps playing

#### Scenario: Display sleep during audio-only playback

- **GIVEN** the receiver shows the full-screen render of an audio-only item
- **WHEN** no remote input arrives for the display-sleep interval
- **THEN** the entire display fades out until nothing is visible
- **AND** the audio item keeps playing

#### Scenario: Real video never sleeps

- **GIVEN** the receiver shows the bound video surface of a playing item
- **WHEN** no remote input arrives for longer than the display-sleep interval
- **THEN** the display stays visible and the video is never hidden

#### Scenario: Remote input restarts the interval

- **GIVEN** the display has faded out
- **WHEN** a remote input arrives
- **THEN** the display returns immediately
- **AND** the interval starts again from that input

### Requirement: Settings screen manages Emby discovery and exposes remote ctrl connection details

The Android TV app SHALL provide a Settings destination where the user can configure or remove Emby credentials via the Rust bridge or a temporary LAN web setup server, and view the local `mbvd` TCP `ctrl` listen address so remote desktop Clients can attach.

#### Scenario: Saving Emby configuration

- **WHEN** the user enters valid Emby server URL, username, and password in Settings or on the LAN web setup page and saves
- **THEN** the app SHALL persist the Emby configuration through `mbv-config` via the Rust bridge so desktop `mbv` can discover this `mbvd` receiver, while Audiobookshelf, Subsonic, and Feeds credentials ride along automatically when queued from desktop `mbv`

#### Scenario: Removing Emby configuration

- **WHEN** the user removes the Emby configuration in Settings or on the LAN web setup page
- **THEN** the app SHALL delete the stored Emby setup and secret and SHALL signal the running `mbvd` daemon so it drops its Emby runtime and credentials without a restart

#### Scenario: LAN web setup requires the TV session

- **WHEN** the user opens the temporary LAN web setup page from another device
- **THEN** the page SHALL require the session token shown on the TV, validate the request Host and Origin, and require JSON content for mutations so another web page on the LAN cannot read or change the Emby setup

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
