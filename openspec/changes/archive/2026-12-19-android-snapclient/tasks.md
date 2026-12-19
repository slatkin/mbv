# Tasks

Each group may leave the Android build broken when its note says so; the next
group expects that state. The final group restores every gate. No task changes
Rust code.

## 1. Domain docs

- [x] 1.1 Add the `### Snapclient process` term under `## Processes` in `CONTEXT.md`, with the text and the *Avoid* line of design D9. Verify with `make docs-links`.
- [x] 1.2 Update `android/AGENTS.md`: the app also runs an always-on snapclient (link `CONTEXT.md#snapclient-process`); the build needs the `android/snapcast` submodule (`git submodule update --init android/snapcast`) and the SDK package `cmake;4.4.5`; `android-emu-apk` and `android-tv-run` build snapclient for one ABI only. Verify with `make docs-links`.

## 2. Native snapclient build

Note: after 2.3 and before 2.5, the APK build can fail.

- [x] 2.1 Add the submodule `android/snapcast` from `https://github.com/badaix/snapcast.git`, checked out at tag `v0.35.0`. Add `^android/snapcast/` to the `Exclude` list in `.editorconfig-checker.json`. Verify with `git submodule status` (shows `v0.35.0`) and `make editorconfig`.
- [x] 2.2 Install the Android SDK CMake package with `/opt/android-sdk/cmdline-tools/latest/bin/sdkmanager "cmake;4.4.5"`. Verify that `/opt/android-sdk/cmake/4.4.5/bin/cmake --version` prints 4.4.5.
- [x] 2.3 In `android/settings.gradle.kts`, add the Ivy repository of design D7 (URL `https://github.com/snapcast/snapcast-deps/releases/download/`, artifact pattern `v0.29.0/[module]-[revision].[ext]`, `metadataSources { artifact() }`, content limited to group `com.github.badaix`). In `android/app/build.gradle.kts`, set `buildFeatures { prefab = true }` and add the eight AAR dependencies of design D7 at their exact versions (`oboe:1.9.0`, `boost:1.85.0`, `flac:1.4.2`, `ogg:1.3.5`, `opus:1.1.2`, `soxr:0.1.3`, `tremor:1.0.1`, `vorbis:1.3.7`, each `@aar`). Verify with `cd android && ./gradlew --console=plain :app:dependencies --configuration debugRuntimeClasspath` (all eight resolve).
- [x] 2.4 In `android/app/build.gradle.kts`, set `ndkVersion = "27.0.12077973"` in the `android { }` block (the Gradle build has no NDK pin today), add `externalNativeBuild { cmake { path = file("../snapcast/CMakeLists.txt"); version = "4.4.5" } }`, the `defaultConfig` CMake arguments of design D7, and `packaging { jniLibs { useLegacyPackaging = true } }`. Verify with `make android-apk`, then `unzip -l android/app/build/outputs/apk/debug/app-debug.apk | grep libsnapclient.so` lists `arm64-v8a`, `armeabi-v7a`, and `x86_64`. If the executable is not in the APK, apply the wrapper `CMakeLists.txt` mitigation of design.md Risks and verify again.
- [x] 2.5 In `android/app/build.gradle.kts`, read the optional Gradle property `mbv.snapclientAbi` into the CMake `abiFilters`. In the `Makefile`, pass `-Pmbv.snapclientAbi=x86_64` to Gradle in `android-emu-apk`, and `-Pmbv.snapclientAbi=$$abi` in `android-tv-run` (design D7). Verify with `make android-emu-apk`, then `unzip -l` of the APK lists `libsnapclient.so` only for `x86_64`.

## 3. Snapclient runtime (Kotlin)

Note: during this group the app can compile without any screen that shows the status.

