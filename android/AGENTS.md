# mbvd for Android (Android TV receiver)

"mbvd for Android" is a pure Android TV receiver (`mbvd` + full-screen TV
playback) built from `crates/mbv-android/` (Rust `cdylib` + JNI bridge) and its
Kotlin/Compose app in `android/` (application id `io.github.slatkin.mbv`,
launcher label `mbvd`). It hosts the in-process `mbvd` Player owner, displays
Now Playing (or an idle receiver status screen), Queue, and Emby-only Settings
with temporary LAN web setup; it does not browse libraries. It also runs an
always-on snapclient, the Snapcast client
([Snapclient process](../CONTEXT.md#snapclient-process)).
The Gradle project
sits outside the Cargo workspace; the cdylib is cross-compiled from it. Build
with `make android-apk` from the repository root, never with `cargo` or
`./gradlew` alone — the Makefile target owns the NDK toolchain environment and
the `.so` staging step.

The NDK lives at `/opt/android-sdk/ndk/27.0.12077973`. `mbv-android` is outside
`workspace.default-members`, so host builds never need the Android toolchain.

The build also needs the snapclient sources, which are a git submodule:

```
git submodule update --init android/snapcast
```

It needs the Android SDK package `cmake;4.4.5` as well.

## Build

```
make android-apk
```

Cross-compiles `libmbv_android.so` for `aarch64-linux-android` and
`armv7-linux-androideabi` (`--release`), copies them into
`android/app/src/main/jniLibs/{arm64-v8a,armeabi-v7a}/` (gitignored), and runs
`./gradlew --console=plain :app:assembleDebug`. The APK lands at
`android/app/build/outputs/apk/debug/app-debug.apk`.

The target is not part of `make checks`, `make test`, or `make release`: it
needs the `/opt/android-sdk` tree, which CI does not have.

Host-side Rust checks for the crate stay in the normal gates:
`make checks PKG=mbv-android` and `make test PKG=mbv-android`.

Android Lint runs as part of `make android-apk` and `make android-emu-apk`,
and directly with `make android-lint`.

## Local emulator iteration

For fast local UI and JNI iteration without a physical TV, use the `mbv-tv`
Android TV `x86_64` AVD (`tv_1080p`, API 36). Build the single-ABI `x86_64`
debug APK (skips `--release` and ARM targets), boot the emulator if it is not
already running, install the APK, forward TCP port `9876`, and launch the app
in one command:

```
make android-emu-run
```

Override the AVD name with `make android-emu-run ANDROID_AVD=<name>`. Once the
app is running, a desktop `mbv` Client on the Linux host can attach to `mbvd`
inside the emulator at `127.0.0.1:9876`.

Other emulator targets and shortcuts:

- `make android-emu-apk` — assemble the `x86_64` debug APK without installing.
  It builds snapclient for `x86_64` only.
- `make android-emu-install` — build and install onto an already-running emulator.
- Kotlin/Compose-only edits (when `crates/mbv-android` has not changed and
  `jniLibs/x86_64/libmbv_android.so` is already staged):
  ```
  cd android && ./gradlew --console=plain :app:installDebug
  ```
- Inspect Rust logs over ADB:
  ```
  /opt/android-sdk/platform-tools/adb -s emulator-5554 logcat -s mbv
  ```

## Sideload install

The debug APK is sideloaded over ADB over the network. Live runs on the Shield
TV need the user's approval first (`AGENTS.md`, Tests 5).

For fast single-ABI debug iteration on the Shield TV (`192.168.0.106:5555` by
default, override with `ANDROID_TV_HOST=<ip:port>`), detect the device ABI,
build only that Rust target in debug mode, install, and launch in one command
(snapclient is built for that one ABI only):

```
make android-tv-run
```

Or to manually install the release-Rust multi-ABI APK from `make android-apk`:

```
adb connect 192.168.0.106:5555
adb -s 192.168.0.106:5555 install -r android/app/build/outputs/apk/debug/app-debug.apk
```

## Live test

Against the Shield TV (`192.168.0.106`, Android 11 / API 30), after the user
has approved the live run:

```
adb shell am start -n io.github.slatkin.mbv/.MainActivity
adb logcat -s mbv
adb shell am force-stop io.github.slatkin.mbv
```

`adb logcat -s mbv` shows the Rust side only: the `tracing_subscriber` layer in
`crates/mbv-android` writes every event under the `mbv` tag. Kotlin-side
troubleshooting drops the filter (`adb logcat`) or filters on the Android tag.

## License

The APK is never distributed: it bundles the GPL-3.0-or-later `libmpv` AAR
(`dev.jdtech.mpv:libmpv`), so this stays a locally sideloaded debug build until
licensing is settled (#1106).
