# Design

## Context

See proposal.md for the reason. The current state that shapes the approach:

- `MpvService` is the `mediaPlayback` foreground service of mbvd for Android. `BootReceiver` starts it at boot. It hosts `libmpv` and the in-process `mbvd`. It is the only part of the app that runs all the time.
- `SetupWebServer` is a JDK-only HTTP server that the Settings screen starts. All its routes pass JSON to `MbvBridge.configJson` (Rust, `crates/mbv-android/src/settings.rs`). It checks Host, Origin, and the JSON content type. It has no session token, although the `android-tv-client` spec says it has one (see Risks).
- cracklepop (`~/Dev/cracklepop`) runs snapclient as a child process. CMake builds snapclient as an executable named `libsnapclient.so`, so that the APK puts it in `nativeLibraryDir`. Java starts it with `ProcessBuilder` and reads its stdout. The native libraries come as prefab AARs from the `snapcast-deps` v0.29.0 release.
- Snapcast v0.35.0 (latest stable, released 2026-03-10) still has the Android build path: `find_package(... CONFIG)` for the prefab packages and `add_executable(libsnapclient.so)` when `ANDROID` is set. It also requires OpenSSL unless `BUILD_WITH_SSL=OFF`. `snapcast-deps` has no OpenSSL AAR.
- mbv's `minSdk` is 26. With that value, AGP does not extract native libraries by default, so the app cannot run a packaged executable.

## Goals / Non-Goals

**Goals:**

- Keep the whole snapclient feature in the Kotlin app. Rust, `mbvd`, and `ctrl` do not change.
- Reuse only the process runner idea and the log parsing from cracklepop.

**Non-Goals:**

- Snapcast JSON-RPC control, group or stream management, and volume control of the server.
- A snapclient volume control or mute in mbv.
- A status display during full-screen playback.
- SSL connections to the Snapcast server.

## Decisions

### D1. snapclient runs as a child process of `MpvService`

A new `SnapclientRunner` class (its own file) starts `nativeLibraryDir/libsnapclient.so` with `ProcessBuilder`. `MpvService.onStartCommand` starts it, and `MpvService.onDestroy` stops it. It reads stdout on a daemon thread. When the process exits while the runner is active, the runner starts it again after a fixed delay of 2 seconds. The delay stops a tight loop if snapclient exits at once (for example, because of a bad argument).

Alternatives: a second foreground service, as in cracklepop. This is not necessary: `MpvService` already runs all the time and has the `mediaPlayback` type. Linking Snapcast into `libmbv_android.so` through JNI is a large change to a GPL code base and gives no advantage over a process.

Command line (Snapcast v0.35.0 form; `-h` and `-p` are deprecated there):

```
libsnapclient.so --hostID <id> --player oboe --sampleformat <rate>:*:* \
    --logfilter *:info tcp://<host>:<port>
```

with the environment variables `SAMPLE_RATE` and `FRAMES_PER_BUFFER` set from `AudioManager.PROPERTY_OUTPUT_SAMPLE_RATE` and `PROPERTY_OUTPUT_FRAMES_PER_BUFFER`. This is cracklepop's "resample to the native rate" mode. It gives the best latency estimate and thus the best sync. The `oboe` player is the Snapcast default on Android. mbv's `minSdk` 26 supports it on all targets.

### D2. The runner holds a partial wake lock and a Wi-Fi lock while snapclient runs

Without them, the CPU and Wi-Fi go into power save and the audio drops out. The runner holds `PARTIAL_WAKE_LOCK` and a Wi-Fi lock (`WIFI_MODE_FULL_LOW_LATENCY` on API 29 and higher, `WIFI_MODE_FULL_HIGH_PERF` below) with no timeout, from process start to process stop. After an unexpected exit they stay held during the 2 second restart delay. A failed start releases them before the next try. cracklepop uses timeouts because a user stops its player. Here the snapclient is always on, so a timeout would only stop the audio at a random time. The manifest adds `android.permission.WAKE_LOCK`.

### D3. Server selection: a saved host, else NSD discovery

`SnapclientSettings` stores `host` (string, empty means not saved), `port` (int, default 1704), and `hostId` in a private `SharedPreferences` file named `snapclient`. It also exposes the saved `host` and `port` as one `StateFlow`, which `save` and `clear` update (see D5). `hostId` is a random UUID that the app makes one time, at first use. It is the snapclient identity (spec: one identity).

When `host` is empty, `SnapcastDiscovery` uses `NsdManager` to discover `_snapcast._tcp.` and resolves the first service it finds. It uses `registerServiceInfoCallback` on API 34 and higher and `resolveService` below. Discovery continues while no host is saved, so that a server that comes later is found. When the selected server changes (save, clear, or a discovered server when there was none), the runner stops the process and starts it for the new server.

