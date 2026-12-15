# Proposal

## Why

The Android TV feasibility spike (`add-android-tv-spike`) passed all four probes on an Nvidia Shield TV (Android 11 / API 30): `dev.jdtech.mpv:libmpv:1.1.0` renders hardware-decoded video (`vo=gpu`, `hwdec=mediacodec`), serves `--input-ipc-server` over a Unix domain socket (`mpv v0.42.0`), keeps audio playing in the background when the surface detaches (`vid=no`) and re-attaches cleanly (`vid=auto`), and starts via `BOOT_COMPLETED`. With feasibility proven, mbv can ship a real Android TV app that runs `mbvd` as a foreground service and provides a native D-pad GUI Client on the TV, while also allowing desktop `mbv` Clients to control the TV over TCP `ctrl`.

## What Changes

- Add a Rust `cdylib` crate `crates/mbv-android/` (a workspace member outside `default-members`, built for `aarch64-linux-android`) that exposes:
  - `mbvd` runtime startup/shutdown in-process (connecting `mbv-player` to the in-process `libmpv` Unix IPC socket instead of spawning an `mpv` child process).
  - Thin JNI entry points over existing Rust provider crates (`mbv-emby`, `mbv-audiobookshelf`, `mbv-subsonic`, `mbv-feed`, `mbv-config`) so the Android TV Client reuses mbv's Service clients and configuration without reimplementing them in Kotlin.
- Add `RunHost::InProcess` (and an external-socket start seam) in `crates/mbv-player` so `mbv-daemon` can drive an already-running in-process `libmpv` over its IPC socket without spawning a child process or sending `quit` when a playback run ends.
- Add a top-level `android/` Gradle project (outside the Cargo workspace) that packages `libmbv_android.so` and `dev.jdtech.mpv:libmpv:1.1.0` into a local sideload Android TV APK (`io.github.slatkin.mbv`):
  - **`MpvService`** (Phase 1, #1103): `mediaPlayback` foreground service owning the single `MPVLib` instance, exporting Android's system CA store (`AndroidCAStore`) to a PEM bundle for both libmpv (`--tls-ca-file`) and Rust OpenSSL (`SSL_CERT_FILE`), starting `mbvd` on its TCP `ctrl` listener, managing `MediaSession` and surface attach/detach (`vid=auto` / `vid=no`), and handling `BOOT_COMPLETED` resiliently across Android 11–14 and Android TV 16+.
  - **Compose for TV Client** (Phase 2, #1101): Jetpack Compose for TV (`androidx.tv:tv-material`) `MainActivity` with D-pad navigation across Services (Emby, Audiobookshelf, Subsonic, Feeds), canonical Queue management, full-screen video `SurfaceView` playback with transport overlay, and Settings (Service setup + `mbvd` TCP `ctrl` info).
- Add a `make android-apk` target that cross-compiles `mbv-android` for `aarch64-linux-android` and assembles the Android TV APK.
- Local/personal sideload APK only for this change: public GPL-3.0-or-later APK distribution, store listings, and CI release uploads remain out of scope (tracked in #1106).

## Capabilities

### New Capabilities

- `android-tv-service`: Running `mbvd` inside an Android `mediaPlayback` foreground service backed by in-process `libmpv` over its Unix IPC socket, with Android CA bundle wiring, surface hand-off, `MediaSession`, and boot-start resilience.
- `android-tv-client`: Jetpack Compose for TV Client attached to the in-process `mbvd` service, browsing configured Services through the shared Rust `mbv-android` bridge, displaying the canonical Queue, and rendering full-screen video with D-pad and remote media-key control.

### Modified Capabilities

- `mpv-process-isolation`: Scope child-process isolation to desktop/Linux hosts and specify the Android in-process `libmpv` IPC host behavior (connecting to an existing IPC socket and stopping playback without quitting the host when a run ends).

## Impact

- New workspace crate `crates/mbv-android/` (excluded from `default-members`; adds `jni = "0.22.5"`).
- Small, targeted additions to `crates/mbv-player/` (`RunHost::InProcess` / external IPC socket spawner) and `crates/mbv-daemon/` (startup option for an external mpv IPC socket and Android runtime paths).
- New `android/` Gradle project (AGP 9.5.3, Gradle 9.9.3, Kotlin 2.4.21, Jetpack Compose BOM 2026.12.00, Compose for TV `androidx.tv:tv-material:1.1.0`, Coil 3.7.0, `dev.jdtech.mpv:libmpv:1.1.0`, NDK 27.0.12077973).
- `Makefile`: `android-apk` target (not part of `checks`, `test`, or `release`).
- `AGENTS.md`: workspace structure notes for `crates/mbv-android/` and `android/`.
- Tracks GitHub roadmap #1106 (implements #1103 and #1101).
