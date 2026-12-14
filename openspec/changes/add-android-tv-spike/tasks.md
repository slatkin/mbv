# Tasks

The live run on the device is acceptance testing. It is not a task here (design D7).

## 1. Gradle project

- [x] 1.1 Create `android/` with `settings.gradle.kts` (module `:app`, `google()` and
  `mavenCentral()`), a root `build.gradle.kts`, and `gradle.properties`. Apply Android Gradle
  Plugin 9.5.3 (design D2). Verify: the three files exist and name no other plugin or
  repository.
- [x] 1.2 Add the Gradle wrapper: copy `gradlew` and
  `gradle/wrapper/gradle-wrapper.jar` from `~/Dev/cracklepop` (omit `gradlew.bat`; its
  CRLF line endings fail `make editorconfig`), and write
  `gradle/wrapper/gradle-wrapper.properties` with `distributionUrl` for Gradle 9.9.3.
  Verify: `./gradlew --version` in `android/` prints Gradle 9.9.3 and `make editorconfig`
  passes.
- [ ] 1.3 Write `android/app/build.gradle.kts`: namespace and application id
  `io.github.slatkin.mbvspike`, `compileSdk` 35, `targetSdk` 35, `minSdk` 26, build-tools
  `35.0.0`, Java 17, and the one dependency `dev.jdtech.mpv:libmpv:1.1.0`. Verify:
  `./gradlew :app:dependencies` resolves libmpv 1.1.0 from Maven Central. If it asks for a
  newer platform or build-tools, install them with `sdkmanager` (design Risks).
- [ ] 1.4 Add `.gitignore` for `android/` (`build/`, `.gradle/`, `local.properties`) and
  the `make android-apk` target in `Makefile`, running
  `./gradlew --console=plain :app:assembleDebug` in `android/`. Add it to `.PHONY`, not to
  `checks`, `test`, or `release`. Verify: `make -n android-apk` prints that command.

## 2. Manifest and service shell

- [ ] 2.1 Write `AndroidManifest.xml` as in design D3: leanback feature required,
  touchscreen not required, the five permissions, `ProbeActivity` with the
  `LEANBACK_LAUNCHER` category, `MpvService` with `foregroundServiceType="mediaPlayback"`
  and `android:exported="true"`, and `BootReceiver` for `BOOT_COMPLETED`. Verify:
  `make android-apk` merges the manifest without an error (the build may still fail on
  missing classes until group 3).
- [ ] 2.2 Write `MpvService.kt`: a bound and started service with a local `Binder`, one
  notification channel, and a minimal ongoing notification. It calls `startForeground` with
  type `FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK`. It creates `MPVLib`, sets the options of
  design D4, and calls `init()`. Verify: the file holds no other option and no
  `setOptionString` call after `init()`.
- [ ] 2.3 Write `ProbeActivity.kt`: one `SurfaceView`, bind to `MpvService`, and pass
  `surfaceCreated` and `surfaceDestroyed` to it. In the service, on surface create call
  `attachSurface` then set `vid=auto`. On surface gone call `detachSurface` then set
  `vid=no` (design D4). Verify: `make android-apk` builds an APK at
  `android/app/build/outputs/apk/debug/`.

## 3. Probes

- [ ] 3.1 Write `IpcProbe.kt` as in design D6.2: `LocalSocket` to the `input-ipc-server`
  path, 3-second read timeout, one JSON command per call, skip event lines, return the
  reply with `error`. Verify: the class has no dependency beyond the platform and exposes
  one `getProperty(name)` call.
- [ ] 3.2 In `MpvService`, handle intent actions `PLAY` (extra `url`, runs `loadfile`)
  and `PROBE_IPC` (design D5). `PROBE_IPC` logs the `ipc` line (`mpv-version`) and the
  `video` line (`vo-configured`, `hwdec-current`) in the format of design D6. Verify:
  `make android-apk` builds, and the format string
  `SPIKE <probe>: <PASS|FAIL> <detail>` with tag `mbvspike` appears in one logging helper
  only.
- [ ] 3.3 In `MpvService`, handle intent action `PROBE_PROGRESS` as in design D6.3: read
  `time-pos`, wait 3 seconds on the service `Handler`, read it again, log the `bg-audio`
  line with both values and `surface=attached|detached`. Verify: `make android-apk` builds.
- [ ] 3.4 Write `BootReceiver.kt` and the boot path in `MpvService` as in design D6.4:
  the receiver calls `startForegroundService` with the boot extra, and the receiver and the
  service each catch every `Exception` and log a `boot` FAIL with the class name. The
  service logs the `boot` PASS after `startForeground` returns. Verify: `make android-apk`
  builds an APK.

## 4. Run notes

- [ ] 4.1 Write `android/AGENTS.md` with the commands of design D7: `make android-apk`,
  `adb connect 192.168.0.106:5555`, `adb install -r`, the three intent commands of design D5,
  `adb logcat -s mbvspike`, and the `adb reboot` boot-probe procedure (after launching
  `ProbeActivity` at least once). State that a live run needs the user's approval and that
  the APK is never distributed (GPL-3.0-or-later AAR). List the probe names `video`, `ipc`,
  `bg-audio`, and `boot` with their `SPIKE` line formats. Verify: every command in design
  D5, D6, and D7 appears in the file, and the four probe names are listed.
- [ ] 4.2 Add one line to the workspace structure in the root `AGENTS.md` naming `android/` as the
  Android spike, outside the Cargo workspace, with a pointer to `android/AGENTS.md`.
  Verify: `make docs-links` passes.
