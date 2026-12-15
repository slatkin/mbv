# Design

## Context

See proposal.md for why. Observed facts that shape the approach:

- `mbv-player` starts `mpv` as a child process with `--idle=yes` and
  `--input-ipc-server=<socket>`, then talks over that Unix socket
  (`crates/mbv-player/src/mpv_session/spawn.rs`). A normal Android app cannot start a
  child that shows video. mpv's Android video output reads `--wid` as a JNI `Surface`
  reference and needs a `JavaVM` (`video/out/android_common.c`). Both exist only inside
  the app process.
- mpv v0.42.0 compiles `input/ipc-unix.c` for every POSIX host (`meson.build`, the
  `if posix` block). Android is POSIX. So libmpv should serve `--input-ipc-server`. This
  is read from source, not run. It is probe 2 of the spike.
- libmpv-android 1.1.0 is on Maven Central as `dev.jdtech.mpv:libmpv:1.1.0`. It has
  `minSdk` 26. Its `MPVLib` class has `create(Context)`, `init()`, `setOptionString`,
  `attachSurface(Surface)`, `detachSurface()`, `command`, `observeProperty`, and event
  observers. It bundles mpv 0.42.0 and FFmpeg 9.0.2. Its effective licence is
  GPL-3.0-or-later.
- This machine has `ANDROID_HOME=/opt/android-sdk` with platform `android-35`,
  build-tools `35.0.0`, `adb` in `platform-tools`, and JDK 17. It has no Gradle on
  `PATH`. `~/Dev/cracklepop` is a working Android TV Gradle project (API 35).
- Live device: an Android TV device at 192.168.0.106. A live run needs the user's
  approval each time (AGENTS.md, Tests, rule 5).

## Goals / Non-Goals

**Goals:**

- One debug APK that answers the four probes in the proposal on the real device.
- Each probe prints one machine-greppable `SPIKE <probe>: PASS|FAIL <detail>` line to
  logcat, tag `mbvspike`.
- The smallest code that can answer them.

**Non-Goals:**

- No Rust, no `mbvd`, no `mbv-player` change, no cross-compile to Android.
- No Client UI beyond a `SurfaceView`. No media session, no D-pad focus UI, no
  Leanback library.
- No overlay-window video path (`SYSTEM_ALERT_WINDOW`) and no `vo=mediacodec_embed`.
  Both go to roadmap issues.
- No automated tests. The spike owns no contract; its probes are the test.
- No release signing, no Play Store, no CI job, no publication of the APK.

## Decisions

### D1. Location and build

A top-level `android/` directory with one Gradle module `:app`, outside the Cargo
workspace. Cargo, `make checks`, and `make test` never see it. A new
`make android-apk` target runs `./gradlew --console=plain :app:assembleDebug` in
`android/`.

Alternative: a separate throwaway repository. Rejected: the spike would drift away from
the docs and issues that follow it.

### D2. Versions

| Item | Version | Reason |
|---|---|---|
| libmpv (`dev.jdtech.mpv:libmpv`, Maven Central) | 1.1.0 | Latest stable, checked 2026-12-06. Prebuilt AAR, chosen by the user. |
| Android Gradle Plugin | 9.5.3 | Latest stable, checked 2026-12-06. Same version libmpv-android 1.1.0 builds with. |
| Gradle | 9.9.3 | Latest stable, checked 2026-12-06. Same version libmpv-android 1.1.0 builds with. |
| Kotlin | the version built into AGP 9.5.3 | AGP 9 compiles Kotlin itself. No separate Kotlin plugin. |
| `compileSdk` / `targetSdk` | 35 / 35 | Platform 35 is installed. `targetSdk` 35 is needed to test the Android 15 boot rule. |
| `minSdk` | 26 | The AAR's own `minSdk`. |
| Build-tools | 35.0.0 | Installed. Set explicitly in the module. |
| JDK | 17 | Installed. Required by AGP 9. |

Repositories: `google()` and `mavenCentral()` only. No other dependency. Not used: the
NDK, CMake, `androidx`, Leanback, and `kotlinx.coroutines`. The spike has no native code
of its own.

The Gradle wrapper files (`gradlew` and `gradle/wrapper/gradle-wrapper.jar`) come from
`~/Dev/cracklepop`. `gradlew.bat` is omitted: this is a Linux-only local spike and its
CRLF line endings would fail `make editorconfig`. `gradle-wrapper.properties` is written
new with `distributionUrl` for Gradle 9.9.3.

### D3. One process, one service, one Activity

- Application id and namespace: `io.github.slatkin.mbvspike`.
- `MpvService` is a bound and started foreground service with
  `foregroundServiceType="mediaPlayback"` and `android:exported="true"` (required so
  non-root `adb shell am start-foreground-service` can drive it in D5; acceptable because
  the spike APK is never distributed). It owns the only `MPVLib` instance. It creates it
  with `MPVLib.create(applicationContext)`, sets options, then calls `init()`.
- `ProbeActivity` is the `LEANBACK_LAUNCHER` Activity. It holds one `SurfaceView` and
  nothing else. It binds to `MpvService` through a local `Binder`. On
  `surfaceCreated` it calls the service with the `Surface`. On `surfaceDestroyed` it
  tells the service the surface is gone.
