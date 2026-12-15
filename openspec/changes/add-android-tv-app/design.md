# Design

## Context

See [proposal.md](proposal.md) for motivation and spike results. Observed facts in this repository and environment that shape the architecture:

- `mbv-daemon` and `mbv-player` are pure synchronous Rust (`libc`, `nix`, `serde_json`, `tracing`, `mbv-*`) with no desktop/GUI/tokio/systemd dependencies.
- `mbv-player` already separates process lifecycle from IPC transport via `Spawner::with_start(StartFn)` and `RunHost` (`crates/mbv-player/src/mpv_session/spawn.rs`). Today `RunHost` has `Child` (spawns and reaps `mpv`) and `Window` (outlives the run; `end_host` sends `quit`).
- `mbv-client-core` and `mbv-gui` pull in Linux-only crates (`mbv-desktop` / `zbus` / `ksni`, `mbv-visualizer` / `pipewire`, `mbv-audio-output`, Blitz / Wayland / `pinwin`), so `mbv-gui` cannot target Android TV.
- `mbv-net` uses `ureq` with `native-tls` and vendored `openssl = "0.10"`, which cross-compiles cleanly with NDK clang when `CC_aarch64_linux_android` and `AR_aarch64_linux_android` are set, and reads `SSL_CERT_FILE` for root CA verification.
- This machine has `/opt/android-sdk` with `platforms/android-37`, `build-tools/36.0.0`, `platform-tools/adb`, `ndk/27.0.12077973`, and JDK 17.
- Live device: Nvidia Shield TV at `192.168.0.106` (Android 11 / API 30). Live runs always require user approval (`AGENTS.md`, Tests 5).

## Goals / Non-Goals

**Goals:**

- Run `mbvd` inside an Android `mediaPlayback` foreground service (`MpvService`) backed by a single in-process `dev.jdtech.mpv:libmpv:1.1.0` instance over its Unix IPC socket (`filesDir/mpv.sock`).
- Reuse all existing Rust Service clients (`mbv-emby`, `mbv-audiobookshelf`, `mbv-subsonic`, `mbv-feed`), `mbv-config`, `mbv-ctrl`, and `mbv-daemon` via a single Rust `cdylib` (`crates/mbv-android` -> `libmbv_android.so`).
- Provide a native Jetpack Compose for TV Client (`MainActivity`) with D-pad navigation for Library browsing, canonical Queue management, full-screen video playback, and Settings.
- Allow existing desktop `mbv` Clients on the LAN to attach to the Android TV's `mbvd` over TCP `ctrl`.

**Non-Goals:**

