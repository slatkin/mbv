# android-tv-service Specification

## Purpose

Runs `mbvd` inside an Android `mediaPlayback` foreground service backed by an in-process `libmpv` host over its Unix IPC socket, so Android TV devices can act as a full mbv Player owner for both local TV playback and remote Clients.

## Related

- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [ADR 0048: Packaged mbvd Takes Service Credentials From Its Queue](../../../docs/adr/0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
- [Remote Service](../../../CONTEXT.md#remote-service)
- [Player owner](../../../CONTEXT.md#player-owner)
- [mbvd](../../../CONTEXT.md#mbvd)
- [Client](../../../CONTEXT.md#client)
- [ctrl-protocol](../ctrl-protocol/spec.md)
- [packaged-daemon-service-runtime](../packaged-daemon-service-runtime/spec.md)
- [android-tv-client](../android-tv-client/spec.md)
- [21 A held Owner lock is the only authority to signal a PID](../../../docs/invariants/21-signal-only-a-held-owner-lock.md)

## Requirements

### Requirement: Android service hosts one Player owner and one in-process libmpv instance

The Android TV app SHALL run `mbvd` inside a `mediaPlayback` foreground service that owns the single in-process `libmpv` instance and serves its IPC socket to `mbvd`.

#### Scenario: Service starts and serves ctrl listeners

- **WHEN** the Android foreground service starts
- **THEN** it SHALL initialize the in-process `libmpv` instance with a Unix IPC socket in app-private storage
- **AND** it SHALL start the `mbvd` runtime connected to that IPC socket and listening for both local and remote TCP `ctrl` Clients
- **AND** it SHALL report the daemon started only after the daemon has reached its running state

#### Scenario: Service stops in order

- **WHEN** the Android foreground service is destroyed
- **THEN** it SHALL stop and join the embedded `mbvd` daemon before destroying the `libmpv` instance

#### Scenario: Remote desktop Client controls the Android TV service

- **WHEN** a remote `mbv` Client connects to the Android TV service's TCP `ctrl` endpoint
- **THEN** the service SHALL accept queue and playback commands as a standard `mbvd` Player owner and play them through the in-process `libmpv` instance

### Requirement: Android system CA certificates are available to both libmpv and Rust HTTP clients

The Android foreground service SHALL export the device's trusted system CA store into a PEM bundle inside app-private storage before starting `libmpv` and `mbvd`, so HTTPS media streams and Service API calls verify certificates against the device's trust store.

#### Scenario: Playing an HTTPS media stream

- **WHEN** the Player owner loads an HTTPS media URL from Emby, Audiobookshelf, Subsonic, or a Feed
- **THEN** `libmpv` SHALL verify the server certificate using the exported Android system CA bundle rather than failing due to a missing default CA file

#### Scenario: Contacting an HTTPS Remote Service API

- **WHEN** `mbvd` or the shared Rust bridge sends an HTTPS request to a configured Remote Service
- **THEN** the HTTP client SHALL verify the server certificate using the exported Android system CA bundle

### Requirement: Video surface attach and detach preserves background audio

The Android foreground service SHALL accept a video surface from a bound Activity and keep audio playback advancing when the surface is detached. It SHALL start with video output disabled and enable it only while a surface is attached.

#### Scenario: Activity binds and provides a video surface

- **WHEN** the Android TV Client Activity supplies a valid surface to the bound service
- **THEN** the service SHALL attach the surface to `libmpv` and enable video output so active or subsequent video items render on screen

#### Scenario: Service starts with no surface

- **WHEN** the service starts from boot or another source before any Activity attaches a surface
- **THEN** `libmpv` SHALL keep video output disabled while audio playback and `ctrl` responsiveness continue

#### Scenario: User leaves the Activity during playback

- **WHEN** the Activity's surface is destroyed while media is playing
- **THEN** the service SHALL detach the surface from `libmpv` and disable video output
- **AND** audio playback and `ctrl` responsiveness SHALL continue in the foreground service

#### Scenario: User returns to the Activity during playback

- **WHEN** the Activity recreates its surface while playback is still active
- **THEN** the service SHALL re-attach the surface and re-enable video output without interrupting playback position

### Requirement: Android MediaSession reflects playback state and handles remote media keys

The Android foreground service SHALL publish playback state and active track metadata through an Android `MediaSession` and route remote transport keys (play, pause, stop, next, previous, seek) through the Player owner. When no item is active, the session SHALL publish a stopped or none state rather than a paused playback state.

#### Scenario: Remote control media key arrives

- **WHEN** the user presses a hardware media key (play/pause, next, or previous) on the TV remote while the service is active
- **THEN** the service SHALL forward the corresponding playback command to `mbvd` rather than mutating `libmpv` directly

#### Scenario: Service is idle

- **WHEN** `libmpv` reports `idle-active`
- **THEN** the `MediaSession` SHALL publish `STATE_STOPPED` or `STATE_NONE`

### Requirement: Boot startup degrades cleanly across Android OS versions

The Android TV app SHALL register a `BOOT_COMPLETED` receiver that attempts to start the foreground service, and SHALL handle platform foreground-service start restrictions without crashing the app process.

#### Scenario: Boot on Android 11 through 14

- **WHEN** the device finishes booting on an Android version that permits `mediaPlayback` foreground services from `BOOT_COMPLETED`
- **THEN** the receiver SHALL start the foreground service and bring `mbvd` online without user interaction

#### Scenario: Boot on Android 16 or later with foreground-service restriction

- **WHEN** the operating system rejects starting a `mediaPlayback` foreground service from `BOOT_COMPLETED`
- **THEN** the app SHALL catch the platform restriction exception, log the refusal, and wait to start the service when the user next opens the app