Alternatives: snapclient's own mDNS browse uses Avahi or Bonjour, which do not exist on Android. Storing the server in the Rust `config.toml` through `mbv-config` puts an Android-only, Kotlin-only setting into the configuration that the desktop app shares. Rust never reads the setting, so the Kotlin app keeps it.

### D4. Status comes from snapclient stdout

The runner parses each stdout line and keeps one `StateFlow<SnapclientStatus>`:

| Event | Status |
|---|---|
| No server known (no saved host, nothing discovered) | `NoServer(discovering)` |
| Process started for a server | `Connecting(server)` |
| Line contains `ServerSettings - buffer:` (logged after the server answers the Hello) | `Connected(server)` |
| Line contains `Reconnecting`, `(Controller) Error: `, `Error receiving next message`, or `Time sync request failed` | `Connecting(server)` |
| Process exited | `Connecting(server)` until the restart |

The marker strings are from `client/controller.cpp` at v0.35.0. Snapclient logs the severity and the tag of each line, and the `Error:` marker also carries the `Controller` tag, because a warning of another component can contain the same text. A new Snapcast version can change the markers, so the submodule update task checks them again.

Alternative: a JSON-RPC connection to the server to read client state. That is the management layer the user excluded, and it needs a second port.

### D5. One app-wide holder connects the runner, the screens, and the web server

An `object Snapclient` holds the `status` `StateFlow`, the `SnapclientSettings` instance (with its saved host and port `StateFlow`), and a `settingsChanged()` call that the runner listens to. `MpvService` creates and owns the runner. The idle screen and the Settings screen collect `Snapclient.status`. `status` carries the server in use, which can be a discovered server, not the saved one. So the Settings screen collects the saved host and port flow too, and its host and port fields reset from that flow when it changes. Thus a save on the web page shows in the fields at once, and a later Save on the TV cannot write old values over it. The web server reads and writes through the same object. This follows the pattern of `MbvBridge`, which is also an `object`. Thus no `LocalBinder` changes are necessary and the web server, which the Settings screen creates, needs no service reference.

### D6. Web setup: new `/api/snapclient` routes and a Snapcast card

- `GET /api/snapclient` returns `{"host","port","status","server"}`. `status` is one of `connected`, `connecting`, `noServer`. `server` is the `host:port` in use, or empty.
- `POST /api/snapclient` takes `{"op":"save","host":…,"port":…}` or `{"op":"clear"}` and returns the same object as `GET`. A save with an empty host is the same as `clear`. A port outside 1–65535 returns a 400 JSON error.
- Both routes pass the existing `validHostAndOrigin` check. `POST` also uses the existing Origin and `application/json` checks of `handlePostSettings`.
- `SetupWebServer` gets a second handler parameter, `snapclientHandler: (String?) -> String` (`null` for `GET`), next to `configHandler`, so the HTTP class does not know the snapclient types.
- The page gets a Snapcast card below the Emby card, with host and port fields, Save, Clear, and a status line. The page polls `GET /api/snapclient` every 2 seconds while it is open, so the status stays current.
- `SetupWebServer.kt` has 620 lines now. If the change makes it longer than 800 lines, move the `INDEX_HTML` constant to a new file `SetupPage.kt`.

### D7. Native build: Gradle CMake build of a Snapcast submodule