- Public APK distribution, Play Store packaging, signing keys, CI APK uploads, or GPL-3.0-or-later source-offer packaging (local sideload debug/release APK only; tracked in #1106).
- `vo=mediacodec_embed` or `TYPE_APPLICATION_OVERLAY` service-owned overlay windows (tracked in #1106 under Later items).
- Porting `mbv-gui` (Dioxus Native / Blitz) or `mbv-client-core` to Android.
- Multi-ABI packaging beyond `arm64-v8a` (`aarch64-linux-android`): modern Android TV boxes (including Nvidia Shield TV and Google TV Streamer) are 64-bit ARM.

## Decisions

### D1. Crate and project layout

- **`crates/mbv-android/`**: new Rust workspace member with `crate-type = ["cdylib", "rlib"]` (`rlib` lets unit tests run on the host with `cargo test -p mbv-android`). Excluded from `workspace.default-members` (same pattern as `crates/mbv-gui/`) so default host builds and `make test` do not require the Android target unless explicitly invoked, while `cargo check -p mbv-android` still works on Linux.
- **`android/`**: top-level Kotlin/Gradle project outside the Cargo workspace, with one module `:app` (application id and namespace `io.github.slatkin.mbv`).
- **`Makefile`**: `make android-apk` builds `libmbv_android.so` for `aarch64-linux-android` using NDK `27.0.12077973`, copies it into `android/app/src/main/jniLibs/arm64-v8a/libmbv_android.so` (gitignored), and runs `cd android && ./gradlew --console=plain :app:assembleDebug`. Not added to `checks`, `test`, or `release`.

Alternative: separate repository for Android. Rejected: `mbv-android` shares Rust types and `mbv-daemon`/`mbv-ctrl` directly with the workspace and must stay in lockstep.

### D2. Exact dependency versions (checked 2026-12-15)

**Rust (`crates/mbv-android/Cargo.toml`):**

| Crate | Version | Features | Reason |
|---|---|---|---|
| `jni` | `0.22.5` | default (`invocation` off) | Latest stable on crates.io. Thin JNI boundary between Kotlin and Rust. |

No other new Rust crates. Android logcat output uses a small `tracing_subscriber::Layer` in `crates/mbv-android` calling NDK's `__android_log_write` via `extern "C"` (linked from `-llog` on `target_os = "android"`), avoiding extra logging crates.

**Android (`android/build.gradle.kts` & `android/app/build.gradle.kts`):**

| Item | Version | Reason |
|---|---|---|
| Android Gradle Plugin (`com.android.application`) | `9.5.3` | Latest stable, verified in spike. Built-in Kotlin support (do NOT apply `org.jetbrains.kotlin.android`). |
| Gradle | `9.9.3` | Latest stable, verified in spike. |
| Kotlin & Compose Compiler plugin (`org.jetbrains.kotlin.plugin.compose`) | `2.4.21` | Matches the Kotlin version bundled in AGP `9.5.3` (verified via `./gradlew buildEnvironment`). |
| `compileSdk` / `buildToolsVersion` | `37.2` / `"36.0.0"` | Verified installed in `/opt/android-sdk` and required by AGP `9.5.3`. Bumped from `37` to `37.2`: the pinned latest-stable deps (coil 3.7.0, compose-bom 2026.12.00) are compiled against Android API 37.1+; `platforms;android-37.2` is installed. |
| `minSdk` / `targetSdk` | `26` / `35` | `minSdk 26` matches `dev.jdtech.mpv:libmpv:1.1.0`; `targetSdk 35` aligns with modern FGS rules. |
| NDK | `27.0.12077973` | Installed at `/opt/android-sdk/ndk/27.0.12077973`. Used directly via Cargo `CC`/`AR`/`LINKER` env vars (no `cargo-ndk` needed). |
| `dev.jdtech.mpv:libmpv` | `1.1.0` | Latest stable, verified on Shield TV in spike (bundles mpv 0.42.0, FFmpeg 9.0.2). |
| `androidx.compose:compose-bom` | `2026.12.00` | Latest stable; pins `compose.ui:ui`, `compose.foundation:foundation`, `compose.runtime:runtime`. |
| `androidx.tv:tv-material` | `1.1.0` | Latest stable Jetpack Compose for TV components and D-pad focus surfaces. |
| `androidx.activity:activity-compose` | `1.13.0` | Latest stable Compose `ComponentActivity` host. |
| `androidx.lifecycle:lifecycle-runtime-compose` | `2.11.1` | Latest stable lifecycle-aware state collection in Compose. |
| `io.coil-kt.coil3:coil-compose` & `coil-network-okhttp` | `3.7.0` | Latest stable Compose image loader for Emby/ABS/Subsonic/Feed artwork. |

Platform `android.media.session.MediaSession` is used directly (available since API 21; no `media3-session` dependency needed since `libmpv`, not ExoPlayer, owns playback).

### D3. In-process `libmpv` host in `mbv-player` and `mbv-daemon`

- Add `RunHost::InProcess` to `crates/mbv-player/src/mpv_session/spawn.rs` (alongside `Child` and `Window`).
  - `RunHost::InProcess` holds no child process.
  - `HostKind` gains `HostKind::InProcess` (or reuses an outliving-host classification): an unexpected socket close ends only the run with an error; normal run end calls `command_async("stop", &[])` (NOT `quit`) and drops the `UnixStream`, leaving the service's `libmpv` alive and idle for the next run.
- Add an external-socket startup option (`external_mpv_ipc: Option<PathBuf>`) to `mbv-player`'s `Player` / `Spawner` and `mbv-daemon`'s startup options:
  - When `Some(path)`, `Spawner::with_start` connects directly to `path` via `UnixStream::connect` (with retry) and returns `(RunHost::InProcess, stream)` without calling `Command::new("mpv")` or `PR_SET_PDEATHSIG`.
  - Desktop/Linux callers pass `None`, preserving 100% of existing child-process behavior (`mpv-process-isolation`).

Alternative: replace `mbv-player`'s IPC backend with a JNI command channel. Rejected: the spike proved `libmpv:1.1.0` serves `--input-ipc-server` cleanly over `LocalSocket`/`UnixStream`, so reusing the IPC backend avoids duplicating `mbv-player`'s entire event/property state machine.

### D4. Android CA bundle wiring for both `libmpv` and Rust OpenSSL

The spike revealed that `dev.jdtech.mpv:libmpv:1.1.0`'s bundled curl fails HTTPS with `TLS certificate verification failed` because Android stores system CAs as individual files in `/system/etc/security/cacerts` (and `/apex/com.android.conscrypt/cacerts` on Android 14+) rather than a single PEM file.

- On `MpvService.onCreate()`, before initializing `MPVLib` or `mbvd`, Kotlin exports all X.509 certificates from `KeyStore.getInstance("AndroidCAStore")` into a single PEM file at `filesDir/cacerts.pem` (atomically via temp file + rename).
- `MPVLib` receives `mpv.setOptionString("tls-ca-file", cacertsPath)` before `mpv.init()`, alongside the D4 options verified in the spike (`input-ipc-server=<filesDir>/mpv.sock`, `idle=yes`, `vo=gpu`, `gpu-context=android`, `hwdec=mediacodec`, `ao=audiotrack`).
- `mbv-android`'s JNI init sets `SSL_CERT_FILE=<filesDir>/cacerts.pem` before spawning any Rust threads so `mbv-net`'s vendored OpenSSL verifies HTTPS against the same device trust store.

### D5. Android runtime paths, TCP `ctrl`, and `mbvd` lifecycle

- `MpvService` passes four app-private paths into `MbvBridge.startDaemon(configDir, stateDir, cacheDir, runtimeDir, mpvSocketPath, caBundlePath)`:
  - `XDG_CONFIG_HOME = filesDir/config`
  - `XDG_STATE_HOME = filesDir/state`
  - `XDG_CACHE_HOME = cacheDir`
  - `XDG_RUNTIME_DIR = filesDir/run`
- `mbv-android` initializes `mbvd` on a dedicated Rust background thread with `DaemonRole::Packaged` (or Android daemon config with TCP `ctrl` enabled on `0.0.0.0:9876` by default, configurable in `config.toml`), so both the in-process Kotlin Client (connecting over `127.0.0.1` or the Unix `ctrl` socket in `filesDir/run`) and remote desktop `mbv` Clients on the LAN can attach.
- `MbvBridge.stopDaemon()` triggers graceful shutdown (via an in-process shutdown channel/flag rather than POSIX `SIGTERM` to self) and joins the daemon thread in `MpvService.onDestroy()`.
- `BootReceiver` handles `BOOT_COMPLETED` and calls `startForegroundService` with `EXTRA_BOOT = true`; `MpvService.onStartCommand()` catches `ForegroundServiceStartNotAllowedException` / `SecurityException` on the boot path (verified in commit `6436e5e15` of the spike) so Android TV 16+ never crashes on boot.

### D6. JNI bridge (`crates/mbv-android`) — JSON-over-JNI boundary

To keep the JNI surface small, safe, and free of per-type JNI boilerplate, `MbvBridge` exposes a small set of synchronous JNI methods (called from Kotlin background `Dispatchers.IO` / dedicated executor threads) that exchange UTF-8 JSON strings serialized via `serde_json`:

- **Daemon lifecycle**: `startDaemon(...)`, `stopDaemon()`, `daemonStatusJson()` (listen address, running state, active Services).
- **Local `ctrl` client**: Kotlin connects directly to `mbvd`'s local Unix `ctrl` socket (`filesDir/run/...`) via `android.net.LocalSocket` (or loopback TCP) using the existing newline-delimited JSON `mbv-ctrl` protocol! That gives the Android TV Client real-time push updates (`CtrlEvent`) for Queue, Playback, and `MediaSession` with zero polling and zero extra JNI callbacks.
- **Library browsing & Service setup**: `browseJson(requestJson)` and `configJson(requestJson)` in `mbv-android` dispatch to `mbv-emby`, `mbv-audiobookshelf`, `mbv-subsonic`, `mbv-feed`, and `mbv-config`, returning normalized JSON DTOs (`BrowsePage`, `ServiceItem`, `SettingsSnapshot`) and persisting Service credentials through `mbv-config` (triggering `mbvd` reload/reconciliation).

Alternative: duplicate `mbv-ctrl` framing in JNI callbacks. Rejected: `mbv-ctrl` is already newline-delimited JSON over a Unix/TCP socket, and `LocalSocket` is already proven on Android in the spike (`IpcProbe`).

### D7. Jetpack Compose for TV Client (`MainActivity`)

- Single `ComponentActivity` with `LEANBACK_LAUNCHER` intent filter (`android.software.leanback` required, `android.hardware.touchscreen` not required).
- Binds to `MpvService` on start; holds a `SurfaceView` (via `AndroidView` in Compose) whose `SurfaceHolder.Callback` calls `MpvService.attachSurface` (`vid=auto`) and `MpvService.detachSurface` (`vid=no`).
- Top-level D-pad navigation rail (`NavigationDrawer` from `androidx.tv:tv-material:1.1.0`) with four destinations:
  1. **Library**: Service switcher (Emby, Audiobookshelf, Subsonic, Feeds), horizontal/grid media rows with Coil artwork, item detail + Play / Enqueue / Play Next actions (sent via `ctrl` to `mbvd`).
  2. **Queue**: Authoritative canonical Queue from `mbvd` `CtrlEvent`, active slot highlight, D-pad play-slot / remove / clear actions.
  3. **Now Playing / Video**: Full-screen `SurfaceView` when video is active (or artwork + metadata view for audio-only), with a D-pad-summoned transport overlay (play/pause, seek ±15s, next/prev, audio/subtitle track selector).
  4. **Settings**: Configure/remove Emby, Audiobookshelf, Subsonic, and Feed subscriptions (persisted via `MbvBridge` -> `mbv-config`), plus display the device's LAN IP and `mbvd` TCP `ctrl` port for desktop Clients.
- `MpvService` maintains an Android `MediaSession` updated from `mbvd`'s playback state, routing hardware remote `KEYCODE_MEDIA_*` events into `mbvd` `ctrl` commands.

## Risks / Trade-offs

- **Cross-compiling workspace dependencies for `aarch64-linux-android`** (e.g., `openssl` vendored, `nix`, `mdns-sd`, `rust_cast`) → `mbv-android` links `mbv-daemon` and provider crates; any Linux-only `cfg(target_os = "linux")` assumptions (such as `PR_SET_PDEATHSIG` or `mallopt`) must be gated with `#[cfg(all(target_os = "linux", not(target_os = "android")))]` (note: in Rust `target_os = "android"` is distinct from `target_os = "linux"`, so `target_os = "linux"` already excludes Android; check `unix` cfgs carefully). Verified early in Task Group 1.
- **`env::set_var` safety in Rust edition 2024** → `std::env::set_var` is `unsafe` in Rust 2024; `mbv-android` sets `XDG_*` and `SSL_CERT_FILE` once inside `startDaemon` before spawning any Rust threads, documented with a `// SAFETY:` comment (and guarded by `std::sync::Once`).
- **Two processes vs. one process for `mbvd` + Client** → Running `mbvd` and the TV Client in the same Android app process means an unrecoverable native crash in `libmpv` takes down the TV UI too. Accepted: Android forbids child-process video surfaces, and the service restarts cleanly (`START_STICKY`).
- **GPL-3.0-or-later `libmpv` AAR** → Local sideload APK only for this change; no release artifacts or store distribution until licensing (#1106) is settled.
