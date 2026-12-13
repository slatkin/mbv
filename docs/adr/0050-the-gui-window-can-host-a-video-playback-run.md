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
- **The GUI prefers wgpu's GL backend, without demanding it.** The vendored
  `wgpu_context` picks the GL adapter first when `WGPU_BACKEND` is unset, and
  falls back to another backend when no GL adapter can present to the window
  surface (NVIDIA's proprietary EGL on Wayland reports no natively renderable
  window config, which wgpu-hal treats as unpresentable), never requesting a
  CPU fallback adapter. The route is offered only when the active adapter's
  backend is `wgpu::Backend::Gl`, so where GL cannot present the app runs on
  e.g. Vulkan and the mpv window stays in use; a user override of
  `WGPU_BACKEND` is honored exactly.

## Considered options

- **A fourth `PlaybackOutput` variant with hand-off, as a Cast receiver has
  (rejected).** It needs a second transport, its own position and end
  inference, and its own progress reports. The user chose a special route,
  not an output.
- **GL rendered into a dmabuf imported into Vulkan (rejected).** It needs a
  large amount of unsafe EGL and Vulkan interop code for the same result.
- **Software rendering with an upload per frame (rejected).** About 500 MB/s
  of copies at 1080p60, and CPU scaling.

## Consequences

- libmpv loads only in the GUI process. The Owner process never loads it,
  and [ADR 0032](0032-mpv-runs-in-a-child-process.md) keeps its rule for
  every run the Owner starts as a child.
- A libmpv fault ends the window and the run ends as a stop. The Owner ends
  the run with the position kept, and the queue and the other Clients stay
  up. This is the accepted cost of hosting the core in the window process.
- A user override of `WGPU_BACKEND` away from GL leaves the route with no
  effect and the mpv window in use. The setting changes at run time; the
  backend does not. Where GL cannot present at all, the renderer falls back
  to another hardware backend on its own, so the window always starts.
- Related decisions: [ADR 0032](0032-mpv-runs-in-a-child-process.md) keeps
  the child process as the Owner's run host,
  [ADR 0039](0039-gui-client-renders-with-dioxus-native-on-blitz.md) keeps
  the window's renderer, and
  [Invariant 22](../invariants/22-mpv-child-never-outlives-the-owner.md)
  keeps the one-run-per-core rule that the route's core follows too.

## Amendment (GL presents only with the display handle)

The GL backend of the decision is not reachable on the pinned stack as
published. `wgpu_context` 0.11.0 builds its wgpu `Instance` with
`display: None`, and `wgpu-hal`'s GL/ES backend takes its EGL platform from
that display handle alone. An instance built without one falls to the
surfaceless platform, and a Wayland surface cannot be configured on it: the
adapter request fails with `NotFound { incompatible_surface_backends: GL }`
before a window shows. The stack, in other words, cannot present GL on Wayland
without the window's display handle at instance creation.

**The window builds the instance with its own display handle.** wgpu carries
the hook in `InstanceDescriptor::display`, and the window's
[ADR 0039](0039-gui-client-renders-with-dioxus-native-on-blitz.md) handle is a
display handle source available before its surface is made. The two published
crates between the window and wgpu do not pass it, so both are vendored at the
versions the stack pins, swapped in by `[patch.crates-io]`: `wgpu_context`
builds its instance lazily, on the first surface, with that surface's window
display handle (and with none for offscreen work), one instance per context,
and `anyrender_vello_gpu` reads the instance through the accessor that patch
adds. The versions stay as pinned, so the swap is a drop-in and no `mbv-*`
crate names either patch. Both patches belong upstream in the repository that
publishes the two crates, and each vendored copy says so in its own header.

**The decision stands, with a hardware fallback.** GL stays the window's
preferred backend and the route is still offered only when the active adapter
is on it, so a user override away from GL keeps the mpv window in use. Where
no GL adapter can present to the window — some EGL drivers on Wayland report
no natively renderable window config, which wgpu-hal reads as unpresentable —
the vendored `wgpu_context` falls back to another backend, never a CPU
fallback adapter, so the window starts on hardware everywhere. The vendored
copies are build plumbing for that backend, not a second renderer.

**wgpu-hal is vendored too.** Two gles-backend gaps block GL on NVIDIA's EGL
specifically, and `vendor/wgpu-hal` 30.0.2 patches both: it accepts a
`WINDOW_BIT` config as presentable on desktop Linux (NVIDIA's Wayland EGL
reports no `NATIVE_RENDERABLE` configs yet renders to window surfaces fine —
verified with a direct EGL probe), and it requests a 4.6 core context before
3.3 (NVIDIA grants exactly the requested version, and 3.3 core lacks the
compute shaders vello_gpu needs). Both patches belong upstream in gfx-rs/wgpu.
