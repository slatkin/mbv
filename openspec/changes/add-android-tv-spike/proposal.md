# Proposal

## Why

mbv wants `mbvd` on Android TV, with video. On Linux, `mbvd` drives a real `mpv`
child process over an IPC socket. Android has no such child: video needs mpv inside the
app process, as libmpv, on a `Surface` that only an app window can own. Four
assumptions behind an Android TV port are unverified. Each one can end the idea. A
small throwaway spike answers them before any design work on the port.

## What Changes

- Add a top-level `android/` directory in this repository, outside the Cargo workspace.
  It holds one Gradle project that builds one debug APK, the **spike APK**.
- The spike APK loads the prebuilt libmpv AAR (`dev.jdtech.mpv:libmpv:1.1.0`) and runs
  it inside a `mediaPlayback` foreground service.
- The spike APK carries four probes. Each logs one `SPIKE` result line to logcat:
  1. **video**: libmpv plays a URL on a `SurfaceView` held by a TV Activity.
  2. **ipc**: libmpv serves `--input-ipc-server`, and a Kotlin client reads a property
     over that Unix socket.
  3. **bg-audio**: playback continues, and the IPC socket still answers, after the
     Activity is gone. The surface re-attaches when the Activity returns.
  4. **boot**: a `BOOT_COMPLETED` receiver tries to start the service, with
     `targetSdk` 35, and logs whether Android allows it.
- Add one `make android-apk` target that builds the debug APK.
- Roadmap the later phases as GitHub issues (not part of this change's code): the
  `mbvd` Android service, the Android TV Client, the overlay-window video path, the
  `mediacodec_embed` video path, and the licensing decision.

The spike is not product code. Nothing in it is shipped, published, or reused as-is.
It is built only as a local debug APK.

## Capabilities

### New Capabilities

None. The spike changes no mbv behavior. The change sets `skip_specs: true`.

### Modified Capabilities

None.

## Impact

- New directory `android/` (Gradle project, Kotlin sources, manifest).
- `Makefile`: one new `android-apk` target. It is not part of `checks`, `test`, or
  `release`.
- `AGENTS.md`: one line in the workspace structure naming `android/` as outside the
  Cargo workspace.
- Dependencies, all outside Cargo: libmpv AAR 1.1.0, Android Gradle Plugin 9.5.3,
  Gradle 9.9.3.
- Licence: the AAR is GPL-3.0-or-later in effect; mbv is MIT. The spike distributes
  nothing, so no conflict arises here. The decision for a shipped port goes to a
  roadmap issue.
- Live test device: the Android TV device at 192.168.0.106. A live run needs the
  user's approval each time.
