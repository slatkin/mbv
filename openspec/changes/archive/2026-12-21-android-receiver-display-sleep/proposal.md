# Proposal

## Why

An Android TV receiver sits on a lit panel permanently, and nothing else blanks
it. Its own activity cancels no display timeout for audio, but the TV never
reaches an idle state the system screensaver can claim while the receiver holds
the screen. The app already faded audio-only playback to black after five
minutes of inactivity, but that fade was written inside the active-playback
branch, so an idle receiver and a snapclient-only stream never slept at all —
the two states a receiver actually lives in.

## What Changes

- The receiver's display sleep becomes one behavior of the app rather than a
  detail of the playback screen: after a fixed inactivity interval with no
  remote input, the whole display fades to black, and the next remote input
  restores it.
- Display sleep now covers the idle shell — idle Now Playing, Queue, and
  Settings, including while a snapclient stream plays. A snapclient stream is
  not a bound item, so it lives on the idle shell.
- Display sleep continues to cover audio-only playback, and still never covers
  real video.
- Display sleep changes no playback state. An active audio item and a
  snapclient stream keep playing while the display is black.
- The interval length and the fade duration stay fixed receiver constants. No
  user setting is added, and the behavior is not configurable from Settings or
  the LAN web setup page.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `android-tv-client`: adds the receiver display-sleep behavior, covering the
  idle shell and audio-only playback, and excluding real video.

## Impact

- `android/app/src/main/java/io/github/slatkin/mbv/`: the new shared
  `DisplaySleepOverlay`, `MbvApp`'s idle branch in `MainActivity.kt`, and
  `PlaybackScreen` in `NowPlayingScreen.kt`.
- No ctrl protocol change, no Rust change, no dependency change, no
  configuration change. The Android app's Settings screen and LAN web setup page
  are unchanged.