- The manifest declares `android.software.leanback` required, `android.hardware.touchscreen`
  not required, and the permissions `INTERNET`, `FOREGROUND_SERVICE`,
  `FOREGROUND_SERVICE_MEDIA_PLAYBACK`, `RECEIVE_BOOT_COMPLETED`, and
  `POST_NOTIFICATIONS`. The service posts one minimal ongoing notification on its own
  channel. The spike never asks for the notification permission at run time.

Alternative: the Activity owns mpv. Rejected: probe 3 needs mpv to outlive the Activity.

### D4. mpv options

Set with `setOptionString` before `init()`:

- `input-ipc-server=<filesDir>/mpv.sock` (a short path, under the 108-byte Unix socket
  limit)
- `idle=yes`
- `vo=gpu`
- `gpu-context=android`
- `hwdec=mediacodec`
- `ao=audiotrack`

On surface create the service calls `attachSurface(surface)`, then sets property
`vid=auto`. On surface gone it calls `detachSurface()`, then sets property `vid=no`, so
audio goes on with no window.

Alternative: `vo=mediacodec_embed`. Rejected for the spike: it has no software-decode
fallback. It becomes a roadmap issue after `vo=gpu` works.

### D5. Control by intent, results by logcat

No on-screen controls. The service takes these intent actions, sent with
`adb shell am start-foreground-service -n <component> -a <action>`:

- `io.github.slatkin.mbvspike.PLAY` with string extra `url`: runs
  `command loadfile <url>`.
- `io.github.slatkin.mbvspike.PROBE_IPC`: runs probes 1 and 2 (see D6).
- `io.github.slatkin.mbvspike.PROBE_PROGRESS`: runs probe 3 (see D6).

### D6. The probes

All four write `Log.i("mbvspike", "SPIKE <probe>: <PASS|FAIL> <detail>")`.

1. **video** — runs with `PROBE_IPC`. Reads `vo-configured` and `hwdec-current` over the
   IPC socket. PASS when `vo-configured` is true. The detail carries the `hwdec-current`
   value and whether the Activity is bound.
2. **ipc** — `IpcProbe` opens an `android.net.LocalSocket` to the filesystem path in
   `input-ipc-server`, with a 3-second read timeout. It sends
   `{"command":["get_property","mpv-version"]}` and a newline. It reads lines until one
   has an `error` field, skipping event lines. PASS when `error` is `success`. The
   detail carries the reply.
3. **bg-audio** — `PROBE_PROGRESS` reads `time-pos` over IPC, waits 3 seconds on the
   service's `Handler`, reads it again. PASS when the second value is larger. The
   detail carries both values and `surface=attached|detached`. The user runs it once
   with the Activity open and once after pressing Home. Re-attach is checked by
   returning to the Activity and running `PROBE_IPC` again.
4. **boot** — `BootReceiver` handles `BOOT_COMPLETED` and calls
   `startForegroundService` with an extra marking the boot path. The service logs PASS
   after its own `startForeground` call returns. Both the receiver and the service
   catch every `Exception` and log FAIL with its class name (for example
   `ForegroundServiceStartNotAllowedException`). The user tests it with a real reboot
   (`adb reboot`) after launching `ProbeActivity` at least once (so the app is out of
   Android's post-install stopped state). Do not simulate it with `am broadcast`:
   `BOOT_COMPLETED` is a protected broadcast rejected from non-root `adb shell`, and a
   shell broadcast does not attach the system `REASON_BOOT_COMPLETED` allowlist that
   Android 15 checks.

### D7. Run notes

`android/AGENTS.md` holds the build and live-test commands: `make android-apk`,
`adb connect 192.168.0.106:5555`, `adb install -r`, the intent commands of D5,
`adb logcat -s mbvspike`, and the `adb reboot` procedure of D6.4. The live run is done
by the user, or by an agent only after the user approves it.

## Risks / Trade-offs

- **libmpv has no IPC server** (the build leaves out `ipc-unix.c`, or
  `input-ipc-server` is rejected) → probe 2 reports FAIL with the mpv error. The follow-up
  is a roadmap issue to build libmpv from the mpv-android buildscripts, or to replace the
  socket with a JNI command channel.
- **AGP 9.5.3 or the AAR needs a newer `compileSdk` or build-tools than installed** → the
  implementing agent installs the missing platform or build-tools with `sdkmanager`. If
  `/opt/android-sdk` is not writable, the task stops and reports the blocker.
- **`vo=gpu` fails on the device** (no GLES, vendor bug) → probe 1 reports FAIL. The
  follow-up is a roadmap issue for `mediacodec_embed`.
- **Android TV kills the service in the background** → probe 3 reports FAIL, or the
  process disappears. Logcat shows which. This is the most important result for the port.
- **`BOOT_COMPLETED` is blocked on API 35** → expected on Android 15 and later. Probe 4
  shows the exception. It decides the roadmap issue on boot start (user opens the app
  once, or `targetSdk` 34).
- **GPL licence** → the APK is a local debug build and is never distributed. A shipped
  port needs a licensing decision. It is a roadmap issue, not part of this change.
- **Two probes share one tool run** (`PROBE_IPC` covers video and ipc) → accepted. One
  intent, two log lines, less code.