- [x] 3.1 Add `SnapclientSettings.kt`: the `snapclient` `SharedPreferences` store of design D3 (`host`, `port` default 1704, `hostId` UUID made one time), with `save(host, port)` and `clear()`. Add `SnapclientStatus` (`NoServer`, `Connecting(server)`, `Connected(server)`) and the app-wide `object Snapclient` of design D5 (`status` `StateFlow`, the settings, and `settingsChanged()`). `SnapclientSettings` exposes the saved host and port as a `StateFlow` that `save` and `clear` update (design D3, D5). Verify with `cd android && ./gradlew --console=plain :app:compileDebugKotlin`.
- [x] 3.2 Add `SnapcastDiscovery.kt`: `NsdManager` discovery of `_snapcast._tcp.` that reports the first resolved `host:port`, with `registerServiceInfoCallback` on API 34+ and `resolveService` below (design D3). Discovery runs only while no host is saved, and it stops when the runner stops. Verify with `cd android && ./gradlew --console=plain :app:compileDebugKotlin`.
- [x] 3.3 Add `SnapclientRunner.kt`: start `nativeLibraryDir/libsnapclient.so` with the command line and environment of design D1, read stdout on a daemon thread, map lines to `Snapclient.status` with the markers of design D4, start the process again 2 seconds after an exit while active, restart it on `settingsChanged()` or on a new discovered server, and hold the wake lock and Wi-Fi lock of design D2 from start to stop. Add `android.permission.WAKE_LOCK` to the manifest. Verify with `cd android && ./gradlew --console=plain :app:compileDebugKotlin`.
- [x] 3.4 Wire the runner into `MpvService`: create and start it in `onStartCommand` (once, also on a boot start), stop it in `onDestroy`. Update the `MpvService` class KDoc to name the snapclient child process. Verify with `make android-emu-apk`.

## 4. LAN web setup

- [x] 4.1 Add the `snapclientHandler: (String?) -> String` parameter to `SetupWebServer` and the `GET` and `POST` `/api/snapclient` routes of design D6, behind `validHostAndOrigin`, with the Origin and `application/json` checks of `handlePostSettings` on `POST`, and a 400 JSON error for a port outside 1–65535. Implement the handler next to `SnapclientSettings` (JSON in and out, through `object Snapclient`) and pass it where `SettingsScreen` creates the server. Verify with `cd android && ./gradlew --console=plain :app:compileDebugKotlin`.
- [x] 4.2 Add the Snapcast card to the page below the Emby card (host field, port field, Save, Clear, status line with the server in use) and poll `GET /api/snapclient` every 2 seconds while the page is open (design D6). If `SetupWebServer.kt` is then longer than 800 lines, move `INDEX_HTML` to `SetupPage.kt`. Verify with `make android-emu-apk` and `wc -l android/app/src/main/java/io/github/slatkin/mbv/*.kt` (no file over 800).

## 5. TV screens

- [x] 5.1 Add the Snapcast line to the idle receiver screen in `NowPlayingScreen.kt`, below the Emby status, collected from `Snapclient.status` (design D8). Show nothing about the snapclient while playback is active. Update the KDoc of the idle composable. Verify with `make android-emu-apk`.
- [x] 5.2 Add the Snapcast section to `SettingsScreen.kt` (status, server in use, host and port fields with `SettingsTextField`, Save, Clear) through `object Snapclient`. The host and port fields reset from the saved host and port flow, so a save from the web page shows in them at once (design D5, D8). Verify with `make android-emu-apk`.

## 6. Integration checks

- [x] 6.1 Run `make android-apk` and `make android-lint`. Verify that both pass and that `unzip -l` of the APK lists `libsnapclient.so` for `arm64-v8a`, `armeabi-v7a`, and `x86_64`.
- [x] 6.2 Run `make editorconfig`, `make format-check`, and `make docs-links`. Verify that all three pass.
- [x] 6.3 Check that the status markers of design D4 still exist in `android/snapcast/client/controller.cpp` with `rg -n "ServerSettings - buffer:|Reconnecting|Error receiving next message|Time sync request failed" android/snapcast/client/controller.cpp`. Verify that each marker matches at least one line.

## Workflow follow-up

- At merge approval, sync the deltas into `openspec/specs/` and archive the change, following the `openspec/config.yaml` archive guidance.
