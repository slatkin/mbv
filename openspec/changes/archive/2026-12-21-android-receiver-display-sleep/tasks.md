# Tasks

## 1. Shared display-sleep overlay

- [x] 1.1 Add `DisplaySleep.kt` beside the existing Kotlin screens: one composable that keeps the inactivity interval and fade constants, tracks whether the display is asleep, resets on the user-interaction nonce, and paints a full-screen black scrim whose alpha animates out while awake.
- [x] 1.2 Give the composable an `enabled` flag so a caller can hold the display awake, and make a disabled flag clear any active scrim immediately.

## 2. Mount it on both receiver states

- [x] 2.1 In `PlaybackScreen` (`NowPlayingScreen.kt`), delete the private sleep state, its effect, and its scrim, and mount the shared overlay with `enabled = !isRealVideo`. Drop the constants and imports that only the deleted block used.
- [x] 2.2 In `MbvApp` (`MainActivity.kt`), mount the shared overlay as the last child of the root box with `enabled = !isActive`, so the idle shell — idle Now Playing, Queue, Settings, and a snapclient stream — sleeps too, and active playback keeps owning its own scrim.

## 3. Check the receiver on a TV

- [x] 3.1 Run `make android-lint` and `make android-tv-run ANDROID_TV_HOST=<ip>:5555`; confirm the build and lint pass and the app installs and launches.
- [x] 3.2 Confirm on the device that the idle shell fades out after the interval and that a D-pad press restores it.
