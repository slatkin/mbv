# Proposal

## Why

A video item now plays in a separate mpv window, apart from the GUI window that
controls it. The user wants a compact, full-quality picture of the video inside
the GUI window, in the Queue column's stage, on Wayland. The mpv window stays
the way to watch at a large size.

Issue #989 asked for this before the GUI moved from Tauri and WebKitGTK to
Dioxus Native on Blitz (ADR 0039). Its WebKitGTK questions no longer apply.
The open points of the issue are answered here: libmpv returns, but only in the
GUI process; the Owner process gives one video run to one GUI window; and a
setting keeps the mpv window as the default.

## What Changes

- A new setting, "Video in window", in the Mpv section of the Settings screen.
  Its configuration key is `video_in_window`. It is off by default. When it is
  off, nothing changes.
- When the setting is on and a GUI window is attached to the local Owner, the
  Owner runs each local Playback run of a **video** item in that window, in
  place of an `mpv` child process. This is the *Window video route*. Audio
  items stay on the `mpv` child process.
- The window video route is not a Playback output. The active output stays
  local playback. The Owner keeps the queue, the active slot, the progress
  reports, and the playback lifecycle, and it drives the window's mpv core over
  the same JSON IPC socket protocol that it uses for a child.
- The GUI process loads libmpv. Each run on the route gets a new mpv core in the
  GUI process, made with the options that the Owner would give a child. The
  Owner process still never loads libmpv.
- The video is real playback, not a projection into the window's picture.
  mpv presents each frame on a Wayland surface of its own, a subsurface of the
  window placed under the stage, and the compositor puts the two together, as
  it does for mpv's own window. The window draws nothing for a video frame and
  never redraws because of one. The window is transparent over the stage, so
  the stage overlay shows over the video. The GUI keeps its own renderer
  backend.
- The video shows in the stage only. The collapsed rail and the compact strip
  keep their still image. When the stage is not shown (the Library takes the
  narrow window, the panel is collapsed, the window is short, or the Settings
  screen shows), the video keeps playing with its sound and no picture.
- While video shows in the stage, the whole stage overlay (the controls, the
  scrim, the track chips, and the badge) shows only while the pointer is over
  the stage or the playback is paused. This applies whatever the auto-hide
  choice is.
- The skip-intro and next-up prompts stay mpv's. The window's mpv core loads the
  mbv script set with the on-screen controller turned off, and the stage
  forwards the pointer to it. Keys stay with the one Keyboard Router.
- When the window goes away during a run on the route (a quit, a crash, or a
  lost ctrl link), the run ends as a stop. The Owner keeps the position and the
  slot, and it does not advance or report an error.
- A new additive ctrl capability lets a GUI Client offer the route and lets the
  Owner ask the window for a new mpv core. The protocol version does not
  change.
- **One GUI window only**, with Stay-alive on or off. A new launch of `mbv`
  asks the running Owner first. When a GUI window is attached, the Owner brings
  it forward and the launch exits with no window. The Owner also refuses a
  second GUI window that races in. `--open` and the Tray's Open bring the open
  window forward instead of starting a second. `mbv --pin` pins the open
  window. On Wayland the window comes forward in place, with the launch's
  activation token. A pinned window shows its panel.
- A new ADR records why the GUI process may load libmpv while ADR 0032 still
  keeps mpv out of the Owner process. `CONTEXT.md` gets the term *Window video
  route*.

## Out of scope (roadmap)

- A hand-back to the Owner's `mpv` child process at the position when the
  window goes away during a video. This change stops instead.
- Video in the compact strip or in the collapsed rail.
- A full-screen view in the GUI window.
- The window video route on packaged `mbvd`.

## Capabilities

### New Capabilities

- `gui-inline-video`: the window video route. It covers the setting, when the
  Owner runs a video on the route, how the window's mpv core starts and ends
  with its run, where the picture shows in the window, the on-hover overlay,
  the prompts and pointer input, and the end of a run when the window goes
  away.

- `gui-single-window`: one GUI window per user. It covers the launch check,
  the refusal of a second window, how the window comes forward (in place with
  the activation token, or a shown panel when pinned), and `mbv --pin` against
  an open window.

### Modified Capabilities

- `mpv-process-isolation`: a run on the window video route is served by an mpv
  core in the GUI process instead of an `mpv` child process. The Owner process
  still never loads libmpv. A close of the route's socket that the Owner did not
  request ends the run as a stop, not as a fault.
- `ctrl-protocol`: an additive capability for the route offer, its withdrawal,
  and the Owner's request for a new mpv core in the window; and an additive
  capability for the launch's focus request, the Owner's focus request to the
  window, and the refusal of a second GUI window.
- `pin-swap`: Open brings an attached GUI window forward instead of starting a
  second one.
- `gui-client`: the auto-hide requirement gets an exception. While video shows
  in the stage, the whole overlay, the track chips and the badge included,
  hides away from the pointer during playback.

## Impact

- **Crates:** `mbv-gui` (the route, the render path, the stage widget, the
  backend switch, the overlay), `mbv-player` (a run host that connects to the
  window's socket instead of starting a child), `mbv-daemon` (the route offer
  and the route choice for a run), `mbv-ctrl` (the capability and the
  messages), `mbv-remote-player` and `mbv-client-core` (the Client side of the
  messages and an `App` intent method), `mbv-config` and `mbv-ui-model` (the
  setting). The single window touches `mbv-gui` (the launch check and the
  activation), `mbv-daemon` (the refusal and the focus request), `mbv-ctrl`,
  and `mbv-remote-player`.
- **Dependencies:** `mbv-gui` adds `libmpv2`, and direct `wgpu` and `glow`
  dependencies pinned to the versions that the Blitz stack already locks. It
  also adds direct `wayland-client` and `wayland-protocols` dependencies (the
  versions winit already locks) to activate its window with a token.
- **Packages:** the GUI package depends on the system libmpv library
  (`libmpv2` on Debian). The Owner package does not.
- **License:** `libmpv2` is LGPL-2.1. The `mbv` binary is already a GPL-3.0
  combined work (ADR 0045), so the license of the binary does not change.
- **Docs:** a new ADR, a `CONTEXT.md` term, `docs/architecture/gui-client.md`,
  and an amendment note on ADR 0032 and ADR 0039 (the renderer runs on GL).
