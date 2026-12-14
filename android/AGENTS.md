# Android TV Spike

The spike answers whether an Android TV box can run mbv's mpv playback: one
`MPVLib` in a foreground service, a surface from one Activity, and four probes. It
is throwaway code, not a Client.

It lives in `android/`: a Kotlin/Gradle project **outside the Cargo workspace**. No
Rust build, check, or test target touches it, and `make android-apk` only wraps
`cd android && ./gradlew --console=plain :app:assembleDebug`.

## Rules

1. A live run needs the user's approval. Every command below reaches a real
   device, so run them only when the user asks for a live test, or the user runs
   them herself (root `AGENTS.md`, Tests 5).
2. Never distribute the APK. The mpv AAR (`dev.jdtech.mpv`) is GPL-3.0-or-later,
   so the spike stays local: no release artifact, no store listing, no CI upload.

## Build

```sh
make android-apk
```

The debug APK lands at `android/app/build/outputs/apk/debug/app-debug.apk`.

## Install and watch

```sh
adb connect 192.168.0.106:5555
adb install -r android/app/build/outputs/apk/debug/app-debug.apk
adb shell am start -n io.github.slatkin.mbvspike/.ProbeActivity
adb logcat -s mbvspike
```

The `am start` above opens the surface the `video` probe reads. It also takes the
app out of Android's post-install stopped state, which the boot procedure below
depends on.

## Intent commands (design D5)

There are no on-screen controls. Drive the service
(`io.github.slatkin.mbvspike/.MpvService`) with these actions:

```sh
# Load a URL: runs `loadfile <url>` in mpv.
adb shell am start-foreground-service -n io.github.slatkin.mbvspike/.MpvService -a io.github.slatkin.mbvspike.PLAY --es url <url>

# Probes 1 and 2: video, ipc.
adb shell am start-foreground-service -n io.github.slatkin.mbvspike/.MpvService -a io.github.slatkin.mbvspike.PROBE_IPC

# Probe 3: bg-audio.
adb shell am start-foreground-service -n io.github.slatkin.mbvspike/.MpvService -a io.github.slatkin.mbvspike.PROBE_PROGRESS
```

Send `PLAY` with a playing URL before `PROBE_PROGRESS`: probe 3 compares two
`time-pos` reads, so mpv must be advancing.

## Probes

All four write `Log.i("mbvspike", "SPIKE <probe>: <PASS|FAIL> <detail>")`, so
`adb logcat -s mbvspike` shows them. Clear the buffer with `adb logcat -c` before
a run.

**`video`** runs with `PROBE_IPC`. It reads `vo-configured` and `hwdec-current`
over the IPC socket. PASS when `vo-configured` is true; the detail carries
`hwdec-current` and whether the Activity is bound.

```text
SPIKE video: PASS hwdec-current=<value> activity-bound=<true|false>
SPIKE video: FAIL <ExceptionClass>: <message>
```

**`ipc`** runs with `PROBE_IPC`. `IpcProbe` opens an `android.net.LocalSocket` to
the filesystem path in `input-ipc-server` (the service's `filesDir/mpv.sock`) with
a 3-second read timeout. PASS when the reply's `error` is `success`; the detail is
the reply.

```text
SPIKE ipc: PASS {"error":"success",...}
SPIKE ipc: FAIL <ExceptionClass>: <message>
```

**`bg-audio`** runs with `PROBE_PROGRESS`. It reads `time-pos` over IPC, waits
three seconds on the service's `Handler`, then reads it again. PASS when the second
value is larger; the detail carries both values and whether a surface is attached.

```text
SPIKE bg-audio: PASS before=<seconds> after=<seconds> surface=attached|detached
SPIKE bg-audio: FAIL before=<seconds> <ExceptionClass>: <message>
```

Run it twice: once with `ProbeActivity` open (`surface=attached`), and once after
pressing Home (`surface=detached`). A larger `after` with the surface detached is
background audio. To check that the surface comes back, return to `ProbeActivity`
and send `PROBE_IPC` again: a `video` PASS with `activity-bound=true` is the
re-attach.

**`boot`** is `BootReceiver` on `BOOT_COMPLETED`, calling `startForegroundService`
with the extra `boot`. The service logs PASS after its own `startForeground` call
returns. Both the receiver and the service catch every `Exception` and log FAIL
with its class name, so the class name is the measurement.

```text
SPIKE boot: PASS startForeground returned
SPIKE boot: FAIL receiver <ExceptionClass>: <message>
SPIKE boot: FAIL service <ExceptionClass>: <message>
```

`ForegroundServiceStartNotAllowedException` on a `receiver` line is the answer the
boot rule gives. That FAIL is a result, not a broken spike.

## Boot procedure (design D6.4)

1. Launch `ProbeActivity` at least once
   (`adb shell am start -n io.github.slatkin.mbvspike/.ProbeActivity`), so the app
   is out of Android's post-install stopped state and `BOOT_COMPLETED` reaches it.
2. `adb reboot`
3. After the box comes back, run `adb connect 192.168.0.106:5555` and then
   `adb logcat -s mbvspike`. The log buffer still holds the boot lines.

Never simulate this with `adb shell am broadcast -a android.intent.action.BOOT_COMPLETED`.
`BOOT_COMPLETED` is a protected broadcast, rejected from a non-root adb shell, and
a shell broadcast does not attach the system `REASON_BOOT_COMPLETED` allowlist
that Android 15 checks.