- Snapcast v0.35.0 is a git submodule at `android/snapcast` (URL `https://github.com/badaix/snapcast.git`, tag `v0.35.0`).
- `android/app/build.gradle.kts` gets `externalNativeBuild { cmake { path = file("../snapcast/CMakeLists.txt"); version = "4.4.5" } }` and, in `defaultConfig`, the CMake arguments `-DANDROID_STL=c++_static -DBUILD_SERVER=OFF -DBUILD_TESTS=OFF -DBUILD_WITH_SSL=OFF -DBUILD_WITH_AVAHI=OFF`. The CMake ABIs follow the existing `ndk.abiFilters` (`arm64-v8a`, `armeabi-v7a`, `x86_64`).
- `buildFeatures { prefab = true }` and these dependencies, all from the `snapcast-deps` v0.29.0 release (the latest release; Snapcast v0.35.0 needs Boost 1.74 or newer, and this release has 1.85.0): `com.github.badaix:oboe:1.9.0@aar`, `boost:1.85.0@aar`, `flac:1.4.2@aar`, `ogg:1.3.5@aar`, `opus:1.1.2@aar`, `soxr:0.1.3@aar`, `tremor:1.0.1@aar`, `vorbis:1.3.7@aar`.
- `android/settings.gradle.kts` gets an Ivy repository for the release assets, limited to the group `com.github.badaix`: URL `https://github.com/snapcast/snapcast-deps/releases/download/`, artifact pattern `v0.29.0/[module]-[revision].[ext]`, metadata source `artifact()`. This replaces cracklepop's GitHub Packages repository, which needs a token, and its `libs/` folder of AARs in git (31 MB).
- `packaging { jniLibs { useLegacyPackaging = true } }`, so the installer extracts `libsnapclient.so` to `nativeLibraryDir`, where the app can run it.
- CMake 4.4.5 is the latest Android SDK CMake package. The tasks install it with `sdkmanager "cmake;4.4.5"`. The Gradle build has no NDK pin today (only the `Makefile` pins NDK 27.0.12077973, for Rust). With CMake in the build, AGP would choose its own default NDK, so `android { ndkVersion = "27.0.12077973" }` pins Gradle to the version that mbv already installs and uses.
- The `Makefile` targets `android-emu-apk` and `android-tv-run` build one ABI for Rust. They also pass `-Pmbv.snapclientAbi=<abi>` to Gradle. `app/build.gradle.kts` reads that property and sets the CMake `abiFilters` to it, so that CMake builds snapclient only for that ABI. (AGP's `android.injected.build.abi` is not used: under AGP 9.5.3 it moves the APK out of `outputs/`, which the install targets read.) `android/gradle.properties` sets `org.gradle.jvmargs=-Xmx3g -XX:MaxMetaspaceSize=1g`, because packaging the larger APK ran out of the default heap.
- The `.editorconfig-checker.json` exclusion list gets `^android/snapcast/`. `check-code-file-lines` uses `git ls-files`, which does not list files in a submodule, so it needs no change.

Alternative: build snapclient outside Gradle and stage it into `jniLibs/` from the Makefile. Then the Makefile must unpack the prefab AARs and set up CMake for each ABI by itself. Gradle already does this for prefab packages, and cracklepop shows that it works.

### D8. Status on the screens

- The idle receiver screen (`NowPlayingScreen.kt`, idle part) shows one Snapcast line below the Emby status: the status and the server in use.
- The Settings screen shows a Snapcast section: status, server in use, host and port fields, Save, and Clear. The fields use the existing `SettingsTextField` and follow the saved host and port flow of D5.
- No status shows while playback is active.

### D9. A `CONTEXT.md` term for the snapclient

Add `### Snapclient process` under `## Processes` (`### Snapclient` already names a Snapserver client in `## Services`): the Snapcast client that mbvd for Android runs as a child process of its foreground service. It plays the Snapcast server's stream only. It is not a Player owner, not an Output projection, and never queue authority. Its audio is independent of `mbvd` playback. _Avoid_: Snapcast output, Snapcast receiver, cast target.

## Risks / Trade-offs

- [Snapcast v0.35.0 has no published Android build; upstream snapdroid still uses v0.29.0] → The CMake Android path is still in v0.35.0, with the same prefab package names that `snapcast-deps` v0.29.0 provides. SSL and Avahi are off, so no package is missing. The build task builds all three ABIs and stops with a report if configuration or compilation fails.
- [AGP 9.5.3 can fail to package a CMake executable target] → cracklepop shows that AGP 8 packages it. The build task checks that `lib/<abi>/libsnapclient.so` is in the APK (`unzip -l`). If it is not, the task sets `CMAKE_RUNTIME_OUTPUT_DIRECTORY` to `CMAKE_LIBRARY_OUTPUT_DIRECTORY` in a wrapper `android/app/src/main/cpp/CMakeLists.txt` that does `add_subdirectory(../../../../snapcast)`.
- [The wake lock and Wi-Fi lock never time out] → This is what "always on" means. Android Lint reports `WakelockTimeout` as a warning, not an error, so `abortOnError` does not stop the build.
- [Android 12+ can kill child processes of apps ("phantom processes")] → The runner starts snapclient again after 2 seconds. The Shield TV runs Android 11.
- [Two audio streams play at the same time] → This is the required behaviour (spec: independent of mbvd playback).
- [GPL-3.0 source in an MIT repository] → Snapcast stays in its own submodule with its own licence and runs as a separate process. A distributed APK must offer the Snapcast source.
- [The `android-tv-client` spec says the web setup page needs a TV session token; the code has none] → This change does not add or depend on a token. The new routes use the Host, Origin, and JSON checks that exist. The difference between that spec and the code is outside this change.

## Migration Plan

No data migration. A device that updates the app starts snapclient at the next service start and uses discovery until the user saves a host. To roll back, install the previous APK. The `snapclient` preferences file is then not used.
