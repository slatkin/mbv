---
status: accepted
---

# The GUI Window Can Host a Video Playback Run

The GUI Client can host a local Playback run's mpv core in its own process,
on the window video route. The Owner process keeps its child-process rule
([ADR 0032](0032-mpv-runs-in-a-child-process.md)): it still never loads
libmpv.

## Context

[ADR 0032](0032-mpv-runs-in-a-child-process.md) moved mpv out of the Player
owner into a child process, one child per Playback run, controlled over JSON
IPC. A video run could show its picture only in that child's own window. The
GUI Client renders its window itself
([ADR 0039](0039-gui-client-renders-with-dioxus-native-on-blitz.md)), so it
can host the run's picture inside its own window instead.

Putting the run's mpv core in the GUI process puts libmpv — and a fault in
libmpv, libav, or a decoder — into the process that draws the user's window.
That risk is the core of this decision, and it is accepted on purpose: the
window is one Client, and the Owner keeps the queue, the run state, and every
other Client alive.

## Decision

- **The route is a run host, not an output.** `PlaybackOutput::Local` stays
  the active output. The route changes only what serves the run's IPC socket:
  a start function for the route replaces the child start for a video run,
  and everything after the connect is the existing run. The Owner keeps the
  queue, the active slot, and the run lifecycle, as for any local run.
- **One new mpv core per run, made in the GUI process.** Each run on the
  route asks the window for a new core, and the core ends with the run, as a
  child does. No state leaks from one run to the next, and the run's existing
  quit and shutdown path stays correct: the Owner sends `quit`, the window's
  core shuts down, the socket closes after the quit, and the session reports
  `Shutdown`. The window keeps the render context only for the life of the
  core, and frees the render context before it destroys the core, as libmpv
  requires.
- **mpv presents the video on a subsurface of the window's own surface.** The
  route makes a `wl_surface` on the window's own Wayland connection and gives
  it the `wl_subsurface` role on the window's surface, placed below it. The
  window is transparent over the stage box, so the video shows through it, and
  the stage overlay the window paints over the box shows over the video. The
  window draws nothing for a video frame and never redraws because of one: the
  video is real playback, paced by mpv as in its own window, not a projection
  of it into the window's picture.
- **The video's GL context is the render thread's own.** A thread of its own
  per run holds the EGL display made from the window's `wl_display`, a GL
  context that shares no GL state with the window's renderer, the
  `wl_egl_window` on the video surface, and mpv's render context. Hardware
  decode interoperates with that context with no copy, and every swap is at
  interval 0, because a swap that waits for the compositor's frame callback
  can block for good on a surface the compositor does not draw.
- **The window keeps its own renderer and takes per-pixel alpha.** The
  renderer keeps its stock backend, and the route asks no backend of it. The
  window takes pre-multiplied alpha and sets no opaque region, and the route
  is offered only where the compositor has `wl_subcompositor` and
  `wp_viewporter` and the window surface takes pre-multiplied alpha; where a
  fact fails, the video plays in mpv's own window.

## Considered options

- **A fourth `PlaybackOutput` variant with hand-off, as a Cast receiver has
  (rejected).** It needs a second transport, its own position and end
  inference, and its own progress reports. The user chose a special route,
  not an output.
- **mpv renders into a texture that the window's renderer samples
  (rejected).** The first form of this decision. Every video frame was then a
  repaint of the window — a projection of the playback into its picture, not
  real playback — and the path needed GL state workarounds: one GL context
  shared with wgpu, guarded against wgpu's own state, hardware frames copied
  back, and a GL backend made presentable to carry the window at all.
- **The video surface above the window (rejected).** The stage overlay the
  window paints over the stage box would sit under the video, and the overlay
  would have to move off the stage.
- **GL rendered into a dmabuf imported into Vulkan (rejected).** It needs a
  large amount of unsafe EGL and Vulkan interop code for the same result, and
  it is still a projection into the window's picture.
- **Software rendering with an upload per frame (rejected).** About 500 MB/s
  of copies at 1080p60, CPU scaling, and still a projection.

## Consequences

- libmpv loads only in the GUI process. The Owner process never loads it,
  and [ADR 0032](0032-mpv-runs-in-a-child-process.md) keeps its rule for
  every run the Owner starts as a child.
- A libmpv fault ends the window and the run ends as a stop. The Owner ends
  the run with the position kept, and the queue and the other Clients stay
  up. This is the accepted cost of hosting the core in the window process.
- A compositor without `wl_subcompositor` or `wp_viewporter`, or a window
  surface without pre-multiplied alpha, leaves the setting with no effect:
  the video plays in mpv's own window, as for a child.
- A Pin or Unpin re-dock makes a new window surface. Only the subsurface is
  made again on it: the video surface, the EGL objects, and the render
  context stay, and the run does not end.
- Related decisions: [ADR 0032](0032-mpv-runs-in-a-child-process.md) keeps
  the child process as the Owner's run host,
  [ADR 0039](0039-gui-client-renders-with-dioxus-native-on-blitz.md) keeps
  the window's renderer, and
  [Invariant 22](../invariants/22-mpv-child-never-outlives-the-owner.md)
  keeps the one-run-per-core rule that the route's core follows too.

## Amendments

- 2026-12-13: The route's first form had mpv render into a texture that the
  window's renderer sampled, on a GL backend the window preferred and vendored
  wgpu crates carried. The user rejected it — a repaint of the window per
  frame, not real playback, and GL state workarounds — and the decision above
  is the subsurface presentation in its place.
