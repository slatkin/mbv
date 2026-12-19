# Proposal

## Why

The Android TV device that runs mbvd for Android is also a room speaker in the user's Snapcast system. At the moment a second app (cracklepop) must run on the TV to play Snapcast audio. mbvd for Android already runs all the time as a foreground service that starts at boot. Thus it is the correct host for an always-on Snapcast client. Then one app on the TV does both jobs.

## What Changes

- mbvd for Android runs a Snapcast client (snapclient) as a child process of its foreground service. The snapclient runs whenever the service runs, also after boot. If the process stops, the service starts it again.
- The snapclient is a player only. The app does not control the Snapcast server: no groups, no streams, no volume of other clients, no JSON-RPC control connection.
- The snapclient audio and the mbvd playback audio are independent. Android mixes them. mbvd playback never mutes, pauses, or stops the snapclient, and the snapclient never changes mbvd playback.
- Server selection: the user can save a Snapcast server host and port. When no host is saved, the app finds a Snapcast server on the LAN through Android network service discovery and uses the first server that it finds. A saved host always has priority.
- The temporary LAN web setup page and the TV Settings screen get a Snapcast section. The user can save or clear the server host and port there.
- The app shows the snapclient connection status (connected, connecting, no server) on the idle receiver screen, on the Settings screen, and on the web setup page. It does not show the status during playback.
- The build compiles snapclient from the Snapcast source and packages it in the APK. The code that starts and watches the process comes from cracklepop. The cracklepop control code and UI are not used.

## Capabilities

### New Capabilities

- `android-snapclient`: the always-on snapclient in mbvd for Android: process lifetime, server selection (saved host or discovery), connection status, and its independence from mbvd playback.

### Modified Capabilities

- `android-tv-client`: the idle receiver screen also shows the snapclient connection status. The Settings screen and the LAN web setup page also manage the Snapcast server and show the snapclient connection status.

## Impact

- `android/app`: a new snapclient runner and server discovery in Kotlin, started from `MpvService`. Changes to `SettingsScreen.kt`, `NowPlayingScreen.kt` (idle screen), and `SetupWebServer.kt` (new endpoints and a Snapcast section on the page). The manifest gets the `WAKE_LOCK` permission for the wake lock and the Wi-Fi lock.
- `android/app/build.gradle.kts` and `android/settings.gradle.kts`: a CMake native build of snapclient, prefab AAR dependencies from the `snapcast-deps` release, and legacy packaging of native libraries so the app can run the snapclient executable.
- New third-party source: Snapcast v0.35.0 (client only, GPL-3.0) as a git submodule. Snapcast runs as a separate process and is not linked into mbv code. A distributed APK must offer the snapclient source.
- `Makefile`: the Android APK targets build the native snapclient through Gradle. The build needs CMake from the Android SDK.
- `crates/mbv-android` (Rust) and `mbvd`: no change. The snapclient is not part of the Player owner and not an output projection.
- `CONTEXT.md`: a new term for the snapclient in mbvd for Android.
